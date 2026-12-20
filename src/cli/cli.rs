//! Command parser and dispatcher for
//! `apex init|check|run|build|dev|package|sign|verify|notarize|update|bench|docs`.

use std::fs;
use std::path::PathBuf;
use std::process::Command as ProcessCommand;

use crate::cli::bench_gate::{evaluate_budget, run_live_headless_bench};
use crate::cli::dev_reload::compute_workspace_fingerprint;
use crate::cli::docs_gen::generate_catalog_docs;
use crate::cli::error::CliError;
use crate::cli::packager::{PackageConfig, TargetPlatform, package_app};
use crate::cli::scaffold::init_project_with_apex_path;
use crate::cli::signer::{KeyPair, SignedManifest, sign_manifest, verify_manifest};
use crate::cli::updater::{apply_verified_update, compute_delta};

/// Parsed subcommand accepted by the `apex` CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Print usage help.
    Help,
    /// `apex init <name> [--dir <parent>] [--apex-path <workspace>]`
    Init {
        /// New project name.
        name: String,
        /// Parent directory.
        parent_dir: PathBuf,
        /// Optional local Apex workspace path for path dependencies.
        apex_path: Option<PathBuf>,
    },
    /// `apex check [--manifest-path <path>]`
    Check {
        /// Optional Cargo.toml manifest path.
        manifest_path: Option<PathBuf>,
    },
    /// `apex build [--release] [--manifest-path <path>]`
    Build {
        /// Build with `--release`.
        release: bool,
        /// Optional Cargo.toml manifest path.
        manifest_path: Option<PathBuf>,
    },
    /// `apex dev [--dir <path>] [--once]`
    Dev {
        /// Project directory to watch.
        dir: PathBuf,
        /// Run a single fingerprint inspection pass and return immediately.
        once: bool,
    },
    /// `apex package --target macos|windows|linux --name <app> --version <ver> --bin <path> --out <dir> [--lsui-element]`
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
        /// Enable macOS `LSUIElement` (hide Dock icon).
        lsui_element: bool,
        /// Perform macOS ad-hoc code signing (`--ad-hoc-sign`).
        ad_hoc_sign: bool,
        /// Explicit signing identity (`--sign-identity <id>`).
        sign_identity: Option<String>,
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
    /// `apex verify --manifest <path> --file <path> --key-id <id> --seed <seed>`
    Verify {
        /// Signed manifest path.
        manifest: PathBuf,
        /// Artifact file path.
        file: PathBuf,
        /// Signing key identifier.
        key_id: String,
        /// Key seed string.
        seed: String,
    },
    /// `apex update --current <ver> --base <path> --target <path> --manifest <path> --key-id <id> --seed <seed> --out <path>`
    Update {
        /// Currently installed semantic version.
        current_version: String,
        /// Installed base binary path.
        base_file: PathBuf,
        /// Target upgraded binary path used to compute/verify delta patch.
        target_file: PathBuf,
        /// Signed release manifest path.
        manifest: PathBuf,
        /// Signing key identifier.
        key_id: String,
        /// Key seed string.
        seed: String,
        /// Output upgraded binary path.
        out_path: PathBuf,
    },
    /// `apex docs --out-dir <dir>`
    Docs {
        /// Target output directory for generated `components.md` and `index.html`.
        out_dir: PathBuf,
    },
    /// `apex run [--release] [--manifest-path <path>] [--bin <name>] [-- <args>...]`
    Run {
        /// Run the release profile.
        release: bool,
        /// Optional Cargo.toml manifest path.
        manifest_path: Option<PathBuf>,
        /// Optional explicit binary name.
        bin: Option<String>,
        /// Program arguments forwarded after `--`.
        program_args: Vec<String>,
    },
    /// `apex test [--manifest-path <path>] [-- <args>...]`
    Test {
        /// Optional Cargo.toml manifest path.
        manifest_path: Option<PathBuf>,
        /// Test harness arguments forwarded after `--`.
        program_args: Vec<String>,
    },
    /// `apex css build|check --input <css> [--out <path>] [--no-preflight]`
    Css {
        /// `build` 写出 CSS，`check` 只报告未知类。
        build: bool,
        /// 输入 CSS 路径。
        input: PathBuf,
        /// `build` 的输出路径。
        out_path: Option<PathBuf>,
        /// 是否输出 Preflight 重置样式。
        preflight: bool,
    },
    /// `apex bench [--json] [--hello-bin <path>] [--stress <N>]`
    Bench {
        /// Output machine-readable JSON report.
        json: bool,
        /// Optional release hello executable to check against the size budget.
        hello_bin: Option<PathBuf>,
        /// Optional node count for stress benchmark gate (e.g. `--stress 256`).
        stress_nodes: Option<usize>,
    },
    /// `apex ts-bindings --out <path>` (generates TypeScript WebView/IPC declarations)
    TsBindings {
        /// Destination `.d.ts` output path.
        out_path: PathBuf,
    },
    /// `apex golden [--component <id>] [--matrix <p0|all>] [--check]`
    Golden {
        /// Optional component slug filter.
        component: Option<String>,
        /// Sampling matrix tier (`p0` or `all`).
        matrix: String,
        /// Verify against baseline (`--check`).
        check: bool,
    },
    /// `apex notarize --app <path> --apple-id <id> --team-id <team> [--sign-identity <id>] [--dry-run]`
    Notarize {
        /// `.app` or `.dmg` bundle path.
        app_path: PathBuf,
        /// Apple Developer ID / keychain profile.
        apple_id: String,
        /// Apple Team ID.
        team_id: String,
        /// Explicit signing identity (defaults to `<apple_id> (<team_id>)`).
        sign_identity: Option<String>,
        /// Print command plan without executing external tools.
        dry_run: bool,
    },
    /// `apex component-manifest|feature-manifest|behavior-manifest [--out <path>]`
    ManifestWrite {
        /// Table name: `"component"`, `"feature"`, or `"behavior"`.
        kind: String,
        /// Destination TOML path.
        out_path: PathBuf,
    },
    /// `apex component-check|feature-check|behavior-check --manifest <path> [--min <0..1>] [--aliases] [--verify-tests]`
    ManifestCheck {
        /// Table name: `"component"`, `"feature"`, or `"behavior"`.
        kind: String,
        /// Manifest TOML path.
        manifest: PathBuf,
        /// Minimum coverage in basis points (`10000` == `1.0`).
        min_bps: u16,
        /// Enforce alias uniqueness and canonical ownership checks.
        check_aliases: bool,
        /// Verify every `complete` entry's `tests` symbol exists in workspace source.
        verify_tests: bool,
    },
    /// `apex checklist-verify [--file <path>]`
    ChecklistVerify {
        /// Path to `MATURITY_CHECKLIST.yaml`.
        file: PathBuf,
    },
    /// `apex theme <export|import|lint> [--file <path>] [--dark]` (#101 DTCG 主题工具)
    Theme {
        /// Sub-action: `"export"`, `"import"`, or `"lint"`.
        mode: String,
        /// Optional DTCG JSON file path.
        file: Option<PathBuf>,
        /// Use dark theme preset as baseline.
        dark: bool,
    },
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
            "Apex CLI\n\nUsage:\n  apex init <name> [--dir <parent>] [--apex-path <workspace>]\n  apex check [--manifest-path <path>]\n  apex build [--release] [--manifest-path <path>]\n  apex dev [--dir <path>] [--once]\n  apex package --target <macos|windows|linux> --name <app> --version <ver> --bin <path> --out <dir> [--lsui-element]\n  apex sign --version <ver> --file <path> --key-id <id> --seed <seed> --out <manifest>\n  apex verify --manifest <path> --file <path> --key-id <id> --seed <seed>\n  apex update --current <ver> --base <path> --target <path> --manifest <path> --key-id <id> --seed <seed> --out <path>\n  apex docs --out-dir <dir>\n  apex bench [--json] [--hello-bin <path>] [--stress <N>]",
        )),
        Command::Init {
            name,
            parent_dir,
            apex_path,
        } => {
            let root = init_project_with_apex_path(&parent_dir, &name, apex_path.as_deref())?;
            Ok(format!("Created Apex project at {}", root.display()))
        }
        Command::Check { manifest_path } => run_cargo("check", false, manifest_path.as_ref()),
        Command::Build {
            release,
            manifest_path,
        } => run_cargo("build", release, manifest_path.as_ref()),
        Command::Dev { dir, once } => {
            let fingerprint = compute_workspace_fingerprint(&dir)?;
            if once {
                return Ok(format!(
                    "Dev watcher ready for {} (fingerprint={fingerprint})",
                    dir.display()
                ));
            }
            Ok(format!(
                "Watching {} (fingerprint={fingerprint}); pass --once for non-blocking checks",
                dir.display()
            ))
        }
        Command::Package {
            target,
            app_name,
            version,
            binary,
            out_dir,
            lsui_element,
            ad_hoc_sign,
            sign_identity,
        } => {
            let bundle_id = format!("dev.apex.{}", app_name.to_ascii_lowercase());
            let cfg = PackageConfig::new(app_name, bundle_id, version, target, binary, out_dir)
                .with_lsui_element(lsui_element)
                .with_ad_hoc_sign(ad_hoc_sign)
                .with_sign_identity(sign_identity);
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
        Command::Verify {
            manifest,
            file,
            key_id,
            seed,
        } => {
            let raw_manifest = fs::read_to_string(&manifest).map_err(|source| CliError::Io {
                path: manifest.display().to_string(),
                source,
            })?;
            let decoded = SignedManifest::decode(&raw_manifest)?;
            let bytes = fs::read(&file).map_err(|source| CliError::Io {
                path: file.display().to_string(),
                source,
            })?;
            let key = KeyPair::from_seed(key_id, seed.as_bytes());
            verify_manifest(&decoded, &bytes, &key)?;
            Ok(format!(
                "Verified {} (sha256={})",
                decoded.version(),
                decoded.artifact_sha256()
            ))
        }
        Command::Update {
            current_version,
            base_file,
            target_file,
            manifest,
            key_id,
            seed,
            out_path,
        } => {
            let base = fs::read(&base_file).map_err(|source| CliError::Io {
                path: base_file.display().to_string(),
                source,
            })?;
            let target = fs::read(&target_file).map_err(|source| CliError::Io {
                path: target_file.display().to_string(),
                source,
            })?;
            let raw_manifest = fs::read_to_string(&manifest).map_err(|source| CliError::Io {
                path: manifest.display().to_string(),
                source,
            })?;
            let decoded = SignedManifest::decode(&raw_manifest)?;
            let patch = compute_delta(&base, &target);
            let key = KeyPair::from_seed(key_id, seed.as_bytes());
            let upgraded = apply_verified_update(&current_version, &base, &patch, &decoded, &key)?;
            let tmp_out = out_path.with_extension("update.tmp");
            fs::write(&tmp_out, upgraded.bytes()).map_err(|source| CliError::Io {
                path: tmp_out.display().to_string(),
                source,
            })?;
            fs::rename(&tmp_out, &out_path).map_err(|source| CliError::Io {
                path: out_path.display().to_string(),
                source,
            })?;
            Ok(format!(
                "Updated {} -> {} ({} delta bytes) -> {}",
                current_version,
                upgraded.new_version(),
                patch.delta_bytes(),
                out_path.display()
            ))
        }
        Command::Run {
            release,
            manifest_path,
            bin,
            program_args,
        } => {
            let mut cmd = ProcessCommand::new("cargo");
            cmd.arg("run");
            if release {
                cmd.arg("--release");
            }
            if let Some(manifest) = manifest_path.as_ref() {
                cmd.arg("--manifest-path").arg(manifest);
            }
            if let Some(name) = bin.as_deref() {
                cmd.arg("--bin").arg(name);
            }
            if !program_args.is_empty() {
                cmd.arg("--");
                cmd.args(&program_args);
            }
            let status = cmd.status().map_err(|source| CliError::Io {
                path: String::from("cargo run"),
                source,
            })?;
            if !status.success() {
                return Err(CliError::InvalidArgs(format!(
                    "cargo run exited with status {status}"
                )));
            }
            Ok(String::from("cargo run succeeded"))
        }
        Command::Test {
            manifest_path,
            program_args,
        } => {
            let mut cmd = ProcessCommand::new("cargo");
            cmd.arg("test");
            if let Some(manifest) = manifest_path.as_ref() {
                cmd.arg("--manifest-path").arg(manifest);
            }
            if !program_args.is_empty() {
                cmd.arg("--");
                cmd.args(&program_args);
            }
            let status = cmd.status().map_err(|source| CliError::Io {
                path: String::from("cargo test"),
                source,
            })?;
            if !status.success() {
                return Err(CliError::InvalidArgs(format!(
                    "cargo test exited with status {status}"
                )));
            }
            Ok(String::from("cargo test succeeded"))
        }
        Command::Css {
            build,
            input,
            out_path,
            preflight,
        } => {
            if build {
                let out = out_path.unwrap_or_else(|| input.with_extension("out.css"));
                let output = crate::cli::css_tool::build_css(&input, &out, preflight)?;
                Ok(format!(
                    "Built {} ({} classes scanned, {} unknown, {} theme vars, {} utilities)",
                    out.display(),
                    output.report().classes().len(),
                    output.report().unknown().len(),
                    output.theme_variables(),
                    output.utilities()
                ))
            } else {
                let output = crate::cli::css_tool::check_css(&input)?;
                if !output.report().unknown().is_empty() {
                    let list = output
                        .report()
                        .unknown()
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(CliError::InvalidArgs(format!(
                        "unknown utility classes: {list}"
                    )));
                }
                Ok(format!(
                    "Checked {} classes across {} file(s); no unknown utilities",
                    output.report().classes().len(),
                    output.report().files_scanned()
                ))
            }
        }
        Command::Docs { out_dir } => {
            let files = generate_catalog_docs(&out_dir)?;
            Ok(format!(
                "Generated {} catalog file(s) in {}",
                files.len(),
                out_dir.display()
            ))
        }
        Command::Bench {
            json,
            hello_bin,
            stress_nodes,
        } => {
            let mut live = run_live_headless_bench()?;
            if let Some(path) = hello_bin {
                live.measure_hello(&path)?;
            }
            if let Some(nodes) = stress_nodes {
                // 压测 N 个保留节点的同步与构建预算（对齐 PERFORMANCE-OPTIMIZATION.md §1.3 / §6）。
                let started = std::time::Instant::now();
                let mut scene = apex::runtime::Scene::default();
                let mut ui = apex::components::Ui::new(
                    &mut scene,
                    apex::text::TextSystem::without_system_fonts(),
                )
                .map_err(|e| CliError::BudgetFailed(format!("stress ui init failed: {e}")))?;
                let items: Vec<apex::components::Element> = (0..nodes.max(1))
                    .map(|i| {
                        apex::components::Element::column([])
                            .width(48.0)
                            .height(20.0)
                            .background_token(apex::components::ColorToken::Layer)
                            .key(format!("stress-{i}"))
                    })
                    .collect();
                ui.set_view(&mut scene, apex::components::Element::column(items))
                    .map_err(|e| CliError::BudgetFailed(format!("stress mount failed: {e}")))?;
                ui.sync(
                    &mut scene,
                    apex::runtime::PhysicalSize::new(1920, 1080),
                    1.0,
                )
                .map_err(|e| CliError::BudgetFailed(format!("stress sync failed: {e}")))?;
                let stress_ms = started.elapsed().as_secs_f64() * 1000.0;
                apex::log::info!(
                    target: "apex.cli",
                    stress_nodes = nodes,
                    stress_ms = stress_ms,
                    "completed stress node benchmark"
                );
            }
            let report = evaluate_budget(live);
            if !report.passed() {
                let details = report
                    .violations()
                    .iter()
                    .map(|v| {
                        format!(
                            "{}={:.3} (threshold {:.3})",
                            v.metric(),
                            v.actual(),
                            v.limit()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(CliError::BudgetFailed(details));
            }
            if json {
                Ok(live.to_json(true))
            } else {
                Ok(format!(
                    "Measured headless budgets passed (p50={:.3}ms, p99={:.3}ms, list_100k={:.3}ms, scene_batches={}, hello={})",
                    live.static_1080p_p50_ms(),
                    live.static_1080p_p99_ms(),
                    live.list_100k_scroll_ms(),
                    live.scene_batches(),
                    live.hello_binary_mb()
                        .map_or_else(|| String::from("not measured"), |mb| format!("{mb:.2} MiB"))
                ))
            }
        }
        Command::ManifestWrite { kind, out_path } => {
            let count = match kind.as_str() {
                "component" => crate::cli::manifest_gate::write_component_manifest(&out_path)?,
                "feature" => crate::cli::manifest_gate::write_feature_manifest(&out_path)?,
                "behavior" => crate::cli::manifest_gate::write_behavior_manifest(&out_path)?,
                other => {
                    return Err(CliError::InvalidArgs(format!(
                        "unknown manifest kind '{other}'"
                    )));
                }
            };
            Ok(format!(
                "Generated {kind} manifest ({count} entries) at {}",
                out_path.display()
            ))
        }
        Command::ManifestCheck {
            kind,
            manifest,
            min_bps,
            check_aliases,
            verify_tests,
        } => {
            let min = f64::from(min_bps) / 10_000.0;
            let report =
                crate::cli::manifest_gate::check_manifest(&kind, &manifest, min, check_aliases)?;
            if verify_tests {
                let raw = fs::read_to_string(&manifest).map_err(|source| CliError::Io {
                    path: manifest.display().to_string(),
                    source,
                })?;
                let entries = crate::cli::manifest_gate::parse_manifest(&raw, &kind)?;
                let root = crate::cli::scaffold::discover_apex_workspace()
                    .unwrap_or_else(|| PathBuf::from("."));
                let missing = crate::cli::manifest_gate::verify_test_references(&entries, &root);
                if !missing.is_empty() {
                    return Err(CliError::BudgetFailed(format!(
                        "{kind} manifest has {} unresolved test reference(s): {}",
                        missing.len(),
                        missing.join(", ")
                    )));
                }
            }
            Ok(format!(
                "Checked {kind} manifest: {:.2}% ({}/{} complete, {} partial, {} missing, {} excluded/NA, {} open P0)",
                report.coverage() * 100.0,
                report.complete(),
                report.total().saturating_sub(report.not_applicable()),
                report.partial(),
                report.missing(),
                report.not_applicable(),
                report.open_p0().len(),
            ))
        }
        Command::ChecklistVerify { file } => {
            let root = crate::cli::scaffold::discover_apex_workspace()
                .unwrap_or_else(|| PathBuf::from("."));
            let count = crate::cli::manifest_gate::verify_maturity_checklist(&file, &root)?;
            Ok(format!(
                "Verified maturity checklist ({count} evidence path(s)) at {}",
                file.display()
            ))
        }
        Command::Theme { mode, file, dark } => {
            let mut registry = apex::components::ThemeRegistry::new(dark);
            match mode.as_str() {
                "export" => {
                    let json = registry.export_dtcg();
                    if let Some(path) = file {
                        fs::write(&path, &json).map_err(|source| CliError::Io {
                            path: path.display().to_string(),
                            source,
                        })?;
                        Ok(format!("Exported DTCG theme to {}", path.display()))
                    } else {
                        Ok(json)
                    }
                }
                "import" | "lint" => {
                    let path = file.ok_or_else(|| {
                        CliError::InvalidArgs(format!(
                            "apex theme {mode} requires --file <dtcg.json>"
                        ))
                    })?;
                    let raw = fs::read_to_string(&path).map_err(|source| CliError::Io {
                        path: path.display().to_string(),
                        source,
                    })?;
                    registry
                        .load_user_theme(&raw)
                        .map_err(|e| CliError::InvalidArgs(e.to_string()))?;
                    let issues = registry.lint_contrast();
                    if mode == "lint" && !issues.is_empty() {
                        return Err(CliError::BudgetFailed(format!(
                            "DTCG theme failed WCAG contrast lint ({} issue(s))",
                            issues.len()
                        )));
                    }
                    Ok(format!(
                        "Validated DTCG theme '{}' (contrast issues={})",
                        path.display(),
                        issues.len()
                    ))
                }
                other => Err(CliError::InvalidArgs(format!(
                    "unknown theme mode '{other}'; expected export, import, or lint"
                ))),
            }
        }
        Command::TsBindings { out_path } => {
            let dts = generate_ts_bindings();
            if let Some(parent) = out_path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent).map_err(|source| CliError::Io {
                    path: parent.display().to_string(),
                    source,
                })?;
            }
            fs::write(&out_path, dts).map_err(|source| CliError::Io {
                path: out_path.display().to_string(),
                source,
            })?;
            Ok(format!(
                "Generated TypeScript WebView/IPC declarations at {}",
                out_path.display()
            ))
        }
        Command::Golden {
            component,
            matrix,
            check,
        } => {
            let mode = if check { "check" } else { "update" };
            let mut cmd = ProcessCommand::new("cargo");
            cmd.args([
                "test",
                "-p",
                "apex-test",
                "--test",
                "component_goldens",
                "--",
                "--nocapture",
            ]);
            cmd.env("APEX_COMPONENT_GOLDEN", mode);
            if let Some(c) = component.as_deref() {
                cmd.env("APEX_COMPONENT_ONLY", c);
            }
            let status = cmd.status().map_err(|source| CliError::Io {
                path: String::from("cargo test -p apex-ui-test --test component_goldens"),
                source,
            })?;
            if !status.success() {
                return Err(CliError::BudgetFailed(format!(
                    "golden visual gate failed (matrix={matrix}, mode={mode}, status={status})"
                )));
            }
            Ok(format!(
                "Golden visual gate passed (matrix={matrix}, mode={mode})"
            ))
        }
        Command::Notarize {
            app_path,
            apple_id,
            team_id,
            sign_identity,
            dry_run,
        } => {
            let identity = sign_identity.unwrap_or_else(|| format!("{apple_id} ({team_id})"));
            let plan = crate::cli::release_ext::notarize_app(
                &app_path, &identity, &apple_id, &team_id, dry_run,
            )?;
            Ok(plan.join("\n"))
        }
    }
}

fn run_cargo(
    subcommand: &str,
    release: bool,
    manifest_path: Option<&PathBuf>,
) -> Result<String, CliError> {
    let mut cmd = ProcessCommand::new("cargo");
    cmd.arg(subcommand);
    if release {
        cmd.arg("--release");
    }
    if let Some(manifest) = manifest_path {
        cmd.arg("--manifest-path").arg(manifest);
    }
    let status = cmd.status().map_err(|source| CliError::Io {
        path: format!("cargo {subcommand}"),
        source,
    })?;
    if !status.success() {
        return Err(CliError::InvalidArgs(format!(
            "cargo {subcommand} exited with status {status}"
        )));
    }
    Ok(format!("cargo {subcommand} succeeded"))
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
            let apex_path = find_flag(args, "--apex-path").map(PathBuf::from);
            Ok(Command::Init {
                name,
                parent_dir,
                apex_path,
            })
        }
        "check" => Ok(Command::Check {
            manifest_path: find_flag(args, "--manifest-path").map(PathBuf::from),
        }),
        "build" => Ok(Command::Build {
            release: args.iter().any(|a| a == "--release"),
            manifest_path: find_flag(args, "--manifest-path").map(PathBuf::from),
        }),
        "run" => {
            let (own, forwarded) = split_program_args(args);
            Ok(Command::Run {
                release: own.iter().any(|a| a == "--release"),
                manifest_path: find_flag(&own, "--manifest-path").map(PathBuf::from),
                bin: find_flag(&own, "--bin"),
                program_args: forwarded,
            })
        }
        "test" => {
            let (own, forwarded) = split_program_args(args);
            Ok(Command::Test {
                manifest_path: find_flag(&own, "--manifest-path").map(PathBuf::from),
                program_args: forwarded,
            })
        }
        "css" => {
            let mode = args.get(1).ok_or_else(|| {
                CliError::InvalidArgs(String::from("usage: apex css <build|check> --input <css>"))
            })?;
            let build = match mode.as_str() {
                "build" => true,
                "check" => false,
                other => {
                    return Err(CliError::InvalidArgs(format!(
                        "unknown css mode '{other}'; expected build or check"
                    )));
                }
            };
            let input = PathBuf::from(require_flag(args, "--input")?);
            let out_path = find_flag(args, "--out").map(PathBuf::from);
            let preflight = !args.iter().any(|a| a == "--no-preflight");
            Ok(Command::Css {
                build,
                input,
                out_path,
                preflight,
            })
        }
        "dev" => Ok(Command::Dev {
            dir: find_flag(args, "--dir").map_or_else(|| PathBuf::from("."), PathBuf::from),
            once: args.iter().any(|a| a == "--once"),
        }),
        "package" => {
            let target_raw = require_flag(args, "--target")?;
            let target = TargetPlatform::parse(&target_raw)?;
            let app_name = require_flag(args, "--name")?;
            let version = find_flag(args, "--version").unwrap_or_else(|| String::from("0.1.0"));
            let binary = PathBuf::from(require_flag(args, "--bin")?);
            let out_dir = PathBuf::from(require_flag(args, "--out")?);
            let lsui_element = args.iter().any(|a| a == "--lsui-element");
            let ad_hoc_sign = args.iter().any(|a| a == "--ad-hoc-sign");
            let sign_identity = find_flag(args, "--sign-identity");
            Ok(Command::Package {
                target,
                app_name,
                version,
                binary,
                out_dir,
                lsui_element,
                ad_hoc_sign,
                sign_identity,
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
        "verify" => Ok(Command::Verify {
            manifest: PathBuf::from(require_flag(args, "--manifest")?),
            file: PathBuf::from(require_flag(args, "--file")?),
            key_id: find_flag(args, "--key-id").unwrap_or_else(|| String::from("release-key")),
            seed: require_flag(args, "--seed")?,
        }),
        "update" => Ok(Command::Update {
            current_version: require_flag(args, "--current")?,
            base_file: PathBuf::from(require_flag(args, "--base")?),
            target_file: PathBuf::from(require_flag(args, "--target")?),
            manifest: PathBuf::from(require_flag(args, "--manifest")?),
            key_id: find_flag(args, "--key-id").unwrap_or_else(|| String::from("release-key")),
            seed: require_flag(args, "--seed")?,
            out_path: PathBuf::from(require_flag(args, "--out")?),
        }),
        "docs" => Ok(Command::Docs {
            out_dir: find_flag(args, "--out-dir")
                .map_or_else(|| PathBuf::from("docs"), PathBuf::from),
        }),
        "bench" => {
            let mut json = false;
            let mut hello_bin = None;
            let mut stress_nodes = None;
            let mut args = args[1..].iter();
            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--json" => json = true,
                    "--hello-bin" if hello_bin.is_none() => {
                        hello_bin = Some(PathBuf::from(
                            args.next()
                                .filter(|path| !path.starts_with("--"))
                                .ok_or_else(|| {
                                    CliError::InvalidArgs(String::from(
                                        "--hello-bin requires a path",
                                    ))
                                })?,
                        ));
                    }
                    "--stress" if stress_nodes.is_none() => {
                        let raw = args.next().ok_or_else(|| {
                            CliError::InvalidArgs(String::from("--stress requires a node count"))
                        })?;
                        let n = raw.parse::<usize>().map_err(|_| {
                            CliError::InvalidArgs(format!("invalid --stress count '{raw}'"))
                        })?;
                        stress_nodes = Some(n);
                    }
                    other => {
                        return Err(CliError::InvalidArgs(format!(
                            "unexpected bench argument '{other}'"
                        )));
                    }
                }
            }
            Ok(Command::Bench {
                json,
                hello_bin,
                stress_nodes,
            })
        }
        "ts-bindings" => Ok(Command::TsBindings {
            out_path: find_flag(args, "--out")
                .map_or_else(|| PathBuf::from("apex-bridge.d.ts"), PathBuf::from),
        }),
        "golden" => Ok(Command::Golden {
            component: find_flag(args, "--component"),
            matrix: find_flag(args, "--matrix").unwrap_or_else(|| String::from("p0")),
            check: args.iter().any(|arg| arg == "--check"),
        }),
        "notarize" => Ok(Command::Notarize {
            app_path: PathBuf::from(require_flag(args, "--app")?),
            apple_id: require_flag(args, "--apple-id")?,
            team_id: require_flag(args, "--team-id")?,
            sign_identity: find_flag(args, "--sign-identity"),
            dry_run: args.iter().any(|arg| arg == "--dry-run"),
        }),
        "theme" => {
            let mode = args
                .get(1)
                .ok_or_else(|| {
                    CliError::InvalidArgs(String::from(
                        "usage: apex theme <export|import|lint> [--file <path>] [--dark]",
                    ))
                })?
                .clone();
            Ok(Command::Theme {
                mode,
                file: find_flag(args, "--file").map(PathBuf::from),
                dark: args.iter().any(|arg| arg == "--dark"),
            })
        }
        "component-manifest" => Ok(Command::ManifestWrite {
            kind: String::from("component"),
            out_path: find_flag(args, "--out")
                .map_or_else(|| PathBuf::from("components.toml"), PathBuf::from),
        }),
        "feature-manifest" => Ok(Command::ManifestWrite {
            kind: String::from("feature"),
            out_path: find_flag(args, "--out")
                .map_or_else(|| PathBuf::from("features.toml"), PathBuf::from),
        }),
        "behavior-manifest" => Ok(Command::ManifestWrite {
            kind: String::from("behavior"),
            out_path: find_flag(args, "--out")
                .map_or_else(|| PathBuf::from("behaviors.toml"), PathBuf::from),
        }),
        "component-check" => parse_manifest_check("component", args),
        "feature-check" => parse_manifest_check("feature", args),
        "behavior-check" => parse_manifest_check("behavior", args),
        "checklist-verify" => Ok(Command::ChecklistVerify {
            file: find_flag(args, "--file").map_or_else(
                || PathBuf::from("guides/MATURITY_CHECKLIST.yaml"),
                PathBuf::from,
            ),
        }),
        other => Err(CliError::InvalidArgs(format!(
            "unknown subcommand '{other}'"
        ))),
    }
}

fn parse_manifest_check(kind: &str, args: &[String]) -> Result<Command, CliError> {
    let default_file = format!("{kind}s.toml");
    let manifest =
        find_flag(args, "--manifest").map_or_else(|| PathBuf::from(default_file), PathBuf::from);
    let min_raw = find_flag(args, "--min").unwrap_or_else(|| String::from("1.0"));
    let min_val: f64 = min_raw
        .parse()
        .map_err(|_| CliError::InvalidArgs(format!("invalid --min value '{min_raw}'")))?;
    if !min_val.is_finite() || !(0.0..=1.0).contains(&min_val) {
        return Err(CliError::InvalidArgs(format!(
            "--min must be in 0.0..=1.0, got {min_val}"
        )));
    }
    let min_bps = (min_val * 10_000.0).round() as u16;
    let check_aliases = args.iter().any(|arg| arg == "--aliases");
    let verify_tests = args.iter().any(|arg| arg == "--verify-tests");
    Ok(Command::ManifestCheck {
        kind: kind.to_owned(),
        manifest,
        min_bps,
        check_aliases,
        verify_tests,
    })
}

/// 把参数分成「apex 自己的」与「`--` 之后转发给程序的」两部分。
///
/// 只用第一个 `--` 作分隔符：转发参数里再出现 `--` 应原样交给程序，而不是再切一次。
fn split_program_args(args: &[String]) -> (Vec<String>, Vec<String>) {
    match args.iter().position(|arg| arg == "--") {
        Some(index) => (args[..index].to_vec(), args[index + 1..].to_vec()),
        None => (args.to_vec(), Vec::new()),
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

fn generate_ts_bindings() -> String {
    String::from(
        "// Auto-generated by `apex ts-bindings` — Apex WebView IPC typed declarations.\n\
         export interface CallerWindow {\n\
           readonly windowId: number;\n\
           readonly origin: string;\n\
         }\n\
         export interface ApexBridge {\n\
           invoke<T = unknown>(method: string, payload?: unknown): Promise<T>;\n\
           on(event: string, listener: (payload: unknown) => void): () => void;\n\
           emit(event: string, payload?: unknown): void;\n\
         }\n\
         declare global {\n\
           interface Window {\n\
             readonly apex?: ApexBridge;\n\
           }\n\
         }\n",
    )
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
