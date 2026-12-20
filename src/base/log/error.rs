//! Structured error types returned by `apex-log` initialization and parsing.

use std::error::Error;
use std::fmt;

/// Errors produced when configuring or initializing `apex-log`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogError {
    /// The global logger has already been initialized in this process.
    AlreadyInitialized,
    /// A level string could not be parsed into a valid [`crate::log::Level`].
    InvalidLevel(String),
    /// A format string was neither `text` nor `json`.
    InvalidFormat(String),
    /// A target filter directive had an empty target or malformed syntax.
    InvalidDirective(String),
    /// An async sink queue capacity was configured to zero.
    ZeroQueueCapacity,
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyInitialized => {
                f.write_str("apex-log global logger is already initialized")
            }
            Self::InvalidLevel(raw) => write!(f, "invalid log level: '{raw}'"),
            Self::InvalidFormat(raw) => {
                write!(f, "invalid log format '{raw}', expected 'text' or 'json'")
            }
            Self::InvalidDirective(raw) => write!(f, "invalid log filter directive: '{raw}'"),
            Self::ZeroQueueCapacity => {
                f.write_str("async sink bounded queue capacity must be greater than zero")
            }
        }
    }
}

impl Error for LogError {}
