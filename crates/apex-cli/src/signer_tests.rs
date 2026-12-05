use super::*;

#[test]
fn digest_and_hmac_match_independent_known_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(&vec![b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    let mac = hmac_sha256(
        &[0xaa; 131],
        b"Test Using Larger Than Block-Size Key - Hash Key First",
    );
    assert_eq!(
        mac.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
    assert!(constant_time_eq(b"", b""));
    assert!(!constant_time_eq(b"a", b""));
    assert!(!constant_time_eq(b"a", b"b"));
}

#[test]
fn manifests_reject_each_missing_field_and_tampering() -> Result<(), CliError> {
    let key = KeyPair::from_seed("release", b"seed");
    assert_eq!(key.key_id(), "release");
    let manifest = sign_manifest("1.0.0", b"artifact", &key);
    assert_eq!(manifest.key_id(), "release");
    assert_eq!(manifest.signature_hex().len(), 64);
    assert_eq!(SignedManifest::decode(&manifest.encode())?, manifest);
    for field in ["version=", "artifact_sha256=", "key_id=", "signature="] {
        let raw = manifest
            .encode()
            .lines()
            .filter(|line| !line.starts_with(field))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(SignedManifest::decode(&raw).is_err());
    }
    assert!(
        verify_manifest(
            &manifest,
            b"artifact",
            &KeyPair::from_seed("other", b"seed")
        )
        .is_err()
    );
    let mut corrupt = manifest.clone();
    corrupt.artifact_sha256 = "bad".into();
    assert!(verify_manifest(&corrupt, b"artifact", &key).is_err());
    corrupt = manifest.clone();
    corrupt.signature_hex.clear();
    assert!(verify_manifest(&corrupt, b"artifact", &key).is_err());
    let raw = format!("ignored\nunknown=value\n{}", manifest.encode());
    assert_eq!(SignedManifest::decode(&raw)?, manifest);
    Ok(())
}
