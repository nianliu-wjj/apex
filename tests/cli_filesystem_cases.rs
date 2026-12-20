//! Scaffolding, packaging, watcher, documentation, and snapshot filesystem failures.
use apex::cli::*;
use apex::runtime::AppSnapshot;
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn filesystem_modules_preserve_inputs_and_report_failures() -> Result<(), Box<dyn std::error::Error>>
{
    let root = std::env::temp_dir().join(format!(
        "apex-cli-cases-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(&root)?;
    for name in ["", "../escape", "a b", "中"] {
        assert!(init_project(&root, name).is_err());
    }
    let project = init_project(&root, "demo-app")?;
    assert!(init_project(&root, "demo-app").is_err());
    assert!(fs::read_to_string(project.join("src/main.rs"))?.contains("Hello from demo-app"));
    let binary = root.join("binary");
    fs::write(&binary, b"binary")?;
    for target in [
        TargetPlatform::MacOs,
        TargetPlatform::Windows,
        TargetPlatform::Linux,
    ] {
        let config = PackageConfig::new(
            "Demo",
            "test.demo",
            "1.0.0",
            target,
            &binary,
            root.join("dist"),
        );
        let output = package_app(&config)?;
        assert!(output.root_path().is_dir());
        assert!(output.files_created().iter().all(|p| p.is_file()));
    }
    for (alias, target) in [
        ("darwin", TargetPlatform::MacOs),
        ("win", TargetPlatform::Windows),
        (" LINUX ", TargetPlatform::Linux),
    ] {
        assert_eq!(TargetPlatform::parse(alias)?, target);
    }
    assert!(TargetPlatform::parse("android").is_err());
    let bad = PackageConfig::new(
        "Bad",
        "test.bad",
        "1",
        TargetPlatform::Linux,
        root.join("missing"),
        &root,
    );
    assert!(package_app(&bad).is_err());
    let blocked = root.join("blocked");
    fs::write(&blocked, b"file")?;
    assert!(generate_catalog_docs(&blocked).is_err());
    assert!(init_project(&blocked, "child").is_err());
    let docs = generate_catalog_docs(&root.join("docs"))?;
    assert_eq!(docs.len(), 2);
    assert!(fs::read_to_string(&docs[0])?.contains("VirtualTree"));
    assert!(fs::read_to_string(&docs[1])?.contains("<!doctype html>"));
    let source = root.join("sources");
    fs::create_dir_all(source.join("target"))?;
    fs::create_dir_all(source.join(".git"))?;
    fs::write(source.join("a.rs"), b"first")?;
    let before = compute_workspace_fingerprint(&source)?;
    fs::write(source.join("target/output"), b"ignored")?;
    fs::write(source.join(".git/config"), b"ignored")?;
    assert_eq!(compute_workspace_fingerprint(&source)?, before);
    fs::write(source.join("a.rs"), b"second")?;
    assert_ne!(compute_workspace_fingerprint(&source)?, before);
    assert!(compute_workspace_fingerprint(&root.join("missing")).is_err());
    let mut watcher = DevWatcher::new();
    let paths = vec![source.join("a.rs"), root.join("missing")];
    assert!(watcher.poll_changed(&paths).is_empty());
    assert!(watcher.poll_changed(&paths).is_empty());
    let changed_file = fs::OpenOptions::new().write(true).open(&paths[0])?;
    let modified = changed_file.metadata()?.modified()? + std::time::Duration::from_secs(1);
    changed_file.set_times(fs::FileTimes::new().set_modified(modified))?;
    assert_eq!(watcher.poll_changed(&paths), vec![paths[0].clone()]);
    drop(changed_file);
    let session = SnapshotSession::new(root.join("nested/app.snapshot"));
    assert!(session.load()?.is_none());
    session.save(&AppSnapshot::default())?;
    assert!(session.load()?.is_some());
    fs::write(session.path(), "invalid snapshot")?;
    assert!(session.load().is_err());
    assert!(
        SnapshotSession::new(blocked.join("child"))
            .save(&AppSnapshot::default())
            .is_err()
    );
    assert!(
        run_command(Command::Dev {
            dir: source.clone(),
            once: true
        })?
        .contains("Dev watcher ready")
    );
    assert!(
        run_command(Command::Dev {
            dir: source,
            once: false
        })?
        .contains("Watching")
    );
    assert!(run_from_args(&["help".into()])?.contains("Usage:"));
    fs::remove_dir_all(root)?;
    Ok(())
}
