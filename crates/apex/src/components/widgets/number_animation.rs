use std::time::{Duration, Instant};

use apex::text::{MAX_TEXT_BYTES, TextError};

use crate::components::{ColorToken, Element, Event, Ui, UiConfig, UiError};

const FRAME_STEP: Duration = Duration::from_nanos(5_555_555);

/// A non-interactive counter driven by the view host clock. The formatted text is also its
/// semantic value; intermediate values are not live announcements.
///
/// ```
/// use std::time::Duration;
/// use apex::components::{UiConfig, widgets::NumberAnimation};
///
/// let readout = NumberAnimation::new(0.0, 72.5, Duration::from_millis(200))
///     .with_precision(1)
///     .view(&UiConfig::default());
/// ```
#[must_use]
pub struct NumberAnimation {
    from: f64,
    to: f64,
    duration: Duration,
    active: bool,
    precision: usize,
    formatter: Option<Box<dyn Fn(f64) -> String>>,
    on_finish: Option<Event<f64>>,
}

impl NumberAnimation {
    /// Animates on mount with linear timing. Non-finite `from` becomes zero and non-finite `to`
    /// becomes the starting value. Changing the endpoints or duration restarts the animation.
    pub fn new(from: f64, to: f64, duration: Duration) -> Self {
        let from = if from.is_finite() { from } else { 0.0 };
        Self {
            from,
            to: if to.is_finite() { to } else { from },
            duration,
            active: true,
            precision: 0,
            formatter: None,
            on_finish: None,
        }
    }

    /// When false, displays `from` and cancels pending completion. Re-enabling starts a new run.
    pub const fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets fixed decimal places, capped at 20. A formatter overrides the built-in formatting.
    pub fn with_precision(mut self, precision: usize) -> Self {
        self.precision = precision.min(20);
        self
    }

    /// Formats the unrounded value, for example with locale-specific separators or units.
    pub fn with_formatter(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.formatter = Some(Box::new(formatter));
        self
    }

    /// Receives the exact final value once, including when reduced motion snaps to the end.
    /// Rebuilding with the same timing and endpoints does not emit it again.
    pub fn on_finish(mut self, event: Event<f64>) -> Self {
        self.on_finish = Some(event);
        self
    }

    /// Returns a retained text element with tabular digits where supported by the font.
    pub fn view(self, config: &UiConfig) -> Element {
        let mut text = Element::text(self.format(self.from))
            .tabular_numbers(true)
            .font_size(config.tokens().font_size_md())
            .foreground_token(ColorToken::Text)
            .theme(config.theme());
        text.number_animation = Some(Box::new(self));
        text
    }

    fn format(&self, value: f64) -> String {
        self.formatter.as_ref().map_or_else(
            || format!("{:.*}", self.precision, value),
            |formatter| formatter(value),
        )
    }
}

// Shared with the runtime's manual sampler so the timeline and the widget agree on endpoints.
#[doc(hidden)]
#[must_use]
pub fn sample_number(
    from: f64,
    to: f64,
    elapsed: Duration,
    duration: Duration,
    ease: impl FnOnce(f64) -> f64,
) -> f64 {
    if elapsed >= duration {
        return to;
    }
    if elapsed.is_zero() {
        return from;
    }
    let t = ease(elapsed.as_secs_f64() / duration.as_secs_f64());
    let delta = to - from;
    if delta.is_finite() {
        from + delta * t
    } else {
        // Finite endpoints on opposite sides of zero can have an unrepresentable difference.
        from * (1.0 - t) + to * t
    }
}

pub(crate) struct NumberTrack {
    animation: NumberAnimation,
    started_at: Option<Instant>,
    deadline: Option<Instant>,
    finished: bool,
    dirty: bool,
}

impl NumberTrack {
    pub(crate) const fn new(animation: NumberAnimation) -> Self {
        Self {
            animation,
            started_at: None,
            deadline: None,
            finished: false,
            dirty: true,
        }
    }

    pub(crate) fn stage(&mut self, animation: NumberAnimation) {
        if animation.active != self.animation.active
            || animation.from.to_bits() != self.animation.from.to_bits()
            || animation.to.to_bits() != self.animation.to.to_bits()
            || animation.duration != self.animation.duration
        {
            *self = Self::new(animation);
        } else {
            self.animation = animation;
            self.dirty = true;
        }
    }

    pub(crate) fn deadline(&self, now: Instant) -> Option<Instant> {
        if self.dirty { Some(now) } else { self.deadline }
    }
}

impl Ui {
    pub(crate) fn sample_number_animations(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(Event<f64>, f64)>, UiError> {
        let reduced = self.preferences.reduced_motion();
        let mut completions = Vec::new();
        for (&id, track) in &mut self.number_tracks {
            if !track.dirty && track.deadline.is_none_or(|at| now < at && !reduced) {
                continue;
            }
            let animation = &track.animation;
            let (value, deadline, finish) = if !animation.active {
                (animation.from, None, false)
            } else if track.finished {
                (animation.to, None, false)
            } else {
                let start = *track.started_at.get_or_insert(now);
                let end = start.checked_add(animation.duration);
                if let Some(end) = end.filter(|&end| {
                    now < end && !reduced && animation.from.to_bits() != animation.to.to_bits()
                }) {
                    let value = sample_number(
                        animation.from,
                        animation.to,
                        now.saturating_duration_since(start),
                        animation.duration,
                        |t| t,
                    );
                    let deadline = Some(now.checked_add(FRAME_STEP).map_or(end, |at| at.min(end)));
                    (value, deadline, false)
                } else {
                    (animation.to, None, true)
                }
            };
            let label = animation.format(value);
            if label.len() > MAX_TEXT_BYTES {
                return Err(TextError::TextLength(label.len()).into());
            }
            let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
            if node.label.as_deref() != Some(label.as_str()) {
                if !node.paint.fixed_text {
                    self.layout.invalidate(id)?;
                    self.layout_dirty = true;
                }
                node.content_rev = node.content_rev.wrapping_add(1);
                self.measure_cache.invalidate_node(id);
                self.paint_dirty.insert(id);
                node.label = Some(label.into());
            }
            if finish && let Some(event) = &animation.on_finish {
                completions.push((event.clone(), value));
            }
            track.finished |= finish;
            track.deadline = deadline;
            track.dirty = false;
        }
        Ok(completions)
    }
}
