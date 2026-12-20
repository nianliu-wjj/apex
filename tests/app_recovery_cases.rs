//! Strict layout errors, escaping, missing-folder pruning, and checkpoint corruption.
use apex::app::{RecoveryError, RecoveryStore, SavedLayout};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn nonfinite_split_shares_default_and_valid_children_survive_pruning()
-> Result<(), Box<dyn std::error::Error>> {
    let first = SavedLayout::pane("first", ["--first"], std::env::temp_dir());
    let second = SavedLayout::pane("second", ["--second"], std::env::temp_dir());
    for (share, expected) in [
        (f32::NAN, 0.5),
        (f32::INFINITY, 0.5),
        (f32::NEG_INFINITY, 0.5),
        (-1.0, 0.05),
        (2.0, 0.95),
    ] {
        let layout = SavedLayout::split(true, share, first.clone(), second.clone());
        let SavedLayout::Split { share, .. } = &layout else {
            return Err("expected split layout".into());
        };
        assert_eq!(*share, expected);
        assert_eq!(layout.prune_missing(), Some(layout.clone()));
        assert_eq!(
            SavedLayout::from_strict_text(&layout.to_strict_text())?,
            layout
        );
    }
    Ok(())
}

#[test]
fn checkpoint_write_rename_read_and_clear_failures_preserve_state()
-> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "logging")]
    let capture = {
        let sink = std::sync::Arc::new(apex::log::TestSink::new());
        apex::log::init_with_sink(
            apex::log::Config::new().with_level(apex::log::Level::Trace),
            sink.clone(),
        )?;
        sink
    };
    let root = std::env::temp_dir().join(format!(
        "apex-checkpoint-io-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let store = RecoveryStore::new(&root);
    let original = std::path::PathBuf::from("original.md");
    store.write_point("failure-doc", 7, Some(original.clone()), vec![1, 2, 3])?;
    #[cfg(feature = "logging")]
    assert!(capture.snapshot().iter().any(|event| {
        event.target() == "apex::app::recovery"
            && event.message() == "wrote atomic recovery checkpoint"
            && event.field("doc_id") == Some("\"failure-doc\"")
            && event.field("generation") == Some("7")
            && event.field("bytes") == Some("3")
    }));
    let path = fs::read_dir(&root)?
        .next()
        .ok_or("checkpoint file")??
        .path();
    let previous = fs::read(&path)?;
    let tmp = path.with_extension("tmp");
    fs::create_dir(&tmp)?;
    let Err(RecoveryError::Io { path: failed, .. }) =
        store.write_point("failure-doc", 8, Some(original.clone()), vec![4, 5, 6])
    else {
        return Err("expected temporary checkpoint write failure".into());
    };
    assert_eq!(failed, tmp.display().to_string());
    assert_eq!(fs::read(&path)?, previous);
    fs::remove_dir(&tmp)?;
    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    fs::write(path.join("keep"), b"existing")?;
    let Err(RecoveryError::Io { path: failed, .. }) =
        store.write_point("failure-doc", 8, Some(original.clone()), vec![4, 5, 6])
    else {
        return Err("expected checkpoint rename failure".into());
    };
    assert_eq!(failed, path.display().to_string());
    assert!(fs::read(&tmp)?.ends_with(&[4, 5, 6]));
    for error in [
        store.load_latest("failure-doc").err(),
        store.clear("failure-doc").err(),
    ] {
        let Some(RecoveryError::Io { path: failed, .. }) = error else {
            return Err("expected contextual checkpoint I/O error".into());
        };
        assert_eq!(failed, path.display().to_string());
    }
    assert_eq!(fs::read(path.join("keep"))?, b"existing");
    fs::remove_dir_all(&path)?;
    fs::rename(&tmp, &path)?;
    let loaded = store
        .load_latest("failure-doc")?
        .ok_or("recoverable temporary checkpoint")?;
    assert_eq!(loaded.generation(), 8);
    assert_eq!(loaded.original_path(), Some(original.as_path()));
    assert_eq!(loaded.payload(), [4, 5, 6]);
    store.clear("failure-doc")?;
    assert!(store.load_latest("failure-doc")?.is_none());
    fs::remove_dir_all(root)?;
    Ok(())
}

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
