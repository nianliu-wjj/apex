//! P0 regression test for `apex init --apex-path` generating local path dependencies.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use apex_cli::{Command, run_command};

#[test]
fn init_with_apex_path_writes_buildable_local_path_dependencies()
-> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-p0-init-path-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let _ = fs::remove_dir_all(&root);
    let workspace = std::path::PathBuf::from("D:/apex");
    let _ = run_command(Command::Init {
        name: "local-demo".into(),
        parent_dir: root.clone(),
        apex_path: Some(workspace),
    })?;
    let cargo_toml = fs::read_to_string(root.join("local-demo/Cargo.toml"))?;
    assert!(cargo_toml.contains("path = \"D:/apex/crates/apex-runtime\""));
    assert!(cargo_toml.contains("path = \"D:/apex/crates/apex-log\""));
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
