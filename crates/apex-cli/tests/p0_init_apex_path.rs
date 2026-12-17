//! P0 regression test for `apex init --apex-path` generating local path dependencies.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use apex_cli::{Command, run_command};

/// 从 `crates/apex-cli` 向上两级推导工作区根目录，避免盘符或绝对路径字面量硬编码。
fn workspace_root() -> Result<PathBuf, Box<dyn std::error::Error>> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| "crates/apex-cli must live two levels under the workspace root".into())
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
    assert!(cargo_toml.contains(&format!("path = \"{normalized}/crates/apex-runtime\"")));
    assert!(cargo_toml.contains(&format!("path = \"{normalized}/crates/apex-log\"")));
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
