//! Startup flag parsing, empty handoffs, lock release, and filesystem errors.
use apex_app::{InstanceRole, SingleInstanceGate, StartupFlags};
use std::{
    fs,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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
