//! End-to-end tests for `apex-cli`: init, 3-platform packaging, signing, delta updates, hot-reload, and bench gates.

use std::fs;

use apex::cli::{
    BenchMetrics, DevWatcher, KeyPair, PackageConfig, SignedManifest, SnapshotSession,
    TargetPlatform, apply_verified_update, compute_delta, evaluate_budget, init_project,
    package_app, run_from_args, sign_manifest, verify_manifest,
};
use apex::runtime::{AppSnapshot, WindowSnapshot};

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
        match target {
            TargetPlatform::MacOs => {
                let plist = fs::read_to_string(out.root_path().join("Contents/Info.plist"))?;
                assert!(plist.contains("NSSupportsAutomaticGraphicsSwitching"));
                assert!(plist.contains("NSAppleEventsUsageDescription"));
            }
            TargetPlatform::Linux => {
                let apprun = fs::read_to_string(out.root_path().join("AppRun"))?;
                assert!(apprun.contains("usr/bin/DemoApp"));
                let desktop = fs::read_to_string(out.root_path().join("DemoApp.desktop"))?;
                assert!(desktop.contains("Version=1.0"));
                assert!(desktop.contains("X-AppVersion=0.1.0"));
                let control = fs::read_to_string(out.root_path().join("DEBIAN/control"))?;
                assert!(control.contains("Architecture:"));
                assert!(control.contains("Section: utils"));
            }
            TargetPlatform::Windows => {
                assert!(out.root_path().join("app.manifest").is_file());
            }
        }
    }

    // 3. Sign v2 artifact, compute compact delta patch, verify anti-downgrade & tamper rejection.
    let v2_bytes = b"APEX_BINARY_HEADER_V2_SHARED_PAYLOAD_000000000000_TAIL_MARKER";
    let key = KeyPair::from_seed("prod-2026", b"super-secret-release-seed");
    assert!(format!("{key:?}").contains("[REDACTED]"));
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

#[test]
fn cli_supports_verify_update_dev_docs_lsui_element_and_live_headless_bench()
-> Result<(), Box<dyn std::error::Error>> {
    use apex::cli::{compute_workspace_fingerprint, run_live_headless_bench};

    let tmp = std::env::temp_dir().join(format!("apex-cli-full-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;

    // 1. macOS LSUIElement 打包选项（刘海/状态栏无 Dock 图标应用必需）。
    let v1_path = tmp.join("v1.bin");
    let v2_path = tmp.join("v2.bin");
    fs::write(&v1_path, b"APEX_APP_V1_COMMON_PAYLOAD_1234567890")?;
    fs::write(&v2_path, b"APEX_APP_V2_COMMON_PAYLOAD_1234567890")?;

    let mac_out = package_app(
        &PackageConfig::new(
            "NotchApp",
            "dev.apex.notch",
            "0.2.0",
            TargetPlatform::MacOs,
            &v2_path,
            tmp.join("dist"),
        )
        .with_lsui_element(true),
    )?;
    let plist = fs::read_to_string(mac_out.root_path().join("Contents").join("Info.plist"))?;
    assert!(plist.contains("<key>LSUIElement</key><true/>"));

    // 2. CLI `sign` + `verify` + `update` 全命令链路。
    let manifest_path = tmp.join("v2.manifest");
    let sign_out = run_from_args(&[
        "sign".into(),
        "--version".into(),
        "0.2.0".into(),
        "--file".into(),
        v2_path.display().to_string(),
        "--key-id".into(),
        "rel-key".into(),
        "--seed".into(),
        "secret-seed".into(),
        "--out".into(),
        manifest_path.display().to_string(),
    ])?;
    assert!(sign_out.contains("Signed 0.2.0"));

    let verify_out = run_from_args(&[
        "verify".into(),
        "--manifest".into(),
        manifest_path.display().to_string(),
        "--file".into(),
        v2_path.display().to_string(),
        "--key-id".into(),
        "rel-key".into(),
        "--seed".into(),
        "secret-seed".into(),
    ])?;
    assert!(verify_out.contains("Verified 0.2.0"));

    let upgraded_path = tmp.join("upgraded.bin");
    let update_out = run_from_args(&[
        "update".into(),
        "--current".into(),
        "0.1.0".into(),
        "--base".into(),
        v1_path.display().to_string(),
        "--target".into(),
        v2_path.display().to_string(),
        "--manifest".into(),
        manifest_path.display().to_string(),
        "--key-id".into(),
        "rel-key".into(),
        "--seed".into(),
        "secret-seed".into(),
        "--out".into(),
        upgraded_path.display().to_string(),
    ])?;
    assert!(update_out.contains("Updated 0.1.0 -> 0.2.0"));
    assert_eq!(fs::read(&upgraded_path)?, fs::read(&v2_path)?);

    // 3. 工作区内容指纹忽略 target/ 和 .git/，且 `apex dev --once` 可无阻塞完成一次巡检。
    let proj = init_project(&tmp, "watch-demo")?;
    let fp1 = compute_workspace_fingerprint(&proj)?;
    fs::create_dir_all(proj.join("target"))?;
    fs::write(proj.join("target").join("ignored.o"), b"123")?;
    let fp2 = compute_workspace_fingerprint(&proj)?;
    assert_eq!(fp1, fp2);
    fs::write(
        proj.join("src").join("main.rs"),
        b"fn main() { /* edited */ }\n",
    )?;
    let fp3 = compute_workspace_fingerprint(&proj)?;
    assert_ne!(fp2, fp3);

    let dev_out = run_from_args(&[
        "dev".into(),
        "--dir".into(),
        proj.display().to_string(),
        "--once".into(),
    ])?;
    assert!(dev_out.contains("fingerprint="));

    // 4. `apex docs --out-dir` 生成组件目录 Markdown 与 HTML。
    let docs_dir = tmp.join("generated-docs");
    let docs_out = run_from_args(&[
        "docs".into(),
        "--out-dir".into(),
        docs_dir.display().to_string(),
    ])?;
    assert!(docs_out.contains("Generated"));
    assert!(fs::read_to_string(docs_dir.join("components.md"))?.contains("Button"));
    assert!(fs::read_to_string(docs_dir.join("index.html"))?.contains("<html"));

    // 5. 真实无头基准采集 + 8MB hello 包体硬阈值校验。
    let live = run_live_headless_bench()?;
    assert_eq!(live.idle_software_frames(), 0);
    assert!((2..=20).contains(&live.scene_batches()));
    assert!(evaluate_budget(BenchMetrics::new(0, 0.2, 0.7, 2.8, 4, 0.96, 0.99, 7.9)).passed());
    assert!(!evaluate_budget(BenchMetrics::new(0, 0.2, 0.7, 2.8, 4, 0.96, 0.99, 9.5)).passed());

    let bench_json = run_from_args(&["bench".into(), "--json".into()])?;
    assert!(bench_json.starts_with('{') && bench_json.contains("\"passed\":true"));
    assert!(bench_json.contains("\"hello_binary_mb\":null"));
    let hello = tmp.join("hello");
    fs::File::create(&hello)?.set_len(6 * 1_048_576)?;
    let with_hello = [
        "bench".into(),
        "--json".into(),
        "--hello-bin".into(),
        hello.display().to_string(),
    ];
    assert!(run_from_args(&with_hello)?.contains("\"hello_binary_mb\":6.0000"));
    fs::OpenOptions::new()
        .write(true)
        .open(&hello)?
        .set_len(9 * 1_048_576)?;
    assert!(
        matches!(run_from_args(&with_hello), Err(apex::cli::CliError::BudgetFailed(details)) if details.contains("hello_binary_mb=9.000"))
    );
    assert!(run_from_args(&with_hello[..3]).is_err());

    let _ = fs::remove_dir_all(&tmp);
    Ok(())
}
