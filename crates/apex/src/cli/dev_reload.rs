//! Development hot-restart file watcher, workspace content fingerprinting, and atomic `AppSnapshot` persistence.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use apex::runtime::AppSnapshot;

use crate::cli::error::CliError;
use crate::cli::signer::sha256_hex;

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

/// Computes a deterministic SHA-256 content fingerprint across all files under `root`,
/// skipping build artifacts (`target`) and VCS metadata (`.git`).
///
/// # Errors
/// Returns [`CliError::Io`] if `root` cannot be traversed.
pub fn compute_workspace_fingerprint(root: &Path) -> Result<String, CliError> {
    let mut files = Vec::new();
    collect_source_files(root, &mut files)?;
    files.sort();
    let mut digest_input = Vec::new();
    for file in files {
        let rel = file.strip_prefix(root).unwrap_or(&file);
        digest_input.extend_from_slice(rel.to_string_lossy().as_bytes());
        digest_input.push(0);
        let bytes = fs::read(&file).map_err(|source| CliError::Io {
            path: file.display().to_string(),
            source,
        })?;
        digest_input.extend_from_slice(&bytes);
        digest_input.push(0);
    }
    Ok(sha256_hex(&digest_input))
}

fn collect_source_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), CliError> {
    let entries = fs::read_dir(dir).map_err(|source| CliError::Io {
        path: dir.display().to_string(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| CliError::Io {
            path: dir.display().to_string(),
            source,
        })?;
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && matches!(name, "target" | ".git")
        {
            continue;
        }
        if path.is_dir() {
            collect_source_files(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

/// Manages persisting and restoring [`AppSnapshot`] atomically across `apex dev` hot restarts.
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

    /// Saves `snapshot` atomically via a sibling `.tmp` file + rename so crashes never corrupt state.
    ///
    /// # Errors
    /// Returns [`CliError::Io`] on write or rename failure.
    pub fn save(&self, snapshot: &AppSnapshot) -> Result<(), CliError> {
        if let Some(parent) = self.snapshot_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|source| CliError::Io {
                path: parent.display().to_string(),
                source,
            })?;
        }
        let encoded = snapshot.encode();
        let tmp_path = self.snapshot_path.with_extension("snapshot.tmp");
        fs::write(&tmp_path, encoded).map_err(|source| CliError::Io {
            path: tmp_path.display().to_string(),
            source,
        })?;
        // 原子换入目标快照文件，避免热重启中途断电造成半写损坏。
        fs::rename(&tmp_path, &self.snapshot_path).map_err(|source| CliError::Io {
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
