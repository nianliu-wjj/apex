//! Atomic snapshot failures retain previous state; relative paths work without a parent.
use apex::cli::{CliError, SnapshotSession};
use apex::runtime::{AppSnapshot, WindowSnapshot};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn snapshot_io_failures_preserve_existing_state() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-snapshot-io-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let path = root.join("app.snapshot");
    let session = SnapshotSession::new(&path);
    session.save(&AppSnapshot::new())?;
    let previous = fs::read(&path)?;
    let mut updated = AppSnapshot::new();
    updated.push_window(WindowSnapshot::new("w1", "Updated", 200, 100, 0, 0));
    let tmp = path.with_extension("snapshot.tmp");
    fs::create_dir(&tmp)?;

    let Err(CliError::Io { path: failed, .. }) = session.save(&updated) else {
        return Err("expected temporary snapshot write failure".into());
    };
    assert_eq!(failed, tmp.display().to_string());
    assert_eq!(fs::read(&path)?, previous);
    fs::remove_dir(&tmp)?;
    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    fs::write(path.join("keep"), b"existing")?;

    let Err(CliError::Io { path: failed, .. }) = session.save(&updated) else {
        return Err("expected snapshot rename failure".into());
    };
    assert_eq!(failed, path.display().to_string());
    assert_eq!(AppSnapshot::decode(&fs::read_to_string(&tmp)?)?, updated);
    assert_eq!(fs::read(path.join("keep"))?, b"existing");
    let Err(CliError::Io { path: failed, .. }) = session.load() else {
        return Err("expected directory snapshot read failure".into());
    };
    assert_eq!(failed, path.display().to_string());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn relative_snapshot_paths_roundtrip_without_a_parent_directory()
-> Result<(), Box<dyn std::error::Error>> {
    const CHILD: &str = "APEX_RELATIVE_SNAPSHOT_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let session = SnapshotSession::new("relative.snapshot");
        assert_eq!(session.path(), std::path::Path::new("relative.snapshot"));
        session.save(&AppSnapshot::new())?;
        assert_eq!(session.load()?, Some(AppSnapshot::new()));
        assert!(!std::path::Path::new("relative.snapshot.tmp").exists());
        return Ok(());
    }
    let root = std::env::temp_dir().join(format!(
        "apex-relative-snapshot-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(&root)?;
    let output = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "relative_snapshot_paths_roundtrip_without_a_parent_directory",
        ])
        .env(CHILD, "1")
        .current_dir(&root)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        SnapshotSession::new(root.join("relative.snapshot")).load()?,
        Some(AppSnapshot::new())
    );
    fs::remove_dir_all(root)?;
    Ok(())
}
