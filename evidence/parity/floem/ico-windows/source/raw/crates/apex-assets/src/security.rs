//! Asset security scoping (extension allowlist, traversal defense) and bounded LRU memory cache.

use std::collections::{HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};

use apex_core::PhysicalSize;
use thiserror::Error;

/// Default maximum encoded single-asset file size (20 MiB).
pub const DEFAULT_MAX_ASSET_FILE_BYTES: usize = 20 * 1024 * 1024;

/// Default maximum decoded raster pixel count (4 megapixels).
pub const DEFAULT_MAX_DECODED_PIXELS: u64 = 4_000_000;

/// Default maximum decoded image cache budget (48 MiB).
pub const DEFAULT_ASSET_CACHE_BUDGET_BYTES: usize = 48 * 1024 * 1024;

/// Validation error raised when a requested asset violates security or resource budgets.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AssetSecurityError {
    /// Path attempted directory traversal (`..`) or escaped the document asset scope.
    #[error("Asset path escaped the allowed document scope.")]
    PathTraversal,
    /// File extension is missing or not present in the configured allowlist.
    #[error("Asset extension is not allowed by the configured security policy.")]
    DisallowedExtension,
    /// Encoded byte size exceeded the configured limit.
    #[error("Asset encoded size {bytes} exceeds limit {limit}.")]
    FileTooLarge {
        /// Observed encoded bytes.
        bytes: usize,
        /// Configured upper bound.
        limit: usize,
    },
    /// Decoded pixel count exceeded the configured pixel budget.
    #[error("Decoded image {pixels} pixels exceeds budget {limit}.")]
    PixelBudgetExceeded {
        /// Observed width * height pixels.
        pixels: u64,
        /// Configured upper bound.
        limit: u64,
    },
}

/// Per-document asset security policy restricting relative paths, extensions, and decode budgets.
#[derive(Debug, Clone)]
pub struct AssetScope {
    root: PathBuf,
    allowed_extensions: Vec<String>,
    max_file_bytes: usize,
    max_decoded_pixels: u64,
}

impl AssetScope {
    /// Creates an asset scope rooted at `root` with standard image extension allowlist and budgets.
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            allowed_extensions: vec![
                String::from("png"),
                String::from("jpg"),
                String::from("jpeg"),
                String::from("webp"),
                String::from("gif"),
                String::from("ico"),
                String::from("svg"),
            ],
            max_file_bytes: DEFAULT_MAX_ASSET_FILE_BYTES,
            max_decoded_pixels: DEFAULT_MAX_DECODED_PIXELS,
        }
    }

    /// Replaces the allowed lowercase extension list.
    #[must_use]
    pub fn with_allowed_extensions<I, S>(mut self, exts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.allowed_extensions = exts
            .into_iter()
            .map(|e| e.as_ref().trim_start_matches('.').to_ascii_lowercase())
            .collect();
        self
    }

    /// Sets the maximum accepted encoded file size in bytes.
    #[must_use]
    pub const fn with_max_file_bytes(mut self, bytes: usize) -> Self {
        self.max_file_bytes = bytes;
        self
    }

    /// Sets the maximum decoded pixel budget (`width * height`).
    #[must_use]
    pub const fn with_max_decoded_pixels(mut self, pixels: u64) -> Self {
        self.max_decoded_pixels = pixels;
        self
    }

    /// Validates that `relative` stays inside `root` without traversal and carries an allowed extension.
    ///
    /// # Errors
    /// Returns [`AssetSecurityError::PathTraversal`] or [`AssetSecurityError::DisallowedExtension`].
    pub fn validate_relative_path(&self, relative: &Path) -> Result<PathBuf, AssetSecurityError> {
        if relative.is_absolute() {
            return Err(AssetSecurityError::PathTraversal);
        }
        let mut normalized = PathBuf::new();
        for comp in relative.components() {
            match comp {
                Component::Normal(part) => normalized.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(AssetSecurityError::PathTraversal);
                }
            }
        }
        if normalized.as_os_str().is_empty() {
            return Err(AssetSecurityError::PathTraversal);
        }
        let ext = normalized
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .ok_or(AssetSecurityError::DisallowedExtension)?;
        if !self
            .allowed_extensions
            .iter()
            .any(|allowed| allowed == &ext)
        {
            return Err(AssetSecurityError::DisallowedExtension);
        }
        Ok(self.root.join(normalized))
    }

    /// Validates that an encoded asset payload fits within `max_file_bytes`.
    ///
    /// # Errors
    /// Returns [`AssetSecurityError::FileTooLarge`] when `bytes > max_file_bytes`.
    pub fn validate_encoded_size(&self, bytes: usize) -> Result<(), AssetSecurityError> {
        if bytes > self.max_file_bytes {
            return Err(AssetSecurityError::FileTooLarge {
                bytes,
                limit: self.max_file_bytes,
            });
        }
        Ok(())
    }

    /// Validates that decoded raster dimensions fit within `max_decoded_pixels`.
    ///
    /// # Errors
    /// Returns [`AssetSecurityError::PixelBudgetExceeded`] when `width * height > max_decoded_pixels`.
    pub fn validate_decoded_dimensions(
        &self,
        size: PhysicalSize,
    ) -> Result<(), AssetSecurityError> {
        let pixels = u64::from(*size.width()).saturating_mul(u64::from(*size.height()));
        if pixels > self.max_decoded_pixels {
            return Err(AssetSecurityError::PixelBudgetExceeded {
                pixels,
                limit: self.max_decoded_pixels,
            });
        }
        Ok(())
    }
}

/// Byte-budgeted LRU accounting table for decoded image/asset caching (default 48 MiB).
#[derive(Debug, Clone)]
pub struct AssetBudgetCache {
    budget_bytes: usize,
    used_bytes: usize,
    sizes: HashMap<String, usize>,
    lru: VecDeque<String>,
}

impl Default for AssetBudgetCache {
    fn default() -> Self {
        Self::new(DEFAULT_ASSET_CACHE_BUDGET_BYTES)
    }
}

impl AssetBudgetCache {
    /// Creates a cache tracker capped at `budget_bytes`.
    #[must_use]
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_bytes,
            used_bytes: 0,
            sizes: HashMap::new(),
            lru: VecDeque::new(),
        }
    }

    /// Inserts or updates `key` with decoded byte footprint `bytes`, returning evicted LRU keys.
    pub fn insert(&mut self, key: impl Into<String>, bytes: usize) -> Vec<String> {
        let key = key.into();
        if let Some(old) = self.sizes.remove(&key) {
            self.used_bytes = self.used_bytes.saturating_sub(old);
            self.lru.retain(|k| k != &key);
        }
        let mut evicted = Vec::new();
        // 插入前先按最久未使用顺序淘汰旧条目，保证总内存不突破预算。
        while self.used_bytes.saturating_add(bytes) > self.budget_bytes {
            let Some(victim) = self.lru.pop_front() else {
                break;
            };
            if let Some(victim_bytes) = self.sizes.remove(&victim) {
                self.used_bytes = self.used_bytes.saturating_sub(victim_bytes);
            }
            evicted.push(victim);
        }
        if bytes <= self.budget_bytes {
            self.sizes.insert(key.clone(), bytes);
            self.lru.push_back(key);
            self.used_bytes += bytes;
        }
        evicted
    }

    /// Marks `key` as most recently used; returns `true` if present.
    pub fn touch(&mut self, key: &str) -> bool {
        if !self.sizes.contains_key(key) {
            return false;
        }
        self.lru.retain(|k| k != key);
        self.lru.push_back(key.to_string());
        true
    }

    /// Total currently resident asset bytes.
    #[must_use]
    pub const fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    /// Configured memory ceiling in bytes.
    #[must_use]
    pub const fn budget_bytes(&self) -> usize {
        self.budget_bytes
    }
}
