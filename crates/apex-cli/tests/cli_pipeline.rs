//! End-to-end tests for `apex-cli`: init, 3-platform packaging, signing, delta updates, hot-reload, and bench gates.

use std::fs;

use apex_cli::{
    BenchMetrics, DevWatcher, KeyPair, PackageConfig, SignedManifest, SnapshotSession,
    TargetPlatform, apply_verified_update, compute_delta, evaluate_budget, init_project,
    package_app, run_from_args, sign_manifest, verify_manifest,
};
use apex_runtime::{AppSnapshot, WindowSnapshot};

#[test]
fn scaffold_packages_signs_and_updates_end_to_end() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = std::env::temp_dir().join(format!("apex-cli-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;

    // 1. Scaffold project via `apex init`.
    let project_dir = init_project(&tmp, "demo-app")?;
    assert!(project_dir.join("Cargo.toml").exists());
    assert!(project_dir.join("src/main.rs").exists());

    // 2. Package for macOS, Windows, and Linux.
    let bin_v1 = tmp.join("demo-bin-v1");
    let v1_bytes = b"APEX_BINARY_HEADER_V1_SHARED_PAYLOAD_000000000000_TAIL_MARKER";
    fs::write(&bin_v1, v1_bytes)?;

    for target in [
        TargetPlatform::MacOs,
        TargetPlatform::Windows,
        TargetPlatform::Linux,
    ] {
        let out = package_app(&PackageConfig::new(
            "DemoApp",
            "dev.apex.demo",
            "0.1.0",
            target,
            &bin_v1,
            tmp.join("dist"),
        ))?;
        assert!(out.files_created().len() >= 2);
        assert!(out.root_path().exists());
    }

    // 3. Sign v2 artifact, compute compact delta patch, verify anti-downgrade & tamper rejection.
    let v2_bytes = b"APEX_BINARY_HEADER_V2_SHARED_PAYLOAD_000000000000_TAIL_MARKER";
    let key = KeyPair::from_seed("prod-2026", b"super-secret-release-seed");
    let manifest = sign_manifest("0.2.0", v2_bytes, &key);
    let decoded = SignedManifest::decode(&manifest.encode())?;
    verify_manifest(&decoded, v2_bytes, &key)?;

    let patch = compute_delta(v1_bytes, v2_bytes);
    assert!(
        patch.delta_bytes() < v2_bytes.len() / 2,
        "delta patch should reuse shared prefix and suffix"
    );

    let updated = apply_verified_update("0.1.0", v1_bytes, &patch, &decoded, &key)?;
    assert_eq!(updated.new_version(), "0.2.0");
    assert_eq!(updated.bytes(), v2_bytes);

    // Reject downgrade.
    assert!(apply_verified_update("0.2.0", v1_bytes, &patch, &decoded, &key).is_err());

    // Reject forged key.
    let wrong_key = KeyPair::from_seed("prod-2026", b"wrong-seed");
    assert!(verify_manifest(&decoded, v2_bytes, &wrong_key).is_err());

    // 4. Hot-reload snapshot session & file watcher.
    let snap_session = SnapshotSession::new(tmp.join("dev.snapshot"));
    let mut snap = AppSnapshot::new();
    snap.push_window(WindowSnapshot::new("w1", "Demo", 800, 600, 0, 0));
    snap_session.save(&snap)?;
    assert_eq!(snap_session.load()?, Some(snap));

    let mut watcher = DevWatcher::new();
    assert!(
        watcher
            .poll_changed(std::slice::from_ref(&bin_v1))
            .is_empty()
    );

    // 5. Performance regression gate pass & fail checks.
    let good = evaluate_budget(BenchMetrics::new(0, 0.2, 0.7, 2.8, 4, 0.96, 0.99, 6.0));
    assert!(good.passed());
    let bad = evaluate_budget(BenchMetrics::new(
        1, 12.0, 22.0, 15.0, 200, 0.70, 0.80, 25.0,
    ));
    assert_eq!(bad.violations().len(), 8);

    // 6. CLI argument dispatch smoke check.
    let bench_out = run_from_args(&[String::from("bench")])?;
    assert!(bench_out.contains("passed"));

    let _ = fs::remove_dir_all(&tmp);
    Ok(())
}
