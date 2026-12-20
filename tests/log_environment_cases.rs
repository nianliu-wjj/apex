//! Environment parsing runs in child processes to avoid global environment mutation races.

extern crate apex as apex_base;
use apex_base::log::{Config, Format, Level};
use std::process::Command;

#[test]
fn environment_configuration_variants() -> Result<(), Box<dyn std::error::Error>> {
    for scenario in ["valid", "invalid-level", "invalid-format", "empty"] {
        let output = Command::new(std::env::current_exe()?)
            .args(["--exact", "environment_configuration_child"])
            .env("APEX_LOG_TEST_SCENARIO", scenario)
            .env(
                "APEX_LOG_TEST",
                if scenario == "invalid-level" {
                    "invalid"
                } else {
                    "debug,apex.ui=trace"
                },
            )
            .env(
                "APEX_LOG_TEST_FORMAT",
                if scenario == "invalid-format" {
                    "yaml"
                } else if scenario == "empty" {
                    " "
                } else {
                    "json"
                },
            )
            .env(
                "APEX_LOG_TEST_SPANS",
                if scenario == "empty" { "no" } else { " YES " },
            )
            .env("APEX_LOG_TEST_COLOR", "on")
            .output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    }
    Ok(())
}

#[test]
fn environment_configuration_child() -> Result<(), Box<dyn std::error::Error>> {
    let Ok(scenario) = std::env::var("APEX_LOG_TEST_SCENARIO") else {
        return Ok(());
    };
    let config = Config::from_env_with_prefix("APEX_LOG_TEST");
    if scenario.starts_with("invalid") {
        assert!(config.is_err());
    } else {
        let config = config?;
        assert_eq!(config.level(), Level::Debug);
        assert_eq!(config.effective_level_for("apex.ui"), Level::Trace);
        assert_eq!(
            config.format(),
            if scenario == "empty" {
                Format::Text
            } else {
                Format::Json
            }
        );
        assert_eq!(config.spans(), scenario != "empty");
        assert!(config.color());
    }
    Ok(())
}
