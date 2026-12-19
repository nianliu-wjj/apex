//! Session layout persistence (`SavedLayout`), atomic crash-recovery checkpoints (`RecoveryStore`),
//! and unified document lifecycle shell (`DocumentEngine` + `DocumentHost`)
//! (`docs/IMPLEMENTATION.md` §18.3, §19.7).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use thiserror::Error;

/// Error returned by layout serialization or recovery checkpoint operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RecoveryError {
    /// Underlying filesystem error.
    #[error("recovery I/O error at {path}: {source}")]
    Io {
        /// Path involved.
        path: String,
        /// OS error.
        #[source]
        source: io::Error,
    },
    /// Strict layout parser encountered invalid syntax or unknown fields.
    #[error("invalid saved layout: {0}")]
    InvalidLayout(String),
}

/// Recursive workspace split-pane layout model (`docs/IMPLEMENTATION.md` §18.3).
#[derive(Debug, Clone, PartialEq)]
pub enum SavedLayout {
    /// Leaf pane launching a shell or document view inside `folder`.
    Pane {
        /// Executable or view identifier.
        shell: String,
        /// Command-line arguments.
        args: Vec<String>,
        /// Working directory validated during restoration.
        folder: PathBuf,
    },
    /// Binary split node dividing space horizontally (`down == false`) or vertically (`down == true`).
    Split {
        /// `true` for vertical top/bottom split; `false` for horizontal left/right split.
        down: bool,
        /// Primary child share fraction clamped into `(0.05..=0.95)`.
        share: f32,
        /// First child subtree.
        first: Box<Self>,
        /// Second child subtree.
        second: Box<Self>,
    },
}

impl SavedLayout {
    /// Creates a leaf [`SavedLayout::Pane`].
    #[must_use]
    pub fn pane(
        shell: impl Into<String>,
        args: impl IntoIterator<Item = impl Into<String>>,
        folder: impl Into<PathBuf>,
    ) -> Self {
        Self::Pane {
            shell: shell.into(),
            args: args.into_iter().map(Into::into).collect(),
            folder: folder.into(),
        }
    }

    /// Creates a binary [`SavedLayout::Split`] node with `share` clamped into `0.05..=0.95`.
    #[must_use]
    pub fn split(down: bool, share: f32, first: Self, second: Self) -> Self {
        let clamped = if share.is_finite() {
            share.clamp(0.05, 0.95)
        } else {
            0.5
        };
        Self::Split {
            down,
            share: clamped,
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    /// Prunes panes whose backing `folder` no longer exists on disk, collapsing single-child splits
    /// cleanly so restored sessions never open broken panes (`docs/IMPLEMENTATION.md` §18.3).
    #[must_use]
    pub fn prune_missing(&self) -> Option<Self> {
        match self {
            Self::Pane { folder, .. } => {
                if folder.exists() {
                    Some(self.clone())
                } else {
                    #[cfg(feature = "logging")]
                    apex::log::debug!(
                        target: "apex::app::recovery",
                        folder = %folder.display(),
                        "pruning stale pane with missing folder"
                    );
                    None
                }
            }
            Self::Split {
                down,
                share,
                first,
                second,
            } => match (first.prune_missing(), second.prune_missing()) {
                (Some(a), Some(b)) => Some(Self::split(*down, *share, a, b)),
                (Some(only), None) | (None, Some(only)) => Some(only),
                (None, None) => None,
            },
        }
    }

    /// Serializes this layout tree in preorder strict text format.
    #[must_use]
    pub fn to_strict_text(&self) -> String {
        let mut out = String::new();
        self.write_preorder(&mut out);
        out
    }

    /// Parses a preorder layout tree strictly, rejecting unknown fields or malformed lines.
    ///
    /// # Errors
    /// Returns [`RecoveryError::InvalidLayout`] when any unknown key, malformed value,
    /// or trailing line is encountered.
    pub fn from_strict_text(raw: &str) -> Result<Self, RecoveryError> {
        let lines: Vec<&str> = raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            return Err(RecoveryError::InvalidLayout("empty layout".to_owned()));
        }
        let mut idx = 0usize;
        let layout = parse_node(&lines, &mut idx)?;
        if idx != lines.len() {
            return Err(RecoveryError::InvalidLayout(format!(
                "unexpected trailing line at index {idx}"
            )));
        }
        Ok(layout)
    }

    fn write_preorder(&self, out: &mut String) {
        match self {
            Self::Pane {
                shell,
                args,
                folder,
            } => {
                out.push_str("pane|shell=");
                out.push_str(&escape_field(shell));
                out.push_str("|args=");
                let joined_args: Vec<String> = args.iter().map(|a| escape_arg(a)).collect();
                out.push_str(&joined_args.join(","));
                out.push_str("|folder=");
                out.push_str(&escape_field(&folder.to_string_lossy()));
                out.push('\n');
            }
            Self::Split {
                down,
                share,
                first,
                second,
            } => {
                out.push_str("split|down=");
                out.push_str(if *down { "true" } else { "false" });
                out.push_str("|share=");
                out.push_str(&format!("{share:.6}"));
                out.push('\n');
                first.write_preorder(out);
                second.write_preorder(out);
            }
        }
    }
}

fn parse_node(lines: &[&str], idx: &mut usize) -> Result<SavedLayout, RecoveryError> {
    let Some(&line) = lines.get(*idx) else {
        return Err(RecoveryError::InvalidLayout(
            "unexpected end of layout tree".to_owned(),
        ));
    };
    *idx += 1;
    let mut parts = line.split('|');
    let Some(kind) = parts.next() else {
        return Err(RecoveryError::InvalidLayout("missing node kind".to_owned()));
    };
    match kind {
        "pane" => {
            let mut shell: Option<String> = None;
            let mut args: Vec<String> = Vec::new();
            let mut folder: Option<PathBuf> = None;
            for field in parts {
                let Some((k, v)) = field.split_once('=') else {
                    return Err(RecoveryError::InvalidLayout(format!(
                        "malformed pane field '{field}'"
                    )));
                };
                match k {
                    "shell" => shell = Some(unescape_field(v)),
                    "args" => {
                        if !v.is_empty() {
                            args = v.split(',').map(unescape_arg).collect();
                        }
                    }
                    "folder" => folder = Some(PathBuf::from(unescape_field(v))),
                    unknown => {
                        return Err(RecoveryError::InvalidLayout(format!(
                            "unknown pane field '{unknown}'"
                        )));
                    }
                }
            }
            let shell = shell.ok_or_else(|| {
                RecoveryError::InvalidLayout("pane missing required 'shell'".to_owned())
            })?;
            let folder = folder.ok_or_else(|| {
                RecoveryError::InvalidLayout("pane missing required 'folder'".to_owned())
            })?;
            Ok(SavedLayout::Pane {
                shell,
                args,
                folder,
            })
        }
        "split" => {
            let mut down: Option<bool> = None;
            let mut share: Option<f32> = None;
            for field in parts {
                let Some((k, v)) = field.split_once('=') else {
                    return Err(RecoveryError::InvalidLayout(format!(
                        "malformed split field '{field}'"
                    )));
                };
                match k {
                    "down" => {
                        down = match v {
                            "true" => Some(true),
                            "false" => Some(false),
                            other => {
                                return Err(RecoveryError::InvalidLayout(format!(
                                    "invalid split down value '{other}'"
                                )));
                            }
                        };
                    }
                    "share" => {
                        let parsed = v.parse::<f32>().map_err(|_| {
                            RecoveryError::InvalidLayout(format!("invalid split share '{v}'"))
                        })?;
                        share = Some(parsed);
                    }
                    unknown => {
                        return Err(RecoveryError::InvalidLayout(format!(
                            "unknown split field '{unknown}'"
                        )));
                    }
                }
            }
            let down = down.ok_or_else(|| {
                RecoveryError::InvalidLayout("split missing required 'down'".to_owned())
            })?;
            let share = share.ok_or_else(|| {
                RecoveryError::InvalidLayout("split missing required 'share'".to_owned())
            })?;
            let first = parse_node(lines, idx)?;
            let second = parse_node(lines, idx)?;
            Ok(SavedLayout::split(down, share, first, second))
        }
        other => Err(RecoveryError::InvalidLayout(format!(
            "unknown layout node kind '{other}'"
        ))),
    }
}

fn escape_field(raw: &str) -> String {
    raw.replace('%', "%25")
        .replace('|', "%7C")
        .replace('\n', "%0A")
}

fn unescape_field(raw: &str) -> String {
    raw.replace("%0A", "\n")
        .replace("%7C", "|")
        .replace("%25", "%")
}

fn escape_arg(raw: &str) -> String {
    escape_field(raw).replace(',', "%2C")
}

fn unescape_arg(raw: &str) -> String {
    unescape_field(&raw.replace("%2C", ","))
}

/// Atomic crash-recovery checkpoint metadata and payload (`docs/IMPLEMENTATION.md` §19.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPoint {
    doc_id: String,
    generation: u64,
    saved_at_unix_ms: u128,
    original_path: Option<PathBuf>,
    payload: Vec<u8>,
}

impl RecoveryPoint {
    /// Document identifier key.
    #[must_use]
    pub fn doc_id(&self) -> &str {
        &self.doc_id
    }

    /// Monotonic edit generation captured in this checkpoint.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// UNIX timestamp in milliseconds when the checkpoint was recorded.
    #[must_use]
    pub const fn saved_at_unix_ms(&self) -> u128 {
        self.saved_at_unix_ms
    }

    /// Original source path, if the document had a backing file.
    #[must_use]
    pub fn original_path(&self) -> Option<&Path> {
        self.original_path.as_deref()
    }

    /// Snapshot payload bytes.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

/// Directory-backed atomic checkpoint store (`tmp` + `rename`) for document crash recovery.
#[derive(Debug, Clone)]
pub struct RecoveryStore {
    root: PathBuf,
}

impl RecoveryStore {
    /// Creates a recovery store storing checkpoint artifacts inside `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Writes a new recovery checkpoint atomically for `doc_id` without modifying the original file.
    ///
    /// # Errors
    /// Returns [`RecoveryError::Io`] on filesystem failure.
    pub fn write_point(
        &self,
        doc_id: &str,
        generation: u64,
        original_path: Option<PathBuf>,
        payload: Vec<u8>,
    ) -> Result<RecoveryPoint, RecoveryError> {
        fs::create_dir_all(&self.root).map_err(|source| RecoveryError::Io {
            path: self.root.display().to_string(),
            source,
        })?;
        let saved_at_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let file = self.checkpoint_path(doc_id);
        let tmp = file.with_extension("tmp");
        let meta_header = format!(
            "v1\n{}\n{}\n{}\n",
            generation,
            saved_at_unix_ms,
            original_path
                .as_deref()
                .map_or_else(String::new, |p| p.to_string_lossy().into_owned())
        );
        let header_bytes = meta_header.as_bytes();
        let header_len = u32::try_from(header_bytes.len()).unwrap_or(u32::MAX);
        let mut blob = Vec::with_capacity(4 + header_bytes.len() + payload.len());
        blob.extend_from_slice(&header_len.to_le_bytes());
        blob.extend_from_slice(header_bytes);
        blob.extend_from_slice(&payload);

        fs::write(&tmp, &blob).map_err(|source| RecoveryError::Io {
            path: tmp.display().to_string(),
            source,
        })?;
        fs::rename(&tmp, &file).map_err(|source| RecoveryError::Io {
            path: file.display().to_string(),
            source,
        })?;
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex::app::recovery",
            doc_id = doc_id,
            generation = generation,
            bytes = payload.len(),
            "wrote atomic recovery checkpoint"
        );
        Ok(RecoveryPoint {
            doc_id: doc_id.to_owned(),
            generation,
            saved_at_unix_ms,
            original_path,
            payload,
        })
    }

    /// Loads the latest recovery checkpoint for `doc_id`, if present.
    ///
    /// # Errors
    /// Returns [`RecoveryError::Io`] or [`RecoveryError::InvalidLayout`] if the checkpoint is corrupt.
    pub fn load_latest(&self, doc_id: &str) -> Result<Option<RecoveryPoint>, RecoveryError> {
        let file = self.checkpoint_path(doc_id);
        if !file.exists() {
            return Ok(None);
        }
        let raw = fs::read(&file).map_err(|source| RecoveryError::Io {
            path: file.display().to_string(),
            source,
        })?;
        if raw.len() < 4 {
            return Err(RecoveryError::InvalidLayout(
                "truncated recovery checkpoint".to_owned(),
            ));
        }
        let header_len = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as usize;
        if raw.len() < 4 + header_len {
            return Err(RecoveryError::InvalidLayout(
                "corrupt recovery header length".to_owned(),
            ));
        }
        let header = String::from_utf8(raw[4..4 + header_len].to_vec())
            .map_err(|_| RecoveryError::InvalidLayout("non-UTF8 recovery header".to_owned()))?;
        let lines: Vec<&str> = header.lines().collect();
        if lines.len() < 4 || lines[0] != "v1" {
            return Err(RecoveryError::InvalidLayout(
                "unsupported recovery header version".to_owned(),
            ));
        }
        let generation = lines[1]
            .parse::<u64>()
            .map_err(|_| RecoveryError::InvalidLayout("invalid generation".to_owned()))?;
        let saved_at_unix_ms = lines[2]
            .parse::<u128>()
            .map_err(|_| RecoveryError::InvalidLayout("invalid timestamp".to_owned()))?;
        let original_path = if lines[3].is_empty() {
            None
        } else {
            Some(PathBuf::from(lines[3]))
        };
        let payload = raw[4 + header_len..].to_vec();
        Ok(Some(RecoveryPoint {
            doc_id: doc_id.to_owned(),
            generation,
            saved_at_unix_ms,
            original_path,
            payload,
        }))
    }

    /// Deletes the recovery checkpoint for `doc_id` after clean save or close.
    ///
    /// # Errors
    /// Returns [`RecoveryError::Io`] if removal fails for an existing file.
    pub fn clear(&self, doc_id: &str) -> Result<(), RecoveryError> {
        let file = self.checkpoint_path(doc_id);
        if file.exists() {
            fs::remove_file(&file).map_err(|source| RecoveryError::Io {
                path: file.display().to_string(),
                source,
            })?;
        }
        Ok(())
    }

    fn checkpoint_path(&self, doc_id: &str) -> PathBuf {
        // 用 FNV-1a 64-bit 稳定哈希映射文件名，避免 doc_id 含路径分隔符或跨平台非法字符。
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in doc_id.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        self.root.join(format!("ckpt_{hash:016x}.apexckpt"))
    }
}

/// Explicit document persistence or close risk surfaced to the user before destructive actions
/// (`docs/IMPLEMENTATION.md` §19.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentRisk {
    /// Document contains edits newer than the last saved version.
    UnsavedChanges,
    /// Saving in the target format may drop unsupported structures (for example PPTX sections).
    FormatLoss(String),
    /// Source document is encrypted; autosave must never overwrite original file directly.
    EncryptedSource,
    /// Backing file changed externally since load.
    ExternalModified,
}

/// Unified document-engine contract separating application shell lifecycle from domain kernels
/// (`docs/IMPLEMENTATION.md` §19.7).
pub trait DocumentEngine {
    /// Opaque document handle managed by the engine.
    type Doc: Clone + AsRef<str>;

    /// Loads a document from `path`.
    ///
    /// # Errors
    /// Returns an I/O error if loading fails.
    fn load(&mut self, path: &Path) -> io::Result<Self::Doc>;

    /// Writes `doc` to `path`.
    ///
    /// # Errors
    /// Returns an I/O error if writing fails.
    fn save(&mut self, doc: &Self::Doc, path: &Path) -> io::Result<()>;

    /// Produces an opaque checkpoint snapshot of `doc` for crash recovery.
    ///
    /// # Errors
    /// Returns an I/O error if snapshotting fails.
    fn snapshot_bytes(&self, doc: &Self::Doc) -> io::Result<Vec<u8>>;

    /// Restores `doc` from a checkpoint snapshot produced by [`Self::snapshot_bytes`].
    ///
    /// # Errors
    /// Returns an I/O error if restoration fails.
    fn restore_bytes(&mut self, doc: &Self::Doc, bytes: &[u8]) -> io::Result<()>;

    /// Closes `doc` and releases engine resources.
    ///
    /// # Errors
    /// Returns an I/O error if closing fails.
    fn close(&mut self, doc: &Self::Doc) -> io::Result<()>;

    /// Restarts the underlying engine/worker after a crash.
    ///
    /// # Errors
    /// Returns an I/O error if restart fails.
    fn restart(&mut self) -> io::Result<()>;

    /// Returns `true` when all queued user input has been delivered to the kernel.
    fn settled(&self, doc: &Self::Doc) -> bool;

    /// Returns the monotonic edit generation of `doc`.
    fn edited_generation(&self, doc: &Self::Doc) -> u64;

    /// Reports any active [`DocumentRisk`] items before save or close.
    fn risks(&self, doc: &Self::Doc) -> Vec<DocumentRisk>;
}

/// Reusable document host coordinating a [`DocumentEngine`] with atomic [`RecoveryStore`]
/// checkpoints and crash-restart recovery (`docs/IMPLEMENTATION.md` §19.7).
#[derive(Debug)]
pub struct DocumentHost<E: DocumentEngine> {
    engine: E,
    recovery: RecoveryStore,
}

impl<E: DocumentEngine> DocumentHost<E> {
    /// Creates a host wrapping `engine` and `recovery`.
    #[must_use]
    pub const fn new(engine: E, recovery: RecoveryStore) -> Self {
        Self { engine, recovery }
    }

    /// Borrows the underlying engine.
    #[must_use]
    pub const fn engine(&self) -> &E {
        &self.engine
    }

    /// Mutably borrows the underlying engine.
    pub fn engine_mut(&mut self) -> &mut E {
        &mut self.engine
    }

    /// Opens a document via the engine.
    ///
    /// # Errors
    /// Propagates engine load errors.
    pub fn open(&mut self, path: &Path) -> io::Result<E::Doc> {
        self.engine.load(path)
    }

    /// Writes an atomic crash-recovery checkpoint for `doc`.
    ///
    /// # Errors
    /// Returns [`RecoveryError`] if snapshotting or writing fails.
    pub fn checkpoint(
        &self,
        doc: &E::Doc,
        original_path: Option<PathBuf>,
    ) -> Result<RecoveryPoint, RecoveryError> {
        let bytes = self
            .engine
            .snapshot_bytes(doc)
            .map_err(|source| RecoveryError::Io {
                path: doc.as_ref().to_owned(),
                source,
            })?;
        let generation = self.engine.edited_generation(doc);
        self.recovery
            .write_point(doc.as_ref(), generation, original_path, bytes)
    }

    /// Restarts the engine after a simulated or real crash and restores the latest checkpoint
    /// for `doc` if one exists, returning `true` when recovery succeeded.
    ///
    /// # Errors
    /// Returns [`RecoveryError`] on restart, load, or restore failure.
    pub fn restart_and_recover(&mut self, doc: &E::Doc) -> Result<bool, RecoveryError> {
        self.engine.restart().map_err(|source| RecoveryError::Io {
            path: doc.as_ref().to_owned(),
            source,
        })?;
        if let Some(point) = self.recovery.load_latest(doc.as_ref())? {
            self.engine
                .restore_bytes(doc, point.payload())
                .map_err(|source| RecoveryError::Io {
                    path: doc.as_ref().to_owned(),
                    source,
                })?;
            #[cfg(feature = "logging")]
            apex::log::info!(
                target: "apex::app::recovery",
                doc_id = doc.as_ref(),
                generation = point.generation(),
                "restarted document engine and restored recovery checkpoint"
            );
            return Ok(true);
        }
        Ok(false)
    }

    /// Saves `doc` to `path` and clears any obsolete recovery checkpoint.
    ///
    /// # Errors
    /// Returns [`RecoveryError`] on save or cleanup error.
    pub fn save(&mut self, doc: &E::Doc, path: &Path) -> Result<(), RecoveryError> {
        self.engine
            .save(doc, path)
            .map_err(|source| RecoveryError::Io {
                path: path.display().to_string(),
                source,
            })?;
        self.recovery.clear(doc.as_ref())
    }

    /// Returns active persistence/close risks for `doc`.
    #[must_use]
    pub fn risks(&self, doc: &E::Doc) -> Vec<DocumentRisk> {
        self.engine.risks(doc)
    }

    /// Closes `doc` and removes its recovery checkpoint.
    ///
    /// # Errors
    /// Returns [`RecoveryError`] if closing or cleanup fails.
    pub fn close(&mut self, doc: &E::Doc) -> Result<(), RecoveryError> {
        self.engine.close(doc).map_err(|source| RecoveryError::Io {
            path: doc.as_ref().to_owned(),
            source,
        })?;
        self.recovery.clear(doc.as_ref())
    }
}
