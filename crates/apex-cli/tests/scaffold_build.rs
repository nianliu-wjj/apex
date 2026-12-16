//! 验证 `apex init` 脚手架生成的新工程可直接 `cargo check --offline` 构建，
//! 并对无效 `--apex-path` 返回明确错误。

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn unique_temp_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("apex-scaffold-{label}-{}-{n}", std::process::id()))
}

#[test]
fn init_rejects_invalid_apex_path_instead_of_emitting_unbuildable_manifest() {
    let tmp = unique_temp_dir("invalid-path");
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::create_dir_all(&tmp);
    let bad = tmp.join("not-a-repo");
    let result = apex_cli::init_project_with_apex_path(&tmp, "demo", Some(&bad));
    assert!(result.is_err(), "expected invalid --apex-path to fail");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn init_generates_buildable_project_with_auto_discovered_workspace()
-> Result<(), Box<dyn std::error::Error>> {
    let tmp = unique_temp_dir("buildable");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;

    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .ok_or("failed to locate workspace root")?
        .to_path_buf();

    let project_dir = apex_cli::init_project_with_apex_path(&tmp, "demo_app", Some(&repo))?;
    assert!(project_dir.join("Cargo.toml").is_file());
    assert!(project_dir.join("src/main.rs").is_file());
    assert!(project_dir.join(".gitignore").is_file());
    assert!(project_dir.join("README.md").is_file());

    let cargo_toml = std::fs::read_to_string(project_dir.join("Cargo.toml"))?;
    assert!(cargo_toml.contains("crates/apex-runtime"));
    assert!(cargo_toml.contains("crates/apex-log"));
    assert!(!cargo_toml.contains("apex-runtime = \"0.1\""));

    let out = Command::new("cargo")
        .current_dir(&project_dir)
        .env("CARGO_TARGET_DIR", tmp.join("target"))
        .env("CARGO_INCREMENTAL", "0")
        .args(["check", "--offline", "-j", "1"])
        .output()?;
    let cleanup = std::fs::remove_dir_all(&tmp);
    let _ = cleanup;
    assert!(
        out.status.success(),
        "scaffolded project failed `cargo check --offline`:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(())
}
