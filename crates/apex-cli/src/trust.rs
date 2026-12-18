//! NSH `nsh-package/src/trust.rs` 对标：Ed25519 根/发布证书与持久撤销。
//!
//! 上游契约（`package.rs:317` `VerifiedPackage`、`trust.rs:236` `update_revocations`、
//! `:265` `verify`、`:298` `accept_receipt`/persist/highest build）要求：
//!
//! - 包由**非对称**签名保护，验证方只需公钥，不需要共享密钥；
//! - 信任从 **root** 证书派生，root 签发 release 证书，release 证书签发包；
//! - 撤销是**持久**且单调的：一旦某个 release key 被撤销，历史与未来签名都不再接受；
//! - 同一 release key 只接受**更高**的 build 号，防止降级重放。
//!
//! Apex 既有的 `signer.rs` 是 HMAC 对称签名（验证方也必须持有密钥），因此不构成上述契约。
//! 本模块用 `ed25519-dalek` 实现真正的非对称信任链，且不替换既有 HMAC 路径——两者用途不同。

use std::collections::BTreeMap;
use std::fmt;

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use thiserror::Error;

/// 信任链错误。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TrustError {
    /// 公钥或签名不是合法的 32/64 字节编码。
    #[error("Malformed key or signature: {0}")]
    Malformed(String),
    /// 签名与公钥不匹配。
    #[error("Signature verification failed for key '{0}'.")]
    BadSignature(String),
    /// release 证书未被当前 root 签发。
    #[error("Release certificate '{0}' was not issued by this root.")]
    UntrustedRelease(String),
    /// 该 release key 已被撤销。
    #[error("Release key '{0}' has been revoked.")]
    Revoked(String),
    /// build 号不高于已接受的最大值，拒绝降级重放。
    #[error("Build {offered} is not newer than the accepted build {accepted}.")]
    Downgrade {
        /// 包中声明的 build 号。
        offered: u64,
        /// 已接受的最大 build 号。
        accepted: u64,
    },
}

/// 32 字节 Ed25519 公钥的十六进制编码，用作 key 标识。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyId(String);

impl KeyId {
    /// 由公钥派生标识。
    #[must_use]
    pub fn of(key: &VerifyingKey) -> Self {
        Self(hex(&key.to_bytes()))
    }

    /// 标识字符串（64 个小写十六进制字符）。
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for KeyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// root 证书：信任链的唯一起点。
#[derive(Debug, Clone)]
pub struct RootCertificate {
    key: VerifyingKey,
}

impl RootCertificate {
    /// 由 32 字节公钥构造。
    ///
    /// # Errors
    /// 公钥字节不是合法的 Ed25519 编码时返回 [`TrustError::Malformed`]。
    pub fn from_public_bytes(bytes: &[u8; 32]) -> Result<Self, TrustError> {
        let key = VerifyingKey::from_bytes(bytes)
            .map_err(|error| TrustError::Malformed(error.to_string()))?;
        Ok(Self { key })
    }

    /// root 公钥标识。
    #[must_use]
    pub fn id(&self) -> KeyId {
        KeyId::of(&self.key)
    }

    /// 校验一个 release 证书确实由本 root 签发。
    ///
    /// 证书内容为 `release_pubkey || issued_at`，签名由 root 私钥产生。
    ///
    /// # Errors
    /// 签名不匹配时返回 [`TrustError::UntrustedRelease`]。
    pub fn verify_release(&self, release: &ReleaseCertificate) -> Result<(), TrustError> {
        let payload = release.signing_payload();
        self.key
            .verify(&payload, &release.root_signature)
            .map_err(|_| TrustError::UntrustedRelease(release.id().to_string()))
    }

    /// 用 root 私钥签发一个 release 证书。
    #[must_use]
    pub fn issue(
        &self,
        root_key: &SigningKey,
        release_key: &SigningKey,
        issued_at: u64,
    ) -> ReleaseCertificate {
        let mut payload = release_key.verifying_key().to_bytes().to_vec();
        payload.extend_from_slice(&issued_at.to_le_bytes());
        ReleaseCertificate {
            release_key: release_key.verifying_key(),
            issued_at,
            root_signature: root_key.sign(&payload),
        }
    }
}

/// release 证书：由 root 签发，用于给包签名。
#[derive(Debug, Clone)]
pub struct ReleaseCertificate {
    release_key: VerifyingKey,
    issued_at: u64,
    root_signature: Signature,
}

impl ReleaseCertificate {
    /// release 公钥标识。
    #[must_use]
    pub fn id(&self) -> KeyId {
        KeyId::of(&self.release_key)
    }

    /// 签发时间（调用方定义的时钟单位）。
    #[must_use]
    pub const fn issued_at(&self) -> u64 {
        self.issued_at
    }

    /// root 对本证书的签名。
    #[must_use]
    pub fn root_signature(&self) -> &Signature {
        &self.root_signature
    }

    /// release 公钥。
    #[must_use]
    pub const fn release_key(&self) -> &VerifyingKey {
        &self.release_key
    }

    fn signing_payload(&self) -> Vec<u8> {
        let mut payload = self.release_key.to_bytes().to_vec();
        payload.extend_from_slice(&self.issued_at.to_le_bytes());
        payload
    }
}

/// 一个已签名的包。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedPackage {
    build: u64,
    digest: [u8; 32],
    signature: Signature,
    key: KeyId,
}

impl SignedPackage {
    /// 包声明的 build 号。
    #[must_use]
    pub const fn build(&self) -> u64 {
        self.build
    }

    /// 包内容的 SHA-256 摘要。
    #[must_use]
    pub const fn digest(&self) -> &[u8; 32] {
        &self.digest
    }

    /// 签名所用 release key。
    #[must_use]
    pub fn key(&self) -> &KeyId {
        &self.key
    }

    /// 由 release 私钥给 `content` 签名。
    #[must_use]
    pub fn sign(release_key: &SigningKey, build: u64, content: &[u8]) -> Self {
        let digest = sha256(content);
        let payload = signing_payload(build, &digest);
        Self {
            build,
            digest,
            signature: release_key.sign(&payload),
            key: KeyId::of(&release_key.verifying_key()),
        }
    }
}

fn signing_payload(build: u64, digest: &[u8; 32]) -> Vec<u8> {
    let mut payload = build.to_le_bytes().to_vec();
    payload.extend_from_slice(digest);
    payload
}

/// 持久撤销表与最高已接受 build 的信任存储。
///
/// 撤销是**单调**的：条目一旦加入就不会因重新加载而减少。调用方负责把 [`Self::encode`]
/// 的结果持久化，并在启动时用 [`Self::decode`] 恢复。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TrustStore {
    revoked: BTreeMap<KeyId, u64>,
    highest_build: BTreeMap<KeyId, u64>,
}

impl TrustStore {
    /// 创建空信任存储。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 撤销一个 release key，记录撤销时间。重复撤销保持最早的时间戳。
    ///
    /// 返回是否是新增撤销。
    pub fn revoke(&mut self, key: KeyId, at: u64) -> bool {
        if let Some(existing) = self.revoked.get(&key) {
            let _ = (existing, at);
            return false;
        }
        self.revoked.insert(key, at);
        true
    }

    /// 该 key 是否已被撤销。
    #[must_use]
    pub fn is_revoked(&self, key: &KeyId) -> bool {
        self.revoked.contains_key(key)
    }

    /// 已撤销的 key 数量。
    #[must_use]
    pub fn revoked_count(&self) -> usize {
        self.revoked.len()
    }

    /// 某个 key 已接受的最大 build 号。
    #[must_use]
    pub fn highest_build(&self, key: &KeyId) -> Option<u64> {
        self.highest_build.get(key).copied()
    }

    /// 验证一个包：根证书有效 → 证书未被撤销 → 签名正确 → build 不降级。
    ///
    /// 验证成功后会更新该 key 的最高已接受 build。
    ///
    /// # Errors
    /// 证书不受信、key 已撤销、签名错误或 build 降级时返回对应 [`TrustError`]。
    pub fn verify(
        &mut self,
        root: &RootCertificate,
        release: &ReleaseCertificate,
        package: &SignedPackage,
        content: &[u8],
    ) -> Result<(), TrustError> {
        // 1. 证书必须由当前 root 签发。
        root.verify_release(release)?;
        let release_id = release.id();
        // 2. 包必须由该证书对应的 release key 签名。
        if package.key() != &release_id {
            return Err(TrustError::BadSignature(package.key().to_string()));
        }
        // 3. 撤销优先于签名校验：已撤销的 key 即使签名正确也不接受。
        if self.is_revoked(&release_id) {
            return Err(TrustError::Revoked(release_id.to_string()));
        }
        // 4. 内容摘要必须与包声明一致，且签名覆盖 build 与摘要。
        let digest = sha256(content);
        if digest != *package.digest() {
            return Err(TrustError::BadSignature(release_id.to_string()));
        }
        release
            .release_key()
            .verify(
                &signing_payload(package.build(), &digest),
                &package.signature,
            )
            .map_err(|_| TrustError::BadSignature(release_id.to_string()))?;
        // 5. 单调 build：不允许同 key 降级重放。
        let offered = package.build();
        if let Some(accepted) = self.highest_build(&release_id)
            && offered <= accepted
        {
            return Err(TrustError::Downgrade { offered, accepted });
        }
        self.highest_build.insert(release_id, offered);
        Ok(())
    }

    /// 把撤销表与最高 build 序列化为稳定的文本格式，供持久化。
    ///
    /// 格式：`R <keyid> <at>` 与 `H <keyid> <build>`，按 key 排序，保证可复现。
    #[must_use]
    pub fn encode(&self) -> String {
        let mut out = String::new();
        for (key, at) in &self.revoked {
            out.push_str("R ");
            out.push_str(key.as_str());
            out.push(' ');
            out.push_str(&at.to_string());
            out.push('\n');
        }
        for (key, build) in &self.highest_build {
            out.push_str("H ");
            out.push_str(key.as_str());
            out.push(' ');
            out.push_str(&build.to_string());
            out.push('\n');
        }
        out
    }

    /// 从 [`Self::encode`] 的输出恢复。
    ///
    /// 无法解析的行被忽略而不是报错：损坏的持久化文件不应让应用无法启动，但**已成功解析的
    /// 撤销条目必须保留**，以免撤销被静默丢弃。
    #[must_use]
    pub fn decode(raw: &str) -> Self {
        let mut store = Self::new();
        for line in raw.lines() {
            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next(), parts.next()) {
                (Some("R"), Some(key), Some(at)) => {
                    if let Ok(at) = at.parse::<u64>() {
                        store.revoked.insert(KeyId(key.to_owned()), at);
                    }
                }
                (Some("H"), Some(key), Some(build)) => {
                    if let Ok(build) = build.parse::<u64>() {
                        store.highest_build.insert(KeyId(key.to_owned()), build);
                    }
                }
                _ => {}
            }
        }
        store
    }
}

/// 根证书私钥签名的吊销列表（Signed CRL，NSH `nsh.security.revocations` 对标）。
#[derive(Debug, Clone)]
pub struct SignedRevocationList {
    entries: Vec<(KeyId, u64)>,
    signature: Signature,
}

impl SignedRevocationList {
    /// 吊销条目列表 `(key_id, revoked_at_unix)`。
    #[must_use]
    pub fn entries(&self) -> &[(KeyId, u64)] {
        &self.entries
    }
}

fn crl_signing_payload(entries: &[(KeyId, u64)]) -> Vec<u8> {
    let mut buf = Vec::from(&b"apex-crl-v1\n"[..]);
    for (key, at) in entries {
        buf.extend_from_slice(key.as_str().as_bytes());
        buf.push(b':');
        buf.extend_from_slice(&at.to_le_bytes());
        buf.push(b'\n');
    }
    buf
}

impl RootCertificate {
    /// 使用根私钥对一批吊销条目签发不可伪造的 [`SignedRevocationList`]。
    #[must_use]
    pub fn sign_revocation_list(
        &self,
        root_key: &SigningKey,
        mut entries: Vec<(KeyId, u64)>,
    ) -> SignedRevocationList {
        entries.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let payload = crl_signing_payload(&entries);
        let signature = root_key.sign(&payload);
        SignedRevocationList { entries, signature }
    }
}

impl TrustStore {
    /// 验证根证书对 [`SignedRevocationList`] 的 Ed25519 签名，并将其中所有吊销条目合并进信任库。
    ///
    /// # Errors
    /// 签名无效时返回 [`TrustError::BadSignature`] 且不修改当前信任库。
    pub fn update_revocations(
        &mut self,
        root: &RootCertificate,
        crl: &SignedRevocationList,
    ) -> Result<usize, TrustError> {
        let payload = crl_signing_payload(&crl.entries);
        root.key
            .verify(&payload, &crl.signature)
            .map_err(|_| TrustError::BadSignature(root.id().to_string()))?;
        let mut added = 0usize;
        for (key, at) in &crl.entries {
            if self.revoke(key.clone(), *at) {
                added += 1;
            }
        }
        Ok(added)
    }

    /// 原子落盘保存信任库（先写 `.tmp` 再 `rename`，崩溃不损坏现有撤销表）。
    ///
    /// # Errors
    /// 文件创建或重命名失败时返回 [`std::io::Error`]。
    pub fn save_file_atomic(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.encode().as_bytes())?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// 从磁盘文件载入信任库；文件不存在时返回空 [`TrustStore`]。
    ///
    /// # Errors
    /// 文件存在但读取失败时返回 [`std::io::Error`]。
    pub fn load_file(path: &std::path::Path) -> std::io::Result<Self> {
        if !path.exists() {
            return Ok(Self::new());
        }
        let raw = std::fs::read_to_string(path)?;
        Ok(Self::decode(&raw))
    }
}

/// 最小 SHA-256 实现，避免为摘要再引入依赖。
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (index, word) in chunk.chunks_exact(4).enumerate() {
            w[index] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for index in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3].wrapping_add(t1);
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = t1.wrapping_add(t2);
        }
        for (slot, value) in h.iter_mut().zip(v) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut out = [0u8; 32];
    for (index, word) in h.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_pair() -> (SigningKey, RootCertificate) {
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let root = RootCertificate::from_public_bytes(&key.verifying_key().to_bytes())
            .unwrap_or_else(|_| unreachable!());
        (key, root)
    }

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn release_certificate_must_be_issued_by_the_root() {
        let (root_key, root) = root_pair();
        let release_key = SigningKey::from_bytes(&[9u8; 32]);
        let certificate = root.issue(&root_key, &release_key, 100);
        assert!(root.verify_release(&certificate).is_ok());

        // 另一个 root 签发的证书不被接受。
        let (other_key, _) = {
            let key = SigningKey::from_bytes(&[11u8; 32]);
            let cert = RootCertificate::from_public_bytes(&key.verifying_key().to_bytes())
                .unwrap_or_else(|_| unreachable!());
            (key, cert)
        };
        let foreign = root.issue(&other_key, &release_key, 100);
        assert!(matches!(
            root.verify_release(&foreign),
            Err(TrustError::UntrustedRelease(_))
        ));
    }

    #[test]
    fn signed_package_verifies_and_records_the_highest_build() {
        let (root_key, root) = root_pair();
        let release_key = SigningKey::from_bytes(&[9u8; 32]);
        let certificate = root.issue(&root_key, &release_key, 100);
        let mut store = TrustStore::new();

        let content = b"package-content";
        let package = SignedPackage::sign(&release_key, 5, content);
        assert!(store.verify(&root, &certificate, &package, content).is_ok());
        assert_eq!(store.highest_build(&certificate.id()), Some(5));

        // 相同 build 重放被拒绝（降级）。
        assert!(matches!(
            store.verify(&root, &certificate, &package, content),
            Err(TrustError::Downgrade {
                offered: 5,
                accepted: 5
            })
        ));
        // 更高 build 被接受。
        let newer = SignedPackage::sign(&release_key, 6, content);
        assert!(store.verify(&root, &certificate, &newer, content).is_ok());
        assert_eq!(store.highest_build(&certificate.id()), Some(6));
        // 更低的 build 被拒绝。
        let older = SignedPackage::sign(&release_key, 4, content);
        assert!(matches!(
            store.verify(&root, &certificate, &older, content),
            Err(TrustError::Downgrade {
                offered: 4,
                accepted: 6
            })
        ));
    }

    #[test]
    fn revoked_keys_are_rejected_even_with_a_valid_signature() {
        let (root_key, root) = root_pair();
        let release_key = SigningKey::from_bytes(&[9u8; 32]);
        let certificate = root.issue(&root_key, &release_key, 100);
        let mut store = TrustStore::new();
        let content = b"payload";
        let package = SignedPackage::sign(&release_key, 1, content);

        assert!(store.verify(&root, &certificate, &package, content).is_ok());
        assert!(store.revoke(certificate.id(), 200));
        assert!(store.is_revoked(&certificate.id()));
        // 重复撤销不新增。
        assert!(!store.revoke(certificate.id(), 300));
        assert_eq!(store.revoked_count(), 1);

        // 撤销后即使签名正确、build 更高也拒绝。
        let newer = SignedPackage::sign(&release_key, 2, content);
        assert!(matches!(
            store.verify(&root, &certificate, &newer, content),
            Err(TrustError::Revoked(_))
        ));
    }

    #[test]
    fn tampered_content_and_foreign_keys_are_rejected() {
        let (root_key, root) = root_pair();
        let release_key = SigningKey::from_bytes(&[9u8; 32]);
        let certificate = root.issue(&root_key, &release_key, 100);
        let mut store = TrustStore::new();
        let package = SignedPackage::sign(&release_key, 1, b"original");

        // 内容被篡改。
        assert!(matches!(
            store.verify(&root, &certificate, &package, b"tampered"),
            Err(TrustError::BadSignature(_))
        ));

        // 用另一个 key 签的包冒充该证书。
        let impostor = SigningKey::from_bytes(&[13u8; 32]);
        let forged = SignedPackage::sign(&impostor, 1, b"original");
        assert!(matches!(
            store.verify(&root, &certificate, &forged, b"original"),
            Err(TrustError::BadSignature(_))
        ));
    }

    #[test]
    fn trust_store_round_trips_and_keeps_revocations() {
        let mut store = TrustStore::new();
        store.revoke(KeyId("aa".repeat(32)), 100);
        store.revoke(KeyId("bb".repeat(32)), 200);
        store.highest_build.insert(KeyId("aa".repeat(32)), 7);
        let encoded = store.encode();

        let restored = TrustStore::decode(&encoded);
        assert_eq!(restored, store);
        // 撤销条目在往返后仍然生效。
        assert!(restored.is_revoked(&KeyId("aa".repeat(32))));
        assert_eq!(restored.highest_build(&KeyId("aa".repeat(32))), Some(7));

        // 损坏行被忽略，但有效行仍被解析。
        let damaged = format!("garbage line\n{encoded}");
        let partial = TrustStore::decode(&damaged);
        assert_eq!(partial.revoked_count(), 2);
    }
}
