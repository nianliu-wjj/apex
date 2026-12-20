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

/// Keyed component exit-lifecycle manager retaining exiting items until their [`Presence`] settles.
#[derive(Debug)]
pub struct PresenceList {
    duration: Duration,
    entries: Vec<(String, Presence)>,
}

impl PresenceList {
    /// Creates an empty presence list whose entering/exiting items transition over `duration`.
    #[must_use]
    pub const fn new(duration: Duration) -> Self {
        Self {
            duration,
            entries: Vec::new(),
        }
    }

    /// Synchronizes the desired visible `keys` at `now`.
    ///
    /// Newly added keys enter; removed keys stay mounted in exiting state until their transition
    /// completes (or unmount immediately when `reduce_motion` is true).
    pub fn sync_keys<'a>(
        &mut self,
        keys: impl IntoIterator<Item = &'a str>,
        now: Instant,
        reduce_motion: bool,
    ) {
        let desired: Vec<&str> = keys.into_iter().collect();
        // 先推进所有已有项的进度，并将不再位于目标集合中的项切换为退场状态。
        for (key, presence) in &mut self.entries {
            let keep = desired.iter().any(|candidate| candidate == key);
            if keep {
                if !presence.visible {
                    presence.show(true, now, reduce_motion);
                }
            } else if presence.visible {
                presence.show(false, now, reduce_motion);
            }
        }
        // 新加入的键按 settle-at-rest 默认挂载，避免未请求的隐式进场闪烁。
        for key in desired {
            if !self.entries.iter().any(|(existing, _)| existing == key) {
                self.entries
                    .push((key.to_owned(), Presence::new(true, self.duration)));
            }
        }
        self.tick(now);
    }

    /// Advances all tracked entries to `now` and unmounts any exited entry whose presence reached 0.
    pub fn tick(&mut self, now: Instant) {
        for (_, presence) in &mut self.entries {
            let _ = presence.tick(now);
        }
        self.entries.retain(|(_, presence)| presence.is_present());
    }

    /// Returns all currently mounted keys (including items playing their exit transition).
    #[must_use]
    pub fn mounted_keys(&self) -> Vec<&str> {
        self.entries.iter().map(|(k, _)| k.as_str()).collect()
    }

    /// Returns normalized presence progress (`0.0..=1.0`) for `key`, if currently mounted.
    #[must_use]
    pub fn progress_of(&self, key: &str) -> Option<f32> {
        let (_, presence) = self.entries.iter().find(|(k, _)| k == key)?;
        if presence.duration.is_zero() {
            Some(f32::from(presence.visible))
        } else {
            Some((presence.progress.as_secs_f64() / presence.duration.as_secs_f64()) as f32)
        }
    }

    /// Returns true while any item is actively entering or exiting.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.entries
            .iter()
            .any(|(_, presence)| presence.is_running())
    }
}
