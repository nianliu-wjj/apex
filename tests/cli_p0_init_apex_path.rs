//! P0 regression test for `apex init --apex-path` generating local path dependencies.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use apex::cli::{Command, run_command};

/// 根包 `Cargo.toml` 所在目录即工作区根目录，避免盘符或绝对路径字面量硬编码。
fn workspace_root() -> Result<PathBuf, Box<dyn std::error::Error>> {
    Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

#[test]
fn init_with_apex_path_writes_buildable_local_path_dependencies()
-> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-p0-init-path-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let _ = fs::remove_dir_all(&root);
    let workspace = workspace_root()?;
    // 与 scaffold.rs 写入 Cargo.toml 时的路径分隔符归一方式保持一致。
    let normalized = workspace.to_string_lossy().replace('\\', "/");
    let _ = run_command(Command::Init {
        name: "local-demo".into(),
        parent_dir: root.clone(),
        apex_path: Some(workspace),
    })?;
    let cargo_toml = fs::read_to_string(root.join("local-demo/Cargo.toml"))?;
    assert!(cargo_toml.contains(&format!("path = \"{normalized}\"")));
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
