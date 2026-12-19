//! Cargo command dispatch and command-specific filesystem failure propagation.
use apex::cli::{
    CliError, Command, KeyPair, TargetPlatform, run_command, run_from_args, sign_manifest,
};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn init_and_package_dispatch_generate_expected_metadata() -> Result<(), Box<dyn std::error::Error>>
{
    let root = std::env::temp_dir().join(format!(
        "apex-dispatch-package-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let created = run_command(Command::Init {
        name: "dispatch-app".into(),
        parent_dir: root.clone(),
        apex_path: None,
    })?;
    assert_eq!(
        created,
        format!(
            "Created Apex project at {}",
            root.join("dispatch-app").display()
        )
    );
    assert!(root.join("dispatch-app/Cargo.toml").is_file());
    let binary = root.join("artifact");
    fs::write(&binary, b"executable")?;
    let bundle = root.join("dist").join("MixedCase.app");
    let packaged = run_command(Command::Package {
        target: TargetPlatform::MacOs,
        app_name: "MixedCase".into(),
        version: "2.3.4".into(),
        binary,
        out_dir: root.join("dist"),
        lsui_element: true,
        ad_hoc_sign: false,
        sign_identity: None,
    })?;
    assert_eq!(
        packaged,
        format!("Packaged 2 file(s) at {}", bundle.display())
    );
    assert_eq!(
        fs::read(bundle.join("Contents/MacOS/MixedCase"))?,
        b"executable"
    );
    let plist = fs::read_to_string(bundle.join("Contents/Info.plist"))?;
    assert!(plist.contains("<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>"));
    assert!(plist.contains("<key>CFBundleShortVersionString</key><string>2.3.4</string>"));
    assert!(plist.contains("<key>CFBundlePackageType</key><string>APPL</string>"));
    assert!(plist.contains("<key>LSMinimumSystemVersion</key><string>13.0</string>"));
    assert!(plist.contains("<key>NSPrincipalClass</key><string>NSApplication</string>"));
    assert!(plist.contains("<key>CFBundleIdentifier</key><string>dev.apex.mixedcase</string>"));
    assert!(plist.contains("<key>CFBundleVersion</key><string>2.3.4</string>"));
    assert!(plist.contains("<key>LSUIElement</key><true/>"));

    let plan = run_command(Command::Notarize {
        app_path: bundle.clone(),
        apple_id: String::from("dev@apex.local"),
        team_id: String::from("TEAM123"),
        sign_identity: None,
        dry_run: true,
    })?;
    assert!(plan.contains("codesign"));
    assert!(plan.contains("notarytool"));
    assert!(plan.contains("stapler"));
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn verify_and_atomic_update_errors_preserve_inputs_and_existing_outputs()
-> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-update-dispatch-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(&root)?;
    let base = root.join("base.bin");
    let target = root.join("target.bin");
    let manifest = root.join("release.manifest");
    let output = root.join("upgraded.bin");
    fs::write(&base, b"base artifact")?;
    fs::write(&target, b"target artifact")?;
    let key = KeyPair::from_seed("key", b"seed");
    fs::write(
        &manifest,
        sign_manifest("1.1.0", b"target artifact", &key).encode(),
    )?;
    let missing = root.join("missing.bin");
    let Err(CliError::Io { path, .. }) = run_command(Command::Verify {
        manifest: manifest.clone(),
        file: missing.clone(),
        key_id: "key".into(),
        seed: "seed".into(),
    }) else {
        return Err("expected verified artifact read failure".into());
    };
    assert_eq!(path, missing.display().to_string());
    let update = || Command::Update {
        current_version: "1.0.0".into(),
        base_file: base.clone(),
        target_file: target.clone(),
        manifest: manifest.clone(),
        key_id: "key".into(),
        seed: "seed".into(),
        out_path: output.clone(),
    };
    let tmp = output.with_extension("update.tmp");
    fs::write(&output, b"previous output")?;
    fs::create_dir(&tmp)?;
    let Err(CliError::Io { path, .. }) = run_command(update()) else {
        return Err("expected temporary update write failure".into());
    };
    assert_eq!(path, tmp.display().to_string());
    assert_eq!(fs::read(&output)?, b"previous output");
    fs::remove_dir(&tmp)?;
    fs::remove_file(&output)?;
    fs::create_dir(&output)?;
    fs::write(output.join("keep"), b"existing")?;
    let Err(CliError::Io { path, .. }) = run_command(update()) else {
        return Err("expected update rename failure".into());
    };
    assert_eq!(path, output.display().to_string());
    assert_eq!(fs::read(&tmp)?, b"target artifact");
    assert_eq!(fs::read(output.join("keep"))?, b"existing");
    assert_eq!(fs::read(&base)?, b"base artifact");
    assert_eq!(fs::read(&target)?, b"target artifact");
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn missing_cargo_executable_reports_the_failed_operation() -> Result<(), Box<dyn std::error::Error>>
{
    let root = std::env::temp_dir().join(format!(
        "apex-missing-cargo-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(&root)?;
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_apex"))
        .arg("check")
        .env("PATH", &root)
        .current_dir(&root)
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)?.contains("filesystem error at cargo check:"));
    fs::remove_dir_all(root)?;
    Ok(())
}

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
