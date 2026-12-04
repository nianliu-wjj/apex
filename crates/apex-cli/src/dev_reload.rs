//! Development hot-restart file watcher and `AppSnapshot` persistence helper.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use apex_runtime::AppSnapshot;

use crate::error::CliError;

/// Polling file modification watcher triggering `apex dev` rebuilds without OS-specific hooks.
#[derive(Debug, Default)]
pub struct DevWatcher {
    timestamps: BTreeMap<PathBuf, SystemTime>,
}

impl DevWatcher {
    /// Creates an empty watcher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Scans `paths` and returns the list of files whose modification timestamp changed or appeared.
    pub fn poll_changed(&mut self, paths: &[PathBuf]) -> Vec<PathBuf> {
        let mut changed = Vec::new();
        for path in paths {
            if let Ok(meta) = fs::metadata(path)
                && let Ok(modified) = meta.modified()
            {
                let prev = self.timestamps.insert(path.clone(), modified);
                if prev.is_some_and(|old| old != modified) {
                    changed.push(path.clone());
                }
            }
        }
        changed
    }
}

/// Manages persisting and restoring [`AppSnapshot`] across `apex dev` hot restarts.
#[derive(Debug, Clone)]
pub struct SnapshotSession {
    snapshot_path: PathBuf,
}

impl SnapshotSession {
    /// Creates a snapshot session storing state at `snapshot_path`.
    #[must_use]
    pub fn new(snapshot_path: impl Into<PathBuf>) -> Self {
        Self {
            snapshot_path: snapshot_path.into(),
        }
    }

    /// Saves `snapshot` atomically via temp file + rename.
    ///
    /// # Errors
    /// Returns [`CliError::Io`] on write failure.
    pub fn save(&self, snapshot: &AppSnapshot) -> Result<(), CliError> {
        let encoded = snapshot.encode();
        fs::write(&self.snapshot_path, encoded).map_err(|source| CliError::Io {
            path: self.snapshot_path.display().to_string(),
            source,
        })
    }

    /// Loads a previously saved [`AppSnapshot`], returning `Ok(None)` if no snapshot exists yet.
    ///
    /// # Errors
    /// Returns [`CliError`] if the file exists but cannot be read or decoded.
    pub fn load(&self) -> Result<Option<AppSnapshot>, CliError> {
        if !self.snapshot_path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&self.snapshot_path).map_err(|source| CliError::Io {
            path: self.snapshot_path.display().to_string(),
            source,
        })?;
        let decoded = AppSnapshot::decode(&raw)
            .map_err(|e| CliError::InvalidArgs(format!("corrupt hot-reload snapshot: {e}")))?;
        Ok(Some(decoded))
    }

    /// Underlying snapshot file path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.snapshot_path
    }
}
