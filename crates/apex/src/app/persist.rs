//! Atomic key-value [`SettingsStore`] persistence with safe temp-file write + rename,
//! ChaCha20-Poly1305 authenticated encryption (`save_encrypted` / `load_encrypted`),
//! strict schema validation (`deny_unknown_fields`, never overwrites corrupt files),
//! and versioned schema migrations (`docs/SECURITY.md`, `docs/IMPLEMENTATION.md` §6.9, §11.3, §18.10).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, Generate, Key, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use thiserror::Error;

/// Header magic identifying an encrypted Apex settings payload (`APEXS1` + 12-byte nonce + AEAD ciphertext).
const ENCRYPTED_MAGIC: &[u8; 6] = b"APEXS1";
/// Nonce length in bytes for standard RFC 8439 ChaCha20-Poly1305.
const NONCE_LEN: usize = 12;
/// Reserved key storing the integer schema version inside serialized settings files.
const SCHEMA_VERSION_KEY: &str = "__schema_version";

type MigrationFn = Box<dyn Fn(&mut BTreeMap<String, String>) -> Result<(), String> + Send + Sync>;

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
    /// Authenticated encryption or decryption failed (never exposes key material or plaintext).
    #[error("settings authenticated encryption/decryption failed")]
    Crypto,
    /// Settings file syntax or metadata is corrupt; the file on disk is left untouched.
    #[error("corrupt settings file at {path}: {detail}")]
    CorruptFile {
        /// File path.
        path: String,
        /// Structural parse diagnostic.
        detail: String,
    },
    /// Unknown key encountered under strict schema enforcement (`deny_unknown_fields`).
    #[error("unknown settings key '{key}' in {path}")]
    UnknownKey {
        /// File path.
        path: String,
        /// Rejected key name.
        key: String,
    },
    /// Schema migration callback failed or no migration path exists.
    #[error("settings migration from v{from} failed: {detail}")]
    Migration {
        /// Version being migrated from.
        from: u32,
        /// Diagnostic detail.
        detail: String,
    },
}

/// Strict settings schema defining allowed keys (`deny_unknown_fields`) and stepwise version migrations.
pub struct SettingsSchema {
    version: u32,
    allowed_keys: BTreeSet<String>,
    migrations: BTreeMap<u32, MigrationFn>,
}

impl std::fmt::Debug for SettingsSchema {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsSchema")
            .field("version", &self.version)
            .field("allowed_keys", &self.allowed_keys)
            .field("migration_steps", &self.migrations.len())
            .finish()
    }
}

impl SettingsSchema {
    /// Creates a strict settings schema targeting `version` with an explicit allowlist of keys.
    #[must_use]
    pub fn new(version: u32, allowed_keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            version,
            allowed_keys: allowed_keys.into_iter().map(Into::into).collect(),
            migrations: BTreeMap::new(),
        }
    }

    /// Registers a migration step transforming entries from `from_version` to `from_version + 1`.
    #[must_use]
    pub fn with_migration<F>(mut self, from_version: u32, migrate: F) -> Self
    where
        F: Fn(&mut BTreeMap<String, String>) -> Result<(), String> + Send + Sync + 'static,
    {
        self.migrations.insert(from_version, Box::new(migrate));
        self
    }

    /// Target schema version.
    #[must_use]
    pub const fn version(&self) -> u32 {
        self.version
    }

    /// Checks whether `key` is permitted by this schema.
    #[must_use]
    pub fn allows_key(&self, key: &str) -> bool {
        key == SCHEMA_VERSION_KEY || self.allowed_keys.contains(key)
    }
}

/// Atomic durable key-value settings store for user preferences and workspace state.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
    schema_version: u32,
    entries: BTreeMap<String, String>,
}

impl SettingsStore {
    /// Opens or initializes a plaintext settings file at `path`. Missing files start empty cleanly.
    ///
    /// # Errors
    /// Returns [`PersistError::Io`] if an existing file cannot be read.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, PersistError> {
        let path = path.into();
        let mut entries = BTreeMap::new();
        let mut schema_version = 1;
        if path.exists() {
            let raw = fs::read_to_string(&path).map_err(|source| PersistError::Io {
                path: path.display().to_string(),
                source,
            })?;
            for line in raw.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    if k == SCHEMA_VERSION_KEY {
                        if let Ok(ver) = v.trim().parse::<u32>() {
                            schema_version = ver;
                        }
                    } else {
                        entries.insert(k.to_owned(), unescape_value(v));
                    }
                }
            }
        }
        Ok(Self {
            path,
            schema_version,
            entries,
        })
    }

    /// Opens a plaintext settings file with strict schema validation (`deny_unknown_fields`).
    ///
    /// Any syntax corruption, unknown field, or invalid schema version returns an error immediately
    /// and **never** overwrites the file on disk (`docs/IMPLEMENTATION.md` §18.3, §18.10).
    ///
    /// # Errors
    /// Returns [`PersistError::Io`], [`PersistError::CorruptFile`], or [`PersistError::UnknownKey`].
    pub fn open_strict(
        path: impl Into<PathBuf>,
        schema: &SettingsSchema,
    ) -> Result<Self, PersistError> {
        let path = path.into();
        if !path.exists() {
            return Ok(Self {
                path,
                schema_version: schema.version(),
                entries: BTreeMap::new(),
            });
        }
        let raw = fs::read_to_string(&path).map_err(|source| PersistError::Io {
            path: path.display().to_string(),
            source,
        })?;
        // 严格解析每一行：拒绝未知字段与非法行，且绝不覆写磁盘上的损坏文件。
        let (schema_version, entries) = parse_strict_payload(&path, &raw, Some(schema))?;
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex::app::persist",
            schema_version = schema_version,
            entry_count = entries.len(),
            "loaded strict settings store"
        );
        Ok(Self {
            path,
            schema_version,
            entries,
        })
    }

    /// Runs registered stepwise schema migrations up to `schema.version()`.
    ///
    /// # Errors
    /// Returns [`PersistError::Migration`] if any step fails or a future downgrade is attempted.
    pub fn migrate(&mut self, schema: &SettingsSchema) -> Result<u32, PersistError> {
        if self.schema_version > schema.version() {
            return Err(PersistError::Migration {
                from: self.schema_version,
                detail: format!(
                    "file schema v{} is newer than supported v{}",
                    self.schema_version,
                    schema.version()
                ),
            });
        }
        while self.schema_version < schema.version() {
            let current = self.schema_version;
            if let Some(step) = schema.migrations.get(&current) {
                step(&mut self.entries).map_err(|detail| PersistError::Migration {
                    from: current,
                    detail,
                })?;
            }
            self.schema_version = current + 1;
            #[cfg(feature = "logging")]
            apex::log::info!(
                target: "apex::app::persist",
                from = current,
                to = self.schema_version,
                "migrated settings schema"
            );
        }
        Ok(self.schema_version)
    }

    /// Current schema version associated with this store.
    #[must_use]
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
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

    /// Atomically persists all entries in plaintext via a sibling `.tmp` file + rename.
    ///
    /// # Errors
    /// Returns [`PersistError::Io`] if writing or renaming fails.
    pub fn flush(&self) -> Result<(), PersistError> {
        let encoded = self.encode_payload();
        write_atomic(&self.path, encoded.as_bytes())
    }

    /// Encrypts and atomically persists sensitive settings using RFC 8439 ChaCha20-Poly1305
    /// with a fresh OS CSPRNG 12-byte nonce (`docs/SECURITY.md`).
    ///
    /// The caller must supply the 32-byte key from a system keychain or environment variable;
    /// Apex never generates, logs, or persists encryption keys.
    ///
    /// # Errors
    /// Returns [`PersistError::Crypto`] or [`PersistError::Io`].
    pub fn save_encrypted(&self, key: &[u8; 32]) -> Result<(), PersistError> {
        let plaintext = self.encode_payload();
        let cipher_key = Key::<ChaCha20Poly1305>::from(*key);
        let cipher = ChaCha20Poly1305::new(&cipher_key);
        // 每次落盘通过系统 CSPRNG 生成唯一 96-bit 随机 nonce，避免密文重放或密钥流复用。
        let nonce = Nonce::generate();
        let ciphertext = cipher
            .encrypt(&nonce, plaintext.as_bytes())
            .map_err(|_| PersistError::Crypto)?;

        let mut blob = Vec::with_capacity(ENCRYPTED_MAGIC.len() + NONCE_LEN + ciphertext.len());
        blob.extend_from_slice(ENCRYPTED_MAGIC);
        blob.extend_from_slice(nonce.as_slice());
        blob.extend_from_slice(&ciphertext);

        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex::app::persist",
            bytes = blob.len(),
            "persisting encrypted settings payload"
        );
        write_atomic(&self.path, &blob)
    }

    /// Loads and authenticates an encrypted settings file written by [`Self::save_encrypted`].
    ///
    /// # Errors
    /// Returns [`PersistError::Io`], [`PersistError::Crypto`], or [`PersistError::CorruptFile`].
    pub fn load_encrypted(path: impl Into<PathBuf>, key: &[u8; 32]) -> Result<Self, PersistError> {
        let path = path.into();
        let raw = fs::read(&path).map_err(|source| PersistError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let header_len = ENCRYPTED_MAGIC.len() + NONCE_LEN;
        if raw.len() < header_len || &raw[..ENCRYPTED_MAGIC.len()] != ENCRYPTED_MAGIC {
            return Err(PersistError::Crypto);
        }
        let mut nonce_bytes = [0u8; NONCE_LEN];
        nonce_bytes.copy_from_slice(&raw[ENCRYPTED_MAGIC.len()..header_len]);
        let nonce = Nonce::from(nonce_bytes);
        let cipher_key = Key::<ChaCha20Poly1305>::from(*key);
        let cipher = ChaCha20Poly1305::new(&cipher_key);
        let plaintext = cipher
            .decrypt(&nonce, &raw[header_len..])
            .map_err(|_| PersistError::Crypto)?;
        let text = String::from_utf8(plaintext).map_err(|_| PersistError::CorruptFile {
            path: path.display().to_string(),
            detail: "decrypted settings payload is not valid UTF-8".to_owned(),
        })?;
        let (schema_version, entries) = parse_strict_payload(&path, &text, None)?;
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex::app::persist",
            schema_version = schema_version,
            entry_count = entries.len(),
            "loaded encrypted settings store"
        );
        Ok(Self {
            path,
            schema_version,
            entries,
        })
    }

    /// Backing file path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn encode_payload(&self) -> String {
        let mut encoded = String::new();
        encoded.push_str(SCHEMA_VERSION_KEY);
        encoded.push('=');
        encoded.push_str(&self.schema_version.to_string());
        encoded.push('\n');
        for (k, v) in &self.entries {
            encoded.push_str(k);
            encoded.push('=');
            encoded.push_str(&escape_value(v));
            encoded.push('\n');
        }
        encoded
    }
}

fn escape_value(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('\n', "\\n")
}

fn unescape_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_strict_payload(
    path: &Path,
    raw: &str,
    schema: Option<&SettingsSchema>,
) -> Result<(u32, BTreeMap<String, String>), PersistError> {
    let mut entries = BTreeMap::new();
    let mut schema_version = 1u32;
    for (line_idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(PersistError::CorruptFile {
                path: path.display().to_string(),
                detail: format!("line {} missing '=' delimiter", line_idx + 1),
            });
        };
        let key = key.trim();
        if key.is_empty() {
            return Err(PersistError::CorruptFile {
                path: path.display().to_string(),
                detail: format!("line {} has empty key", line_idx + 1),
            });
        }
        if let Some(strict) = schema
            && !strict.allows_key(key)
        {
            return Err(PersistError::UnknownKey {
                path: path.display().to_string(),
                key: key.to_owned(),
            });
        }
        if key == SCHEMA_VERSION_KEY {
            schema_version =
                value
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| PersistError::CorruptFile {
                        path: path.display().to_string(),
                        detail: format!(
                            "invalid {SCHEMA_VERSION_KEY} value on line {}",
                            line_idx + 1
                        ),
                    })?;
        } else {
            entries.insert(key.to_owned(), unescape_value(value));
        }
    }
    Ok((schema_version, entries))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), PersistError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| PersistError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|source| PersistError::Io {
        path: tmp.display().to_string(),
        source,
    })?;
    fs::rename(&tmp, path).map_err(|source| PersistError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}
