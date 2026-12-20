//! Pure-Rust SHA-256 digest and HMAC-SHA256 authenticated manifest signing/verification.

use crate::cli::error::CliError;

const K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Computes the FIPS 180-4 SHA-256 32-byte digest of `data` without unsafe code or C dependencies.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (idx, word) in h.iter().enumerate() {
        out[idx * 4..idx * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Computes lowercase hexadecimal SHA-256 digest of `data`.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block_key = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        block_key[..32].copy_from_slice(&hashed);
    } else {
        block_key[..key.len()].copy_from_slice(key);
    }
    let mut i_pad = Vec::with_capacity(64 + message.len());
    let mut o_pad = [0u8; 96];
    for i in 0..64 {
        i_pad.push(block_key[i] ^ 0x36);
        o_pad[i] = block_key[i] ^ 0x5c;
    }
    i_pad.extend_from_slice(message);
    let inner = sha256(&i_pad);
    o_pad[64..96].copy_from_slice(&inner);
    sha256(&o_pad)
}

/// Signing key material for release manifest authentication.
#[derive(Clone)]
pub struct KeyPair {
    key_id: String,
    secret: [u8; 32],
}

impl std::fmt::Debug for KeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyPair")
            .field("key_id", &self.key_id)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

impl KeyPair {
    /// Derives a deterministic signing keypair from `key_id` and seed bytes.
    #[must_use]
    pub fn from_seed(key_id: impl Into<String>, seed: &[u8]) -> Self {
        Self {
            key_id: key_id.into(),
            secret: sha256(seed),
        }
    }

    /// Key identifier recorded in signed manifests.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }
}

/// Signed release manifest carrying version, payload SHA-256, key id, and authentication tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedManifest {
    version: String,
    artifact_sha256: String,
    key_id: String,
    signature_hex: String,
}

impl SignedManifest {
    /// Release version string (e.g., `"0.2.0"`).
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Hex-encoded SHA-256 digest of the release artifact.
    #[must_use]
    pub fn artifact_sha256(&self) -> &str {
        &self.artifact_sha256
    }

    /// Key identifier used for signing.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// Hex-encoded cryptographic signature.
    #[must_use]
    pub fn signature_hex(&self) -> &str {
        &self.signature_hex
    }

    /// Serializes the manifest to a deterministic multi-line text document.
    #[must_use]
    pub fn encode(&self) -> String {
        format!(
            "version={}\nartifact_sha256={}\nkey_id={}\nsignature={}\n",
            self.version, self.artifact_sha256, self.key_id, self.signature_hex
        )
    }

    /// Parses a serialized manifest.
    ///
    /// # Errors
    /// Returns [`CliError::VerificationFailed`] on malformed text.
    pub fn decode(raw: &str) -> Result<Self, CliError> {
        let mut version = None;
        let mut artifact_sha256 = None;
        let mut key_id = None;
        let mut signature_hex = None;
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "version" => version = Some(v.trim().to_owned()),
                    "artifact_sha256" => artifact_sha256 = Some(v.trim().to_owned()),
                    "key_id" => key_id = Some(v.trim().to_owned()),
                    "signature" => signature_hex = Some(v.trim().to_owned()),
                    _ => {}
                }
            }
        }
        Ok(Self {
            version: version
                .ok_or_else(|| CliError::VerificationFailed(String::from("missing version")))?,
            artifact_sha256: artifact_sha256.ok_or_else(|| {
                CliError::VerificationFailed(String::from("missing artifact_sha256"))
            })?,
            key_id: key_id
                .ok_or_else(|| CliError::VerificationFailed(String::from("missing key_id")))?,
            signature_hex: signature_hex
                .ok_or_else(|| CliError::VerificationFailed(String::from("missing signature")))?,
        })
    }
}

/// Signs `artifact_bytes` for `version` using `key`.
#[must_use]
pub fn sign_manifest(version: &str, artifact_bytes: &[u8], key: &KeyPair) -> SignedManifest {
    let digest = sha256_hex(artifact_bytes);
    let payload = format!("{version}|{digest}|{}", key.key_id);
    let mac = hmac_sha256(&key.secret, payload.as_bytes());
    let mut sig_hex = String::with_capacity(64);
    for b in mac {
        sig_hex.push_str(&format!("{b:02x}"));
    }
    SignedManifest {
        version: version.to_owned(),
        artifact_sha256: digest,
        key_id: key.key_id.clone(),
        signature_hex: sig_hex,
    }
}

/// Verifies both the cryptographic signature and payload digest in constant-time byte comparison.
///
/// # Errors
/// Returns [`CliError::VerificationFailed`] on key mismatch, signature forgery, or corrupted payload.
pub fn verify_manifest(
    manifest: &SignedManifest,
    artifact_bytes: &[u8],
    key: &KeyPair,
) -> Result<(), CliError> {
    if manifest.key_id != key.key_id {
        return Err(CliError::VerificationFailed(String::from(
            "key_id mismatch",
        )));
    }
    let expected = sign_manifest(&manifest.version, artifact_bytes, key);
    if !constant_time_eq(
        manifest.signature_hex.as_bytes(),
        expected.signature_hex.as_bytes(),
    ) {
        return Err(CliError::VerificationFailed(String::from(
            "manifest signature mismatch",
        )));
    }
    if !constant_time_eq(
        manifest.artifact_sha256.as_bytes(),
        expected.artifact_sha256.as_bytes(),
    ) {
        return Err(CliError::VerificationFailed(String::from(
            "artifact SHA-256 mismatch",
        )));
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
#[path = "signer_tests.rs"]
mod tests;
