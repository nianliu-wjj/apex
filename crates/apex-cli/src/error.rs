//! Structured errors for `apex-cli` commands, packaging, signing, and delta updates.

use thiserror::Error;

/// Errors returned by `apex-cli` operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CliError {
    /// Invalid CLI arguments or missing required flags.
    #[error("invalid command arguments: {0}")]
    InvalidArgs(String),
    /// Filesystem I/O failure with contextual operation path.
    #[error("filesystem error at {path}: {source}")]
    Io {
        /// Affected path.
        path: String,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },
    /// Invalid project identifier or target platform name.
    #[error("invalid identifier or target: {0}")]
    InvalidName(String),
    /// Cryptographic signature or digest verification failed.
    #[error("signature or checksum verification failed: {0}")]
    VerificationFailed(String),
    /// Update version attempted a downgrade or patch corruption occurred.
    #[error("update rejected: {0}")]
    UpdateRejected(String),
    /// Performance regression gate failed one or more hard thresholds.
    #[error("performance budget gate failed with {0} violation(s)")]
    BudgetFailed(usize),
}
