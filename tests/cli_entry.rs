//! Workbench process entry points and isolated logging environments.

use std::process::Command;
use std::sync::Mutex;

static CLI_TEST_LOCK: Mutex<()> = Mutex::new(());

fn isolated_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_apex-workbench"));
    command.env_clear();
    for key in [
        "PATH",
        "HOME",
        "USERPROFILE",
        "TEMP",
        "TMP",
        "SYSTEMROOT",
        "SystemRoot",
        "WINDIR",
        "COMSPEC",
        "XDG_RUNTIME_DIR",
        "DISPLAY",
        "WAYLAND_DISPLAY",
    ] {
        if let Ok(value) = std::env::var(key) {
            command.env(key, value);
        }
    }
    command
}

#[test]
fn cli_help_errors_and_headless_modes_exit_with_correct_status()
-> Result<(), Box<dyn std::error::Error>> {
    let _guard = CLI_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for (args, log, success) in [
        (vec!["--help"], None, true),
        (vec!["--help"], Some("invalid-level"), true),
        (vec!["--help"], Some("off"), true),
        (vec!["--unknown"], None, false),
        (
            vec!["--headless", "--software", "--idle", "--no-vsync"],
            None,
            true,
        ),
    ] {
        let mut command = isolated_command();
        command.args(args);
        if let Some(log) = log {
            command.env("APEX_LOG", log);
        }
        let output = command.output()?;
        assert_eq!(
            output.status.success(),
            success,
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(())
}
