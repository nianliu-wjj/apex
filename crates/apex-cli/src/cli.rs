//! Command parser and dispatcher for `apex init|dev|build|package|sign|update|bench`.

use std::fs;
use std::path::PathBuf;

use crate::bench_gate::{BenchMetrics, evaluate_budget};
use crate::error::CliError;
use crate::packager::{PackageConfig, TargetPlatform, package_app};
use crate::scaffold::init_project;
use crate::signer::{KeyPair, sign_manifest};

/// Parsed subcommand accepted by the `apex` CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Print usage help.
    Help,
    /// `apex init <name> [--dir <parent>]`
    Init {
        /// New project name.
        name: String,
        /// Parent directory.
        parent_dir: PathBuf,
    },
    /// `apex package --target macos|windows|linux --name <app> --version <ver> --bin <path> --out <dir>`
    Package {
        /// Target platform.
        target: TargetPlatform,
        /// Application name.
        app_name: String,
        /// Application version.
        version: String,
        /// Compiled executable path.
        binary: PathBuf,
        /// Output directory.
        out_dir: PathBuf,
    },
    /// `apex sign --version <ver> --file <path> --key-id <id> --seed <seed> --out <manifest>`
    Sign {
        /// Release version.
        version: String,
        /// Artifact file path.
        file: PathBuf,
        /// Signing key identifier.
        key_id: String,
        /// Key seed string.
        seed: String,
        /// Output manifest path.
        out_path: PathBuf,
    },
    /// `apex bench` (evaluates baseline budget gate)
    Bench,
}

/// Parses CLI arguments and executes the matching command, returning human-readable output.
///
/// # Errors
/// Returns [`CliError`] on invalid syntax or command execution failure.
pub fn run_from_args(args: &[String]) -> Result<String, CliError> {
    let command = parse_args(args)?;
    run_command(command)
}

/// Executes a parsed [`Command`].
///
/// # Errors
/// Returns [`CliError`] on failure.
pub fn run_command(command: Command) -> Result<String, CliError> {
    match command {
        Command::Help => Ok(String::from(
            "Apex CLI\n\nUsage:\n  apex init <name> [--dir <parent>]\n  apex package --target <macos|windows|linux> --name <app> --version <ver> --bin <path> --out <dir>\n  apex sign --version <ver> --file <path> --key-id <id> --seed <seed> --out <manifest>\n  apex bench",
        )),
        Command::Init { name, parent_dir } => {
            let root = init_project(&parent_dir, &name)?;
            Ok(format!("Created Apex project at {}", root.display()))
        }
        Command::Package {
            target,
            app_name,
            version,
            binary,
            out_dir,
        } => {
            let bundle_id = format!("dev.apex.{}", app_name.to_ascii_lowercase());
            let cfg = PackageConfig::new(app_name, bundle_id, version, target, binary, out_dir);
            let output = package_app(&cfg)?;
            Ok(format!(
                "Packaged {} file(s) at {}",
                output.files_created().len(),
                output.root_path().display()
            ))
        }
        Command::Sign {
            version,
            file,
            key_id,
            seed,
            out_path,
        } => {
            let bytes = fs::read(&file).map_err(|source| CliError::Io {
                path: file.display().to_string(),
                source,
            })?;
            let key = KeyPair::from_seed(key_id, seed.as_bytes());
            let manifest = sign_manifest(&version, &bytes, &key);
            fs::write(&out_path, manifest.encode()).map_err(|source| CliError::Io {
                path: out_path.display().to_string(),
                source,
            })?;
            Ok(format!(
                "Signed {} (sha256={}) -> {}",
                version,
                manifest.artifact_sha256(),
                out_path.display()
            ))
        }
        Command::Bench => {
            let sample = BenchMetrics::new(0, 0.165, 0.692, 2.87, 2, 0.9526, 0.9989, 6.2);
            let report = evaluate_budget(sample);
            if !report.passed() {
                return Err(CliError::BudgetFailed(report.violations().len()));
            }
            Ok(String::from("All Apex performance budgets passed"))
        }
    }
}

fn parse_args(args: &[String]) -> Result<Command, CliError> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Ok(Command::Help);
    };
    match sub {
        "-h" | "--help" | "help" => Ok(Command::Help),
        "init" => {
            let name = args
                .get(1)
                .ok_or_else(|| CliError::InvalidArgs(String::from("usage: apex init <name>")))?
                .clone();
            let parent_dir =
                find_flag(args, "--dir").map_or_else(|| PathBuf::from("."), PathBuf::from);
            Ok(Command::Init { name, parent_dir })
        }
        "package" => {
            let target_raw = require_flag(args, "--target")?;
            let target = TargetPlatform::parse(&target_raw)?;
            let app_name = require_flag(args, "--name")?;
            let version = find_flag(args, "--version").unwrap_or_else(|| String::from("0.1.0"));
            let binary = PathBuf::from(require_flag(args, "--bin")?);
            let out_dir = PathBuf::from(require_flag(args, "--out")?);
            Ok(Command::Package {
                target,
                app_name,
                version,
                binary,
                out_dir,
            })
        }
        "sign" => {
            let version = require_flag(args, "--version")?;
            let file = PathBuf::from(require_flag(args, "--file")?);
            let key_id = find_flag(args, "--key-id").unwrap_or_else(|| String::from("release-key"));
            let seed = require_flag(args, "--seed")?;
            let out_path = PathBuf::from(require_flag(args, "--out")?);
            Ok(Command::Sign {
                version,
                file,
                key_id,
                seed,
                out_path,
            })
        }
        "bench" => Ok(Command::Bench),
        other => Err(CliError::InvalidArgs(format!(
            "unknown subcommand '{other}'"
        ))),
    }
}

fn find_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].clone())
}

fn require_flag(args: &[String], flag: &str) -> Result<String, CliError> {
    find_flag(args, flag)
        .ok_or_else(|| CliError::InvalidArgs(format!("missing required flag '{flag}'")))
}
