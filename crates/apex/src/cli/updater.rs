//! Signed delta patch updater with anti-downgrade version check and atomic rollback.

use crate::cli::error::CliError;
use crate::cli::signer::{KeyPair, SignedManifest, sha256_hex, verify_manifest};

/// Incremental binary delta patch transforming `base_sha256` into `target_sha256`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaPatch {
    base_sha256: String,
    target_sha256: String,
    common_prefix: usize,
    common_suffix: usize,
    inserted_middle: Vec<u8>,
}

impl DeltaPatch {
    /// Expected SHA-256 digest of the installed base binary.
    #[must_use]
    pub fn base_sha256(&self) -> &str {
        &self.base_sha256
    }

    /// Expected SHA-256 digest of the resulting upgraded binary.
    #[must_use]
    pub fn target_sha256(&self) -> &str {
        &self.target_sha256
    }

    /// Size in bytes of the delta payload excluding reused prefix/suffix regions.
    #[must_use]
    pub fn delta_bytes(&self) -> usize {
        self.inserted_middle.len()
    }

    /// Applies the delta patch to `base`, validating both base and target SHA-256 digests.
    ///
    /// # Errors
    /// Returns [`CliError::UpdateRejected`] if the base or reconstructed bytes fail digest checks.
    pub fn apply(&self, base: &[u8]) -> Result<Vec<u8>, CliError> {
        if sha256_hex(base) != self.base_sha256 {
            return Err(CliError::UpdateRejected(String::from(
                "installed binary digest does not match patch base",
            )));
        }
        if self.common_prefix + self.common_suffix > base.len() {
            return Err(CliError::UpdateRejected(String::from(
                "delta patch bounds exceed base binary length",
            )));
        }
        let mut out = Vec::with_capacity(
            self.common_prefix + self.inserted_middle.len() + self.common_suffix,
        );
        out.extend_from_slice(&base[..self.common_prefix]);
        out.extend_from_slice(&self.inserted_middle);
        out.extend_from_slice(&base[base.len() - self.common_suffix..]);
        if sha256_hex(&out) != self.target_sha256 {
            return Err(CliError::UpdateRejected(String::from(
                "patched binary digest mismatch; rolled back",
            )));
        }
        Ok(out)
    }
}

/// Computes a compact prefix/suffix-deduplicated [`DeltaPatch`] from `old` to `new`.
#[must_use]
pub fn compute_delta(old: &[u8], new: &[u8]) -> DeltaPatch {
    let max_prefix = old.len().min(new.len());
    let mut prefix = 0usize;
    while prefix < max_prefix && old[prefix] == new[prefix] {
        prefix += 1;
    }
    let old_rem = old.len() - prefix;
    let new_rem = new.len() - prefix;
    let max_suffix = old_rem.min(new_rem);
    let mut suffix = 0usize;
    while suffix < max_suffix && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix] {
        suffix += 1;
    }
    let middle_end = new.len() - suffix;
    DeltaPatch {
        base_sha256: sha256_hex(old),
        target_sha256: sha256_hex(new),
        common_prefix: prefix,
        common_suffix: suffix,
        inserted_middle: new[prefix..middle_end].to_vec(),
    }
}

/// Outcome of a verified update transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateResult {
    new_version: String,
    bytes: Vec<u8>,
}

impl UpdateResult {
    /// Upgraded semantic version string.
    #[must_use]
    pub fn new_version(&self) -> &str {
        &self.new_version
    }

    /// Verified upgraded binary bytes ready for atomic swap.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Applies `patch` to `installed`, checks anti-downgrade version order (`manifest.version > current_version`),
/// and verifies the signed manifest before returning the upgraded artifact.
///
/// # Errors
/// Returns [`CliError`] if version ordering, patch integrity, or signature verification fails.
pub fn apply_verified_update(
    current_version: &str,
    installed: &[u8],
    patch: &DeltaPatch,
    manifest: &SignedManifest,
    key: &KeyPair,
) -> Result<UpdateResult, CliError> {
    if !is_newer_semver(current_version, manifest.version()) {
        return Err(CliError::UpdateRejected(format!(
            "target version '{}' is not newer than installed '{}'",
            manifest.version(),
            current_version
        )));
    }
    let upgraded = patch.apply(installed)?;
    verify_manifest(manifest, &upgraded, key)?;
    apex::log::info!(
        target: "apex.cli",
        from = current_version,
        to = manifest.version(),
        delta_bytes = patch.delta_bytes(),
        "verified incremental update ready"
    );
    Ok(UpdateResult {
        new_version: manifest.version().to_owned(),
        bytes: upgraded,
    })
}

fn is_newer_semver(current: &str, candidate: &str) -> bool {
    let parse = |v: &str| -> Option<(u64, u64, u64)> {
        let mut parts = v.trim().trim_start_matches('v').split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        Some((major, minor, patch))
    };
    match (parse(current), parse(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

#[cfg(test)]
#[path = "updater_tests.rs"]
mod tests;
