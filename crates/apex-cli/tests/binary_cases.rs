//! Real CLI process exit status, help output, and invalid command errors.
use std::process::Command;

#[test]
fn binary_help_and_failure_have_expected_exit_status() -> Result<(), Box<dyn std::error::Error>> {
    let help = Command::new(env!("CARGO_BIN_EXE_apex"))
        .arg("--help")
        .output()?;
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout)?.contains("Usage:"));
    let invalid = Command::new(env!("CARGO_BIN_EXE_apex"))
        .arg("unknown-test-command")
        .output()?;
    assert!(!invalid.status.success());
    assert!(String::from_utf8(invalid.stderr)?.contains("unknown subcommand"));
    Ok(())
}
