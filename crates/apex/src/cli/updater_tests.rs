use super::*;

#[test]
fn delta_roundtrip_handles_empty_equal_insert_delete_and_shared_suffix() -> Result<(), CliError> {
    for (old, new) in [
        (&b""[..], &b""[..]),
        (b"", b"new"),
        (b"old", b""),
        (b"same", b"same"),
        (b"prefix-old-suffix", b"prefix-new-suffix"),
        (b"abc", b"ab"),
    ] {
        let patch = compute_delta(old, new);
        assert_eq!(patch.apply(old)?, new);
        assert_eq!(patch.base_sha256(), sha256_hex(old));
        assert_eq!(patch.target_sha256(), sha256_hex(new));
        assert!(patch.delta_bytes() <= new.len());
    }
    let mut corrupt = compute_delta(b"old", b"new");
    assert!(corrupt.apply(b"wrong").is_err());
    corrupt.common_prefix = 4;
    assert!(corrupt.apply(b"old").is_err());
    corrupt = compute_delta(b"old", b"new");
    corrupt.target_sha256.clear();
    assert!(corrupt.apply(b"old").is_err());
    Ok(())
}

#[test]
fn update_requires_newer_version_and_correct_signing_key() -> Result<(), CliError> {
    for (current, next, expected) in [
        ("1.0.0", "1.0.1", true),
        ("v1.0.0", " v2.0.0 ", true),
        ("1.2.3", "1.2.3", false),
        ("2.0.0", "1.9.9", false),
        ("invalid", "1.0.0", false),
        ("1.0.0", "1.0", false),
    ] {
        assert_eq!(is_newer_semver(current, next), expected);
    }
    let key = KeyPair::from_seed("key", b"seed");
    let patch = compute_delta(b"old", b"new");
    let manifest = crate::cli::signer::sign_manifest("1.0.1", b"new", &key);
    let update = apply_verified_update("1.0.0", b"old", &patch, &manifest, &key)?;
    assert_eq!(
        (update.new_version(), update.bytes()),
        ("1.0.1", &b"new"[..])
    );
    assert!(apply_verified_update("1.0.1", b"old", &patch, &manifest, &key).is_err());
    assert!(
        apply_verified_update(
            "1.0.0",
            b"old",
            &patch,
            &manifest,
            &KeyPair::from_seed("key", b"wrong")
        )
        .is_err()
    );
    Ok(())
}
