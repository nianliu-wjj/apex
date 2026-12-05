//! Strict layout errors, escaping, missing-folder pruning, and checkpoint corruption.
use apex_app::{RecoveryStore, SavedLayout};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn layout_parser_rejects_each_invalid_field_and_preserves_escaped_values()
-> Result<(), Box<dyn std::error::Error>> {
    for raw in [
        "",
        "unknown",
        "pane|bad",
        "pane|unknown=x",
        "pane|folder=x",
        "pane|shell=x",
        "split|bad",
        "split|down=invalid",
        "split|share=invalid",
        "split|unknown=x",
        "split|share=0.5",
        "split|down=true",
        "split|down=true|share=0.5",
    ] {
        assert!(SavedLayout::from_strict_text(raw).is_err(), "{raw}");
    }
    let pane = SavedLayout::pane("shell|%\n", ["a,b", "%|\n"], std::env::temp_dir());
    assert_eq!(SavedLayout::from_strict_text(&pane.to_strict_text())?, pane);
    let missing = SavedLayout::pane(
        "shell",
        ["arg"],
        std::env::temp_dir().join("apex-definitely-missing-folder"),
    );
    assert!(missing.prune_missing().is_none());
    assert_eq!(
        SavedLayout::split(false, 0.5, pane.clone(), missing.clone()).prune_missing(),
        Some(pane.clone())
    );
    assert_eq!(
        SavedLayout::split(true, 0.5, missing.clone(), pane.clone()).prune_missing(),
        Some(pane)
    );
    assert!(
        SavedLayout::split(false, 0.5, missing.clone(), missing)
            .prune_missing()
            .is_none()
    );
    Ok(())
}

#[test]
fn checkpoint_roundtrip_and_corrupt_headers_are_validated() -> Result<(), Box<dyn std::error::Error>>
{
    let root = std::env::temp_dir().join(format!(
        "apex-recovery-cases-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let store = RecoveryStore::new(&root);
    assert!(store.load_latest("doc")?.is_none());
    store.clear("doc")?;
    let point = store.write_point("doc", 3, None, vec![1, 2, 3])?;
    assert_eq!(
        (
            point.doc_id(),
            point.generation(),
            point.original_path(),
            point.payload()
        ),
        ("doc", 3, None, &[1, 2, 3][..])
    );
    assert!(point.saved_at_unix_ms() > 0);
    assert_eq!(store.load_latest("doc")?.as_ref(), Some(&point));
    let path = fs::read_dir(&root)?.next().ok_or("checkpoint")??.path();
    for raw in [vec![], vec![1, 0, 0, 0], vec![1, 0, 0, 0, 0xff]] {
        fs::write(&path, raw)?;
        assert!(store.load_latest("doc").is_err());
    }
    for header in [
        "v2\n1\n2\nx\n",
        "v1\ninvalid\n2\nx\n",
        "v1\n1\ninvalid\nx\n",
    ] {
        let mut raw = (header.len() as u32).to_le_bytes().to_vec();
        raw.extend_from_slice(header.as_bytes());
        fs::write(&path, raw)?;
        assert!(store.load_latest("doc").is_err());
    }
    store.clear("doc")?;
    let blocked = root.join("blocked");
    fs::write(&blocked, b"file")?;
    assert!(
        RecoveryStore::new(blocked)
            .write_point("doc", 1, None, vec![])
            .is_err()
    );
    fs::remove_dir_all(root)?;
    Ok(())
}
