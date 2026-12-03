use std::time::{Duration, Instant};

/// Explicit enter/exit transition with a settle-at-rest default and reversible progress.
/// Keep the visual node mounted until [`Self::is_present`] returns `false`.
#[derive(Debug)]
pub struct Presence {
    duration: Duration,
    progress: Duration,
    visible: bool,
    anchor: Option<Instant>,
}

impl Presence {
    /// Starts fully visible or hidden. It does not schedule an implicit mount animation.
    #[must_use]
    pub const fn new(visible: bool, duration: Duration) -> Self {
        Self {
            duration,
            progress: if visible { duration } else { Duration::ZERO },
            visible,
            anchor: None,
        }
    }

    /// Retargets from current progress, or settles immediately under reduced motion.
    pub fn show(&mut self, visible: bool, now: Instant, reduce_motion: bool) {
        let now = self.anchor.map_or(now, |at| now.max(at));
        self.tick(now);
        self.visible = visible;
        let end = self.end();
        if reduce_motion {
            self.progress = end;
        }
        self.anchor = (self.progress != end).then_some(now);
    }

    /// Advances the transition, returning normalized progress (`0` hidden, `1` shown).
    pub fn tick(&mut self, now: Instant) -> f32 {
        if let Some(at) = self.anchor
            && now > at
        {
            let elapsed = now - at;
            self.progress = if self.visible {
                self.progress.saturating_add(elapsed).min(self.duration)
            } else {
                self.progress.saturating_sub(elapsed)
            };
            self.anchor = (self.progress != self.end()).then_some(now);
        }
        if self.duration.is_zero() {
            f32::from(self.visible)
        } else {
            (self.progress.as_secs_f64() / self.duration.as_secs_f64()) as f32
        }
    }

    /// True while shown, entering, or still exiting.
    #[must_use]
    pub const fn is_present(&self) -> bool {
        self.visible || !self.progress.is_zero()
    }

    /// True only while the transition still needs ticks.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.anchor.is_some()
    }

    fn end(&self) -> Duration {
        if self.visible {
            self.duration
        } else {
            Duration::ZERO
        }
    }
}
