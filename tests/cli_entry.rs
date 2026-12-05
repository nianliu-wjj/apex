//! Workbench process entry points and isolated logging environments.

use std::process::Command;

#[test]
fn cli_help_errors_and_headless_modes_exit_with_correct_status()
-> Result<(), Box<dyn std::error::Error>> {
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
        let mut command = Command::new(env!("CARGO_BIN_EXE_apex-workbench"));
        command.args(args).env_remove("APEX_LOG");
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
