//! Cargo command dispatch and command-specific filesystem failure propagation.
use apex_cli::{Command, run_command, run_from_args};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn check_build_and_command_failures_use_real_dispatch_paths()
-> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-cli-dispatch-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(root.join("src"))?;
    let manifest = root.join("Cargo.toml");
    fs::write(
        &manifest,
        "[package]\nname = \"apex-dispatch-fixture\"\nversion = \"0.0.0\"\nedition = \"2024\"\n",
    )?;
    fs::write(root.join("src/main.rs"), "fn main() {}\n")?;
    // Child Cargo uses its own artifacts so concurrent workspace builds do not block this fixture.
    let invoke = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_apex"))
            .args(args)
            .env("CARGO_TARGET_DIR", root.join("target"))
            .output()
    };
    let manifest_arg = manifest.to_string_lossy();
    for args in [
        vec!["check", "--manifest-path", manifest_arg.as_ref()],
        vec!["build", "--manifest-path", manifest_arg.as_ref()],
        vec![
            "build",
            "--release",
            "--manifest-path",
            manifest_arg.as_ref(),
        ],
    ] {
        let output = invoke(&args)?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8(output.stdout)?.contains("succeeded"));
    }
    assert!(
        run_command(Command::Check {
            manifest_path: Some(root.join("missing.toml"))
        })
        .is_err()
    );
    let missing = root.join("missing");
    let artifact = root.join("artifact");
    fs::write(&artifact, b"artifact")?;
    let bad_output = root.join("missing-parent/out");
    for command in [
        Command::Sign {
            version: "1.0.0".into(),
            file: missing.clone(),
            key_id: "key".into(),
            seed: "seed".into(),
            out_path: root.join("manifest"),
        },
        Command::Sign {
            version: "1.0.0".into(),
            file: artifact.clone(),
            key_id: "key".into(),
            seed: "seed".into(),
            out_path: bad_output,
        },
        Command::Verify {
            manifest: missing.clone(),
            file: artifact.clone(),
            key_id: "key".into(),
            seed: "seed".into(),
        },
        Command::Update {
            current_version: "1.0.0".into(),
            base_file: missing.clone(),
            target_file: artifact.clone(),
            manifest: missing.clone(),
            key_id: "key".into(),
            seed: "seed".into(),
            out_path: missing.clone(),
        },
        Command::Update {
            current_version: "1.0.0".into(),
            base_file: artifact.clone(),
            target_file: missing.clone(),
            manifest: missing.clone(),
            key_id: "key".into(),
            seed: "seed".into(),
            out_path: missing.clone(),
        },
        Command::Update {
            current_version: "1.0.0".into(),
            base_file: artifact.clone(),
            target_file: artifact.clone(),
            manifest: missing.clone(),
            key_id: "key".into(),
            seed: "seed".into(),
            out_path: missing.clone(),
        },
    ] {
        assert!(run_command(command).is_err());
    }
    assert!(
        run_from_args(&[
            "check".into(),
            "--manifest-path".into(),
            root.join("missing.toml").to_string_lossy().into_owned()
        ])
        .is_err()
    );
    fs::remove_dir_all(root)?;
    Ok(())
}
