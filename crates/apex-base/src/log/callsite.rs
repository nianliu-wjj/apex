//! Static callsite metadata and epoch-invalidated interest caching.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use crate::log::level::{Level, STATIC_MAX_LEVEL};
use crate::log::runtime;

/// Cached filtering decision for a static [`Callsite`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Interest {
    /// Callsite has not yet been evaluated for the current filter epoch.
    Unknown = 0,
    /// Callsite is disabled under the current filter configuration.
    Never = 1,
    /// Callsite is enabled and should dispatch events.
    Always = 2,
}

impl Interest {
    #[must_use]
    const fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Never,
            2 => Self::Always,
            _ => Self::Unknown,
        }
    }
}

/// Per-invocation static callsite cache for sub-nanosecond disabled-path short-circuiting.
#[derive(Debug)]
pub struct Callsite {
    level: Level,
    target: &'static str,
    file: &'static str,
    line: u32,
    cached_epoch: AtomicU64,
    cached_interest: AtomicU8,
}

impl Callsite {
    /// Constructs a static callsite descriptor.
    #[must_use]
    pub const fn new(level: Level, target: &'static str, file: &'static str, line: u32) -> Self {
        Self {
            level,
            target,
            file,
            line,
            cached_epoch: AtomicU64::new(0),
            cached_interest: AtomicU8::new(Interest::Unknown as u8),
        }
    }

    /// Returns the callsite severity level.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// Returns the callsite target name.
    #[must_use]
    pub const fn target(&self) -> &'static str {
        self.target
    }

    /// Returns the callsite source file.
    #[must_use]
    pub const fn file(&self) -> &'static str {
        self.file
    }

    /// Returns the callsite line number.
    #[must_use]
    pub const fn line(&self) -> u32 {
        self.line
    }

    /// Evaluates whether this callsite is enabled, using lock-free epoch-validated caching.
    #[inline]
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        if self.level as u8 > STATIC_MAX_LEVEL as u8 || self.level == Level::Off {
            return false;
        }
        // Fast global ceiling check avoids epoch and rule lookup when disabled globally.
        if !runtime::fast_global_check(self.level) {
            return false;
        }
        let current_epoch = runtime::filter_epoch();
        if self.cached_epoch.load(Ordering::Relaxed) == current_epoch {
            match Interest::from_u8(self.cached_interest.load(Ordering::Relaxed)) {
                Interest::Never => return false,
                Interest::Always => return true,
                Interest::Unknown => {}
            }
        }
        self.refresh_interest(current_epoch)
    }

    #[cold]
    fn refresh_interest(&self, current_epoch: u64) -> bool {
        let enabled = runtime::enabled_for(self.level, self.target);
        let interest = if enabled {
            Interest::Always
        } else {
            Interest::Never
        };
        self.cached_interest
            .store(interest as u8, Ordering::Relaxed);
        self.cached_epoch.store(current_epoch, Ordering::Release);
        enabled
    }
}
