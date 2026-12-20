//! Automatic style property transitions (`StyleTransition`) and FLIP layout animations (`FlipAnimator`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use apex::components::Ui;
use apex::core::{Color, Rect, Rgba};
use apex::scene::NodeId;

use crate::runtime::Easing;

fn eval_easing(easing: Easing, elapsed: Duration, duration: Duration) -> f64 {
    if duration.is_zero() || elapsed >= duration {
        return 1.0;
    }
    let t = (elapsed.as_secs_f64() / duration.as_secs_f64()).clamp(0.0, 1.0);
    easing.sample(t, elapsed)
}

/// Automatically interpolates a scalar style property whenever its target changes,
/// settling cleanly to idle (0 frames) once complete or immediately under `reduced_motion`.
#[derive(Debug, Clone)]
pub struct StyleTransition {
    from: f32,
    current: f32,
    target: f32,
    duration: Duration,
    easing: Easing,
    started_at: Option<Instant>,
}

impl StyleTransition {
    /// Starts settled at `initial` with no active animation.
    #[must_use]
    pub const fn new(initial: f32, duration: Duration, easing: Easing) -> Self {
        Self {
            from: initial,
            current: initial,
            target: initial,
            duration,
            easing,
            started_at: None,
        }
    }

    /// Retargets the transition smoothly from its current sampled value.
    /// Settles immediately when `reduced_motion` is active or `duration` is zero.
    pub fn set_target(&mut self, target: f32, now: Instant, reduced_motion: bool) {
        if !target.is_finite() {
            return;
        }
        let current = self.tick(now);
        if (target - self.target).abs() <= f32::EPSILON && !self.is_running() {
            return;
        }
        self.target = target;
        if reduced_motion || self.duration.is_zero() || (current - target).abs() <= f32::EPSILON {
            self.from = target;
            self.current = target;
            self.started_at = None;
        } else {
            self.from = current;
            self.started_at = Some(now);
        }
    }

    /// Advances the transition to `now` and returns the interpolated value.
    pub fn tick(&mut self, now: Instant) -> f32 {
        let Some(started) = self.started_at else {
            return self.current;
        };
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= self.duration {
            self.current = self.target;
            self.from = self.target;
            self.started_at = None;
            return self.current;
        }
        let frac = eval_easing(self.easing, elapsed, self.duration);
        let value = f64::from(self.from) + (f64::from(self.target) - f64::from(self.from)) * frac;
        self.current = value as f32;
        self.current
    }

    /// Current sampled value without advancing time.
    #[must_use]
    pub const fn value(&self) -> f32 {
        self.current
    }

    /// True only while frames must keep ticking.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.started_at.is_some()
    }

    /// Linearly interpolates two sRGB colors + alpha at normalized `progress` (`0.0..=1.0`).
    #[must_use]
    pub fn interpolate_rgba(from: Rgba, to: Rgba, progress: f32) -> Rgba {
        let t = progress.clamp(0.0, 1.0);
        let lerp_u8 = |a: u8, b: u8| -> u8 {
            let v = f32::from(a) + (f32::from(b) - f32::from(a)) * t;
            v.round().clamp(0.0, 255.0) as u8
        };
        Rgba::new(
            Color::rgb(
                lerp_u8(*from.color().red(), *to.color().red()),
                lerp_u8(*from.color().green(), *to.color().green()),
                lerp_u8(*from.color().blue(), *to.color().blue()),
            ),
            lerp_u8(*from.alpha(), *to.alpha()),
        )
    }
}

#[derive(Debug, Clone)]
struct FlipEntry {
    first: Rect,
    last: Rect,
    started_at: Option<Instant>,
    duration: Duration,
    easing: Easing,
}

/// First-Last-Invert-Play (FLIP) layout transition coordinator.
///
/// Captures pre-layout rectangles without per-frame relayout, then smoothly interpolates
/// visual bounds toward post-layout rectangles and stops requesting frames once settled.
#[derive(Debug, Default)]
pub struct FlipAnimator {
    entries: HashMap<u64, FlipEntry>,
}

impl FlipAnimator {
    /// Captures the "First" rectangle for keyed element `id` prior to a layout change.
    pub fn record_first(&mut self, id: u64, rect: Rect) {
        self.entries.insert(
            id,
            FlipEntry {
                first: rect,
                last: rect,
                started_at: None,
                duration: Duration::ZERO,
                easing: Easing::Smooth,
            },
        );
    }

    /// Starts interpolating `id` from its previously captured rectangle to `last`.
    pub fn animate_to_last(
        &mut self,
        id: u64,
        last: Rect,
        now: Instant,
        duration: Duration,
        easing: Easing,
        reduced_motion: bool,
    ) {
        let first = self.entries.get(&id).map_or(last, |entry| entry.first);
        if reduced_motion || duration.is_zero() || first == last {
            self.entries.insert(
                id,
                FlipEntry {
                    first: last,
                    last,
                    started_at: None,
                    duration: Duration::ZERO,
                    easing,
                },
            );
            return;
        }
        self.entries.insert(
            id,
            FlipEntry {
                first,
                last,
                started_at: Some(now),
                duration,
                easing,
            },
        );
    }

    /// Samples the visual rectangle for `id` at `now`, clearing the running flag once settled.
    #[must_use]
    pub fn sample(&mut self, id: u64, now: Instant) -> Option<Rect> {
        let entry = self.entries.get_mut(&id)?;
        let Some(started) = entry.started_at else {
            return Some(entry.last);
        };
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= entry.duration {
            entry.first = entry.last;
            entry.started_at = None;
            return Some(entry.last);
        }
        let t = eval_easing(entry.easing, elapsed, entry.duration) as f32;
        let a = entry.first.edges();
        let b = entry.last.edges();
        let lerp = |x: f32, y: f32| x + (y - x) * t;
        Rect::from_edges(
            lerp(a[0], b[0]),
            lerp(a[1], b[1]),
            lerp(a[2], b[2]),
            lerp(a[3], b[3]),
        )
        .or(Some(entry.last))
    }

    /// Applies the FLIP position to a mounted subtree without another layout pass.
    /// Size stays at the final layout size so text and controls are not stretched.
    pub fn apply_position(&mut self, id: u64, node: NodeId, ui: &mut Ui, now: Instant) -> bool {
        let Some(rect) = self.sample(id, now) else {
            return false;
        };
        let [x, y, ..] = rect.edges();
        let [last_x, last_y, ..] = self.entries[&id].last.edges();
        ui.set_visual_translation(node, [x - last_x, y - last_y])
    }

    /// Returns true while any tracked layout animation is still advancing.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.entries
            .values()
            .any(|entry| entry.started_at.is_some())
    }
}
