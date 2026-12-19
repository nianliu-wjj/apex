//! Visual drag feedback: source transform delta, target highlight, 24-char preview badge,
//! 200ms drop/cancel settle animation, and AccessKit live announcement string.

use std::time::{Duration, Instant};

use apex::core::{Point, Rect};

const SETTLE_DURATION: Duration = Duration::from_millis(200);

/// Visual state driven by [`crate::runtime::dnd::DndManager`] without mutating layout geometry.
#[derive(Debug, Default, Clone)]
pub struct DragFeedback {
    origin_rect: Option<Rect>,
    translate: Point,
    highlighted_target: Option<u64>,
    overlay_badge: Option<String>,
    announcement: String,
    settle_from: Point,
    settle_to: Point,
    settle_started: Option<Instant>,
}

impl DragFeedback {
    /// Current visual translation applied to the dragged node (without triggering relayout).
    #[must_use]
    pub const fn translate(&self) -> Point {
        self.translate
    }

    /// Currently highlighted drop target id, if any.
    #[must_use]
    pub const fn highlighted_target(&self) -> Option<u64> {
        self.highlighted_target
    }

    /// Truncated (<= 24 chars) payload summary badge for floating drag preview overlays.
    #[must_use]
    pub fn overlay_badge(&self) -> Option<&str> {
        self.overlay_badge.as_deref()
    }

    /// Latest AccessKit live-region announcement text (`grabbed`, `over`, `dropped`, `cancelled`).
    #[must_use]
    pub fn announcement(&self) -> &str {
        &self.announcement
    }

    /// Returns true while a 200 ms drop/cancel settling animation is still playing.
    #[must_use]
    pub const fn is_settling(&self) -> bool {
        self.settle_started.is_some()
    }

    /// Advances any active drop/cancel settle animation to `now`, returning the current translation.
    pub fn tick(&mut self, now: Instant) -> Point {
        let Some(started) = self.settle_started else {
            return self.translate;
        };
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= SETTLE_DURATION {
            self.translate = self.settle_to;
            self.settle_started = None;
            return self.translate;
        }
        let t = (elapsed.as_secs_f64() / SETTLE_DURATION.as_secs_f64()).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        self.translate = Point::new(
            *self.settle_from.x() + (*self.settle_to.x() - *self.settle_from.x()) * smooth,
            *self.settle_from.y() + (*self.settle_to.y() - *self.settle_from.y()) * smooth,
        );
        self.translate
    }

    pub(crate) fn begin(&mut self, source_id: u64, origin_rect: Rect, badge_text: &str) {
        self.origin_rect = Some(origin_rect);
        self.translate = Point::default();
        self.highlighted_target = None;
        self.settle_started = None;
        self.overlay_badge = Some(truncate_badge(badge_text, 24));
        self.announcement = format!("grabbed item {source_id}");
    }

    pub(crate) fn update(&mut self, translate: Point, target: Option<u64>) {
        self.translate = translate;
        if self.highlighted_target != target {
            self.highlighted_target = target;
            if let Some(tid) = target {
                self.announcement = format!("over target {tid}");
            }
        }
    }

    pub(crate) fn finish_drop(&mut self, target_id: u64, now: Instant, reduced_motion: bool) {
        self.highlighted_target = None;
        self.overlay_badge = None;
        self.announcement = format!("dropped onto target {target_id}");
        if reduced_motion {
            self.translate = Point::default();
            self.settle_started = None;
        } else {
            self.settle_from = self.translate;
            self.settle_to = Point::default();
            self.settle_started = Some(now);
        }
    }

    pub(crate) fn finish_cancel(&mut self, now: Instant, reduced_motion: bool) {
        self.highlighted_target = None;
        self.overlay_badge = None;
        self.announcement = String::from("drag cancelled");
        if reduced_motion {
            self.translate = Point::default();
            self.settle_started = None;
        } else {
            self.settle_from = self.translate;
            self.settle_to = Point::default();
            self.settle_started = Some(now);
        }
    }
}

fn truncate_badge(raw: &str, max_chars: usize) -> String {
    let mut chars = raw.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

#[cfg(test)]
#[path = "feedback_tests.rs"]
mod tests;
