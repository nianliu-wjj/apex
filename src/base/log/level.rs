//! Log verbosity levels and compile-time static pruning ceiling.

use std::fmt;
use std::str::FromStr;

use crate::log::error::LogError;

/// Severity level for log events and spans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Level {
    /// Disables all logging output.
    Off = 0,
    /// Unrecoverable failures or data integrity risks.
    Error = 1,
    /// Recoverable anomalies, fallbacks, or backpressure skips.
    Warn = 2,
    /// Low-frequency lifecycle transitions (window creation, startup, theme switch).
    Info = 3,
    /// Frame, input, layout, and rendering pipeline diagnostics.
    Debug = 4,
    /// Per-node, per-glyph, or per-draw fine-grained trace details.
    Trace = 5,
}

impl Level {
    /// Converts the level to its compact integer representation.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Reconstructs a [`Level`] from its integer representation, clamping invalid values to `Off`.
    #[must_use]
    pub const fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Error,
            2 => Self::Warn,
            3 => Self::Info,
            4 => Self::Debug,
            5 => Self::Trace,
            _ => Self::Off,
        }
    }

    /// Returns the uppercase fixed label used in formatted log records.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
            Self::Trace => "TRACE",
        }
    }

    /// Returns the ANSI color escape prefix for terminal output.
    #[must_use]
    pub(crate) const fn ansi_color(self) -> &'static str {
        match self {
            Self::Error => "\x1b[31m",
            Self::Warn => "\x1b[33m",
            Self::Info => "\x1b[32m",
            Self::Debug => "\x1b[36m",
            Self::Trace => "\x1b[90m",
            Self::Off => "",
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Level {
    type Err = LogError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" => Ok(Self::Off),
            "error" => Ok(Self::Error),
            "warn" | "warning" => Ok(Self::Warn),
            "info" => Ok(Self::Info),
            "debug" => Ok(Self::Debug),
            "trace" => Ok(Self::Trace),
            other => Err(LogError::InvalidLevel(other.to_owned())),
        }
    }
}

/// Compile-time maximum enabled log level controlled by crate feature flags.
///
/// Follows Cargo's additive feature unification rule: when multiple `max_level_*` features are
/// active simultaneously (such as under `--all-features`), the most permissive ceiling wins.
/// Events above this ceiling are eliminated at compile time with zero runtime cost.
pub const STATIC_MAX_LEVEL: Level = {
    #[cfg(all(not(debug_assertions), feature = "release_max_level_trace"))]
    {
        Level::Trace
    }
    #[cfg(all(
        not(debug_assertions),
        not(feature = "release_max_level_trace"),
        feature = "release_max_level_debug"
    ))]
    {
        Level::Debug
    }
    #[cfg(all(
        not(debug_assertions),
        not(any(
            feature = "release_max_level_trace",
            feature = "release_max_level_debug"
        )),
        feature = "release_max_level_info"
    ))]
    {
        Level::Info
    }
    #[cfg(all(
        not(debug_assertions),
        not(any(
            feature = "release_max_level_trace",
            feature = "release_max_level_debug",
            feature = "release_max_level_info"
        )),
        feature = "release_max_level_warn"
    ))]
    {
        Level::Warn
    }
    #[cfg(all(
        not(debug_assertions),
        not(any(
            feature = "release_max_level_trace",
            feature = "release_max_level_debug",
            feature = "release_max_level_info",
            feature = "release_max_level_warn"
        )),
        feature = "release_max_level_error"
    ))]
    {
        Level::Error
    }
    #[cfg(all(
        not(debug_assertions),
        not(any(
            feature = "release_max_level_trace",
            feature = "release_max_level_debug",
            feature = "release_max_level_info",
            feature = "release_max_level_warn",
            feature = "release_max_level_error"
        )),
        feature = "release_max_level_off"
    ))]
    {
        Level::Off
    }
    #[cfg(not(all(
        not(debug_assertions),
        any(
            feature = "release_max_level_off",
            feature = "release_max_level_error",
            feature = "release_max_level_warn",
            feature = "release_max_level_info",
            feature = "release_max_level_debug",
            feature = "release_max_level_trace"
        )
    )))]
    {
        #[cfg(feature = "max_level_trace")]
        {
            Level::Trace
        }
        #[cfg(all(not(feature = "max_level_trace"), feature = "max_level_debug"))]
        {
            Level::Debug
        }
        #[cfg(all(
            not(any(feature = "max_level_trace", feature = "max_level_debug")),
            feature = "max_level_info"
        ))]
        {
            Level::Info
        }
        #[cfg(all(
            not(any(
                feature = "max_level_trace",
                feature = "max_level_debug",
                feature = "max_level_info"
            )),
            feature = "max_level_warn"
        ))]
        {
            Level::Warn
        }
        #[cfg(all(
            not(any(
                feature = "max_level_trace",
                feature = "max_level_debug",
                feature = "max_level_info",
                feature = "max_level_warn"
            )),
            feature = "max_level_error"
        ))]
        {
            Level::Error
        }
        #[cfg(all(
            not(any(
                feature = "max_level_trace",
                feature = "max_level_debug",
                feature = "max_level_info",
                feature = "max_level_warn",
                feature = "max_level_error"
            )),
            feature = "max_level_off"
        ))]
        {
            Level::Off
        }
        #[cfg(not(any(
            feature = "max_level_off",
            feature = "max_level_error",
            feature = "max_level_warn",
            feature = "max_level_info",
            feature = "max_level_debug",
            feature = "max_level_trace"
        )))]
        {
            Level::Trace
        }
    }
};
