//! Atomic key-value [`SettingsStore`] persistence with safe temp-file write + rename.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

/// Persistence error returned by [`SettingsStore`].
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PersistError {
    /// Underlying filesystem error.
    #[error("settings persistence I/O error at {path}: {source}")]
    Io {
        /// File path.
        path: String,
        /// OS error.
        #[source]
        source: std::io::Error,
    },
}

/// Atomic durable key-value settings store for user preferences and workspace state.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
    entries: BTreeMap<String, String>,
}

impl SettingsStore {
    /// Opens or initializes a settings file at `path`. Missing files start empty cleanly.
    ///
    /// # Errors
    /// Returns [`PersistError::Io`] if an existing file cannot be read.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, PersistError> {
        let path = path.into();
        let mut entries = BTreeMap::new();
        if path.exists() {
            let raw = fs::read_to_string(&path).map_err(|source| PersistError::Io {
                path: path.display().to_string(),
                source,
            })?;
            for line in raw.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    entries.insert(k.to_owned(), v.replace("\\n", "\n"));
                }
            }
        }
        Ok(Self { path, entries })
    }

    /// Reads a stored value by `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Updates a value in memory.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }

    /// Removes a key from memory.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.entries.remove(key)
    }

    /// Atomically persists all entries via a sibling `.tmp` file + rename.
    ///
    /// # Errors
    /// Returns [`PersistError::Io`] if writing or renaming fails.
    pub fn flush(&self) -> Result<(), PersistError> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|source| PersistError::Io {
                path: parent.display().to_string(),
                source,
            })?;
        }
        let mut encoded = String::new();
        for (k, v) in &self.entries {
            encoded.push_str(k);
            encoded.push('=');
            encoded.push_str(&v.replace('\n', "\\n"));
            encoded.push('\n');
        }
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, encoded).map_err(|source| PersistError::Io {
            path: tmp.display().to_string(),
            source,
        })?;
        fs::rename(&tmp, &self.path).map_err(|source| PersistError::Io {
            path: self.path.display().to_string(),
            source,
        })?;
        Ok(())
    }

    /// Backing file path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}
