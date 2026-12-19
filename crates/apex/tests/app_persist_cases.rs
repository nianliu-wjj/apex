//! Strict payload validation, untouched corrupt files, migrations, encrypted failures, and escaping.
use apex::app::{PersistError, SettingsSchema, SettingsStore};

#[test]
fn authenticated_payloads_validate_utf8_and_syntax_and_writes_report_failures()
-> Result<(), Box<dyn std::error::Error>> {
    use chacha20poly1305::{
        ChaCha20Poly1305, Nonce,
        aead::{Aead, Key, KeyInit},
    };
    let root = std::env::temp_dir().join(format!(
        "apex-persist-crypto-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(&root)?;
    let path = root.join("settings");
    let key = Key::<ChaCha20Poly1305>::from([1; 32]);
    let cipher = ChaCha20Poly1305::new(&key);
    let nonce = Nonce::from([0; 12]);
    for payload in [&[0xff][..], &b"bad syntax"[..]] {
        let ciphertext = cipher.encrypt(&nonce, payload).map_err(|_| "encryption")?;
        let mut bytes = b"APEXS1".to_vec();
        bytes.extend_from_slice(nonce.as_slice());
        bytes.extend_from_slice(&ciphertext);
        fs::write(&path, bytes)?;
        assert!(matches!(
            SettingsStore::load_encrypted(&path, &[1; 32]),
            Err(PersistError::CorruptFile { .. })
        ));
    }
    fs::remove_file(&path)?;
    let store = SettingsStore::open(&path)?;
    fs::create_dir(path.with_extension("tmp"))?;
    assert!(store.flush().is_err());
    fs::remove_dir(path.with_extension("tmp"))?;
    fs::create_dir(&path)?;
    assert!(store.flush().is_err());
    assert!(SettingsStore::open_strict(&path, &SettingsSchema::new(1, ["allowed"])).is_err());
    fs::remove_dir_all(root)?;
    Ok(())
}
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn strict_settings_errors_do_not_overwrite_disk() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-persist-cases-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(&root)?;
    let path = root.join("settings");
    let schema = SettingsSchema::new(2, ["allowed"]);
    assert!(schema.allows_key("__schema_version"));
    assert!(!schema.allows_key("other"));
    assert_eq!(
        SettingsStore::open_strict(&path, &schema)?.schema_version(),
        2
    );
    for payload in [
        "missing delimiter",
        "=empty key",
        "__schema_version=invalid",
        "unknown=value",
    ] {
        fs::write(&path, payload)?;
        assert!(SettingsStore::open_strict(&path, &schema).is_err());
        assert_eq!(fs::read_to_string(&path)?, payload);
    }
    fs::write(
        &path,
        "#comment\n\n__schema_version=1\nallowed=one\\nline\\\\end\\q\\\n",
    )?;
    let mut store = SettingsStore::open_strict(&path, &schema)?;
    assert_eq!(store.get("allowed"), Some("one\nline\\end\\q\\"));
    let failed = SettingsSchema::new(2, ["allowed"]).with_migration(1, |_| Err("failed".into()));
    assert!(matches!(
        store.migrate(&failed),
        Err(PersistError::Migration { .. })
    ));
    assert_eq!(store.schema_version(), 1);
    assert_eq!(store.migrate(&schema)?, 2);
    assert!(store.migrate(&SettingsSchema::new(1, ["allowed"])).is_err());
    store.set("allowed", "line\n\\value");
    store.flush()?;
    assert_eq!(
        SettingsStore::open(&path)?.get("allowed"),
        Some("line\n\\value")
    );
    assert_eq!(store.path(), path);
    assert_eq!(store.remove("allowed"), Some("line\n\\value".into()));
    assert_eq!(store.remove("missing"), None);
    for bytes in [&b""[..], &b"invalid encrypted header"[..]] {
        fs::write(&path, bytes)?;
        assert!(SettingsStore::load_encrypted(&path, &[1; 32]).is_err());
    }
    let blocked = root.join("blocked");
    fs::write(&blocked, b"file")?;
    assert!(SettingsStore::open(blocked.join("child"))?.flush().is_err());
    assert!(SettingsStore::open(&root).is_err());
    assert!(SettingsStore::load_encrypted(root.join("missing"), &[1; 32]).is_err());
    assert!(!format!("{schema:?}").is_empty());
    fs::remove_dir_all(root)?;
    Ok(())
}
