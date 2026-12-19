//! Drag activation constraints (`Immediate`, `Distance`, `Delay`, `DelayOrDistance`).

use std::time::{Duration, Instant};

use apex::core::Point;

/// Input activation policy distinguishing ordinary clicks/scrolls from deliberate drag starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Activation {
    /// Activate dragging immediately on pointer press (typical for explicit drag handles).
    Immediate,
    /// Activate once pointer displacement reaches or exceeds `distance` logical pixels.
    Distance(f32),
    /// Activate after holding for `millis` ms while movement stays within `tolerance` px.
    Delay {
        /// Hold duration in milliseconds.
        millis: u64,
        /// Maximum movement tolerance in logical pixels before cancelling pending activation.
        tolerance: f32,
    },
    /// Activate once either the hold delay completes within `tolerance` or movement reaches `distance`.
    DelayOrDistance {
        /// Hold duration in milliseconds.
        millis: u64,
        /// Movement tolerance during delay.
        tolerance: f32,
        /// Immediate activation displacement threshold.
        distance: f32,
    },
}

impl Default for Activation {
    fn default() -> Self {
        Self::Distance(4.0)
    }
}

/// Evaluation outcome of a pending activation check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationDecision {
    /// Keep waiting in `Pending` state.
    Wait,
    /// Transition into `Dragging` state.
    Activate,
    /// Abort pending drag and return to `Idle` (e.g., user scrolled past touch delay tolerance).
    Cancel,
}

impl Activation {
    /// Evaluates whether a pending drag started at `(origin, started_at)` should activate, wait, or cancel.
    #[must_use]
    pub fn evaluate(
        self,
        origin: Point,
        started_at: Instant,
        current: Point,
        now: Instant,
    ) -> ActivationDecision {
        let dist = ((*current.x() - *origin.x()).hypot(*current.y() - *origin.y())) as f32;
        let elapsed = now.saturating_duration_since(started_at);
        match self {
            Self::Immediate => ActivationDecision::Activate,
            Self::Distance(threshold) => {
                if dist >= threshold.max(0.0) {
                    ActivationDecision::Activate
                } else {
                    ActivationDecision::Wait
                }
            }
            Self::Delay { millis, tolerance } => {
                if dist > tolerance.max(0.0) {
                    // 延迟期内超过容差说明用户意图是滚动或划动，主动取消拖拽避免冲突。
                    ActivationDecision::Cancel
                } else if elapsed >= Duration::from_millis(millis) {
                    ActivationDecision::Activate
                } else {
                    ActivationDecision::Wait
                }
            }
            Self::DelayOrDistance {
                millis,
                tolerance,
                distance,
            } => {
                if dist >= distance.max(0.0)
                    || (elapsed >= Duration::from_millis(millis) && dist <= tolerance.max(0.0))
                {
                    ActivationDecision::Activate
                } else {
                    ActivationDecision::Wait
                }
            }
        }
    }
}
