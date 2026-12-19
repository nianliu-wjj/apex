//! Startup flag parsing, empty handoffs, lock release, and filesystem errors.
use apex::app::{InstanceError, InstanceRole, SingleInstanceGate, StartupFlags};
use std::{
    fs,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[test]
fn handoff_polling_handles_missing_queues_sorted_packets_and_io_errors()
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
        "apex-handoff-poll-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let InstanceRole::Primary(mut primary) =
        SingleInstanceGate::acquire(&root, "poll-cases", vec![])?
    else {
        return Err("expected primary instance".into());
    };
    let queue = root.join("poll-cases.handoff");
    fs::remove_dir(&queue)?;
    assert!(primary.poll_handed_files()?.is_empty());
    fs::create_dir(&queue)?;
    fs::write(queue.join("ignored.tmp"), b"unfinished")?;
    fs::write(queue.join("02.handoff"), b"second\n\n")?;
    fs::write(queue.join("01.handoff"), b"first\n\nthird\r\n")?;
    assert_eq!(
        primary.poll_handed_files()?,
        ["first", "third", "second"].map(std::path::PathBuf::from)
    );
    assert!(queue.join("ignored.tmp").is_file());
    assert!(!queue.join("01.handoff").exists());
    assert!(!queue.join("02.handoff").exists());
    assert!(matches!(
        SingleInstanceGate::acquire(&root, "poll-cases", vec!["secondary".into()])?,
        InstanceRole::HandedOff
    ));
    assert_eq!(
        primary.poll_handed_files()?,
        [std::path::PathBuf::from("secondary")]
    );
    #[cfg(feature = "logging")]
    {
        let events = capture.snapshot();
        assert!(events.iter().any(|event| {
            event.target() == "apex::app::instance"
                && event.message() == "received launch files from secondary instance"
                && event.field("count") == Some("3")
        }));
        assert!(events.iter().any(|event| {
            event.message() == "handed off launch arguments to primary instance"
                && event.field("app_id") == Some("\"poll-cases\"")
                && event.field("handed_files") == Some("1")
        }));
    }
    let bad = queue.join("broken.handoff");
    fs::write(&bad, [0xff])?;
    let Err(InstanceError::Io { path, .. }) = primary.poll_handed_files() else {
        return Err("expected packet read error".into());
    };
    assert_eq!(path, bad.display().to_string());
    assert_eq!(fs::read(&bad)?, [0xff]);
    fs::remove_file(&bad)?;
    fs::remove_file(queue.join("ignored.tmp"))?;
    fs::remove_dir(&queue)?;
    fs::write(&queue, b"blocked queue")?;
    let Err(InstanceError::Io { path, .. }) = primary.poll_handed_files() else {
        return Err("expected queue traversal error".into());
    };
    assert_eq!(path, queue.display().to_string());
    assert_eq!(fs::read(&queue)?, b"blocked queue");
    fs::remove_file(&queue)?;
    fs::create_dir(&queue)?;
    fs::write(queue.join("03.handoff"), b"recovered\n")?;
    assert_eq!(
        primary.poll_handed_files()?,
        [std::path::PathBuf::from("recovered")]
    );
    drop(primary);
    assert!(!root.join("poll-cases.lock").exists());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn handoff_directory_creation_errors_leave_the_lock_unclaimed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-handoff-create-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(&root)?;
    let queue = root.join("blocked.handoff");
    fs::write(&queue, b"existing file")?;
    let Err(InstanceError::Io { path, .. }) = SingleInstanceGate::acquire(&root, "blocked", vec![])
    else {
        return Err("expected handoff directory creation error".into());
    };
    assert_eq!(path, queue.display().to_string());
    assert!(!root.join("blocked.lock").exists());
    assert_eq!(fs::read(&queue)?, b"existing file");
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn startup_flags_read_the_process_environment_in_isolation()
-> Result<(), Box<dyn std::error::Error>> {
    const CHILD: &str = "APEX_STARTUP_FLAGS_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let flags = StartupFlags::from_env();
        assert!(flags.smoke());
        assert!(flags.stalls_log().is_none());
        assert_eq!(flags.frames_log(), Some(std::path::Path::new("frames.log")));
        assert_eq!(flags.reveal_budget(), Duration::from_millis(42));
        return Ok(());
    }
    let output = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "startup_flags_read_the_process_environment_in_isolation",
        ])
        .env(CHILD, "1")
        .env("APEX_SMOKE", " TRUE ")
        .env("APEX_STALLS", "  ")
        .env("APEX_FRAMES", "frames.log")
        .env("APEX_REVEAL_BUDGET_MS", " 42 ")
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[test]
fn startup_flags_validate_lookup_values() {
    let default = StartupFlags::from_lookup(|_| None);
    assert_eq!(default, StartupFlags::default());
    assert!(!default.smoke());
    assert!(default.frames_log().is_none() && default.stalls_log().is_none());
    for raw in ["0", "invalid", ""] {
        assert_eq!(
            StartupFlags::from_lookup(|key| (key == "APEX_REVEAL_BUDGET_MS").then(|| raw.into()))
                .reveal_budget(),
            Duration::from_millis(1500)
        );
    }
    let flags = StartupFlags::from_lookup(|key| {
        Some(
            match key {
                "APEX_SMOKE" => " yes ",
                "APEX_STALLS" => "stalls",
                "APEX_FRAMES" => "frames",
                _ => "100",
            }
            .into(),
        )
    });
    assert!(flags.smoke());
    assert_eq!(flags.reveal_budget(), Duration::from_millis(100));
    assert_eq!(flags.frames_log(), Some(std::path::Path::new("frames")));
    assert_eq!(flags.stalls_log(), Some(std::path::Path::new("stalls")));
}

#[test]
fn gate_handoffs_empty_and_nonempty_launches_and_releases_lock()
-> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-instance-cases-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let InstanceRole::Primary(mut primary) =
        SingleInstanceGate::acquire(&root, "test/app", vec!["initial".into()])?
    else {
        return Err("expected primary".into());
    };
    assert_eq!(
        primary.initial_files(),
        &[std::path::PathBuf::from("initial")]
    );
    assert!(matches!(
        SingleInstanceGate::acquire(&root, "test/app", vec![])?,
        InstanceRole::HandedOff
    ));
    assert!(primary.poll_handed_files()?.is_empty());
    assert!(matches!(
        SingleInstanceGate::acquire(&root, "test/app", vec!["second".into()])?,
        InstanceRole::HandedOff
    ));
    assert_eq!(
        primary.poll_handed_files()?,
        vec![std::path::PathBuf::from("second")]
    );
    assert!(primary.poll_handed_files()?.is_empty());
    drop(primary);
    let next = SingleInstanceGate::acquire(&root, "test/app", vec![])?;
    assert!(matches!(next, InstanceRole::Primary(_)));
    drop(next);
    let blocked = root.join("blocked");
    fs::write(&blocked, "file")?;
    assert!(SingleInstanceGate::acquire(&blocked, "app", vec![]).is_err());
    fs::remove_dir_all(root)?;
    Ok(())
}
