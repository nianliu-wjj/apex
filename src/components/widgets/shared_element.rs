use std::rc::Rc;
use std::time::{Duration, Instant};

use apex::core::Rect;
use apex::layout::style::Position;
use apex::layout::style_helpers::{auto, length};
use apex::layout::{Size, Style};

use crate::components::{CubicBezier, Element, MotionTokens, Ui, UiError};

const FRAME_STEP: Duration = Duration::from_nanos(5_555_555);

/// Moves and resizes one live, keyed subtree without mounting a second semantic or hit target.
///
/// Keep the content under the same bounded parent in both layouts. Provide its two border boxes
/// in that parent's local logical pixels and update the destination when the layout changes.
/// Reversing or changing the destination starts the new leg at the current interpolated box.
/// Do not render separate copies at the endpoints; the same content is used throughout.
#[must_use]
pub struct SharedElement {
    id: Rc<str>,
    placement: Placement,
}

impl SharedElement {
    /// Uses the standard motion duration and curve. On the first frame, motion starts at `from`.
    pub fn new(id: impl Into<Rc<str>>, from: Rect, to: Rect) -> Self {
        let motion = MotionTokens::defaults();
        Self {
            id: id.into(),
            placement: Placement {
                from,
                to,
                progress: None,
                duration: motion.normal(),
                curve: motion.standard(),
            },
        }
    }

    /// Sets timing for new animated legs. Zero duration snaps to the destination.
    pub const fn with_timing(mut self, duration: Duration, curve: CubicBezier) -> Self {
        self.placement.duration = duration;
        self.placement.curve = curve;
        self
    }

    /// Controls normalized time directly instead of scheduling frames. Values are clamped to
    /// `0..=1` (NaN is zero); the timing curve still applies. Reduced motion always snaps to `to`.
    pub fn with_progress(mut self, progress: f64) -> Self {
        self.placement.progress = Some(if progress.is_nan() {
            0.0
        } else {
            progress.clamp(0.0, 1.0)
        });
        self
    }

    /// Renders `content` as the shared element. This takes over its sibling key, absolute
    /// insets, and width/height. Keep its role and component type stable to preserve focus and
    /// local state. The transition participates in normal paint, hit testing, and accessibility.
    pub fn view(self, content: Element) -> Element {
        let mut content = content.key(self.id);
        content.shared_placement = Some(Box::new(self.placement));
        content
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Placement {
    from: Rect,
    to: Rect,
    progress: Option<f64>,
    duration: Duration,
    curve: CubicBezier,
}

pub(crate) struct SharedTrack {
    placement: Placement,
    previous_destination: Option<Rect>,
    current: Rect,
    leg: Option<Leg>,
}

#[derive(Clone, Copy)]
struct Leg {
    from: Rect,
    to: Rect,
    curve: CubicBezier,
    start: Instant,
    end: Instant,
}

impl SharedTrack {
    pub(crate) const fn new(placement: Placement) -> Self {
        Self {
            placement,
            previous_destination: None,
            current: placement.from,
            leg: None,
        }
    }

    pub(crate) const fn stage(&mut self, placement: Placement) {
        self.placement = placement;
    }

    pub(crate) fn apply(&self, style: &mut Style) {
        let [x, y, ..] = self.current.edges();
        let [width, height] = self.current.size();
        style.position = Position::Absolute;
        style.inset.left = length(x);
        style.inset.top = length(y);
        style.inset.right = auto();
        style.inset.bottom = auto();
        style.size = Size {
            width: length(width),
            height: length(height),
        };
    }

    fn sample(&mut self, now: Instant, reduced_motion: bool) -> Option<Instant> {
        let Placement {
            from,
            to,
            progress,
            duration,
            curve,
        } = self.placement;
        if reduced_motion || duration.is_zero() {
            self.current = to;
            self.leg = None;
        } else if let Some(progress) = progress {
            self.current = interpolate(from, to, curve, progress);
            self.leg = None;
            self.previous_destination = None;
            return None;
        } else {
            if let Some(leg) = self.leg {
                self.current = if now >= leg.end {
                    self.leg = None;
                    leg.to
                } else {
                    let elapsed = now.saturating_duration_since(leg.start);
                    interpolate(
                        leg.from,
                        leg.to,
                        leg.curve,
                        elapsed.as_secs_f64() / (leg.end - leg.start).as_secs_f64(),
                    )
                };
            }
            if self.previous_destination != Some(to) {
                self.leg = now
                    .checked_add(duration)
                    .filter(|_| self.current != to)
                    .map(|end| Leg {
                        from: self.current,
                        to,
                        curve,
                        start: now,
                        end,
                    });
                if self.leg.is_none() {
                    self.current = to;
                }
            }
        }
        self.previous_destination = Some(to);
        self.leg.map(|leg| {
            now.checked_add(FRAME_STEP)
                .map_or(leg.end, |next| next.min(leg.end))
        })
    }
}

fn interpolate(from: Rect, to: Rect, curve: CubicBezier, progress: f64) -> Rect {
    if progress <= 0.0 {
        return from;
    }
    if progress >= 1.0 {
        return to;
    }
    let eased = curve.sample(progress);
    let t = if eased.is_finite() {
        eased.clamp(0.0, 1.0)
    } else {
        progress
    };
    let a = from.edges();
    let b = to.edges();
    let edge = |i: usize| (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * t) as f32;
    Rect::from_edges(edge(0), edge(1), edge(2), edge(3)).unwrap_or(if t < 0.5 { from } else { to })
}

impl Ui {
    pub(crate) fn sample_shared_elements(&mut self, now: Instant) -> Result<(), UiError> {
        let reduced_motion = self.preferences.reduced_motion();
        self.shared_deadline = None;
        for (&id, track) in &mut self.shared_tracks {
            let previous = track.current;
            if let Some(next) = track.sample(now, reduced_motion) {
                self.shared_deadline = Some(self.shared_deadline.map_or(next, |at| next.min(at)));
            }
            if track.current != previous {
                let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
                track.apply(&mut node.style);
                self.layout.set_style(id, node.style.clone())?;
                self.layout_dirty = true;
            }
        }
        Ok(())
    }
}
