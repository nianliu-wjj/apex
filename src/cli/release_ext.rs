//! Extended release/engineering tooling: RPM `.spec` & Arch `PKGBUILD` generators, macOS
//! notarize/staple command plan, transactional backup-and-rollback updater, candidate-verified
//! hot reloader, catalog doc symbol verifier, and single-source `ToolSpec` (CLI help + MCP schema).

use std::fs;
use std::path::{Path, PathBuf};

/// Additional Linux package descriptor formats complementing `.app`, NSIS, and `.deb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtendedPackageFormat {
    /// Fedora/RHEL RPM `.spec` build descriptor.
    RpmSpec,
    /// Arch Linux `PKGBUILD` recipe.
    ArchPkgbuild,
}

/// Generates a deterministic Linux `rpm` `.spec` or Arch `PKGBUILD` descriptor.
#[must_use]
pub fn generate_extended_package_descriptor(
    format: ExtendedPackageFormat,
    name: &str,
    version: &str,
    summary: &str,
) -> String {
    match format {
        ExtendedPackageFormat::RpmSpec => format!(
            "Name: {name}\nVersion: {version}\nRelease: 1%{{?dist}}\nSummary: {summary}\nLicense: Proprietary\n\n%description\n{summary}\n\n%files\n/usr/bin/{name}\n"
        ),
        ExtendedPackageFormat::ArchPkgbuild => format!(
            "pkgname={name}\npkgver={version}\npkgrel=1\npkgdesc=\"{summary}\"\narch=('x86_64' 'aarch64')\npackage() {{\n  install -Dm755 \"$srcdir/{name}\" \"$pkgdir/usr/bin/{name}\"\n}}\n"
        ),
    }
}

/// Produces the ordered macOS codesign, `notarytool submit --wait`, and `stapler staple` command
/// plan for a distributable `.dmg` or `.app` bundle.
#[must_use]
pub fn macos_notarize_staple_plan(artifact_path: &str, signing_identity: &str) -> Vec<String> {
    vec![
        format!(
            "codesign --force --options runtime --timestamp --sign \"{signing_identity}\" \"{artifact_path}\""
        ),
        format!("xcrun notarytool submit \"{artifact_path}\" --wait"),
        format!("xcrun stapler staple \"{artifact_path}\""),
    ]
}

/// 真实执行 macOS `codesign` → `xcrun notarytool submit --wait` → `xcrun stapler staple` 流程；
/// `dry_run == true` 时仅返回完整命令计划不实际调用外部工具（P1-4）。
///
/// # Errors
/// 当目标产物不存在或任一步外部命令返回非零退出码时返回 [`crate::cli::CliError`]。
pub fn notarize_app(
    app_path: &Path,
    signing_identity: &str,
    apple_id: &str,
    team_id: &str,
    dry_run: bool,
) -> Result<Vec<String>, crate::cli::CliError> {
    let artifact = app_path.display().to_string();
    let plan = vec![
        format!(
            "codesign --force --options runtime --timestamp --sign \"{signing_identity}\" \"{artifact}\""
        ),
        format!(
            "xcrun notarytool submit \"{artifact}\" --apple-id \"{apple_id}\" --team-id \"{team_id}\" --wait"
        ),
        format!("xcrun stapler staple \"{artifact}\""),
    ];
    if dry_run {
        return Ok(plan);
    }
    if !app_path.exists() {
        return Err(crate::cli::CliError::InvalidArgs(format!(
            "notarize target '{}' does not exist",
            app_path.display()
        )));
    }
    let steps: [(&str, Vec<String>); 3] = [
        (
            "codesign",
            vec![
                String::from("--force"),
                String::from("--options"),
                String::from("runtime"),
                String::from("--timestamp"),
                String::from("--sign"),
                signing_identity.to_owned(),
                artifact.clone(),
            ],
        ),
        (
            "xcrun",
            vec![
                String::from("notarytool"),
                String::from("submit"),
                artifact.clone(),
                String::from("--apple-id"),
                apple_id.to_owned(),
                String::from("--team-id"),
                team_id.to_owned(),
                String::from("--wait"),
            ],
        ),
        (
            "xcrun",
            vec![String::from("stapler"), String::from("staple"), artifact],
        ),
    ];
    for (program, args) in steps {
        let status = std::process::Command::new(program)
            .args(&args)
            .status()
            .map_err(|source| crate::cli::CliError::Io {
                path: program.to_owned(),
                source,
            })?;
        if !status.success() {
            return Err(crate::cli::CliError::InvalidArgs(format!(
                "notarize step `{program}` exited with status {status}"
            )));
        }
    }
    Ok(plan)
}

/// Transactional binary updater that creates a backup before applying an update and automatically
/// rolls back to the previous binary if the post-apply health check fails.
#[derive(Debug, Clone)]
pub struct TransactionalUpdater {
    target: PathBuf,
}

impl TransactionalUpdater {
    /// Creates a transactional updater governing `target`.
    #[must_use]
    pub fn new(target: &Path) -> Self {
        Self {
            target: target.to_path_buf(),
        }
    }

    /// Backs up the existing target, atomically writes `new_bytes`, runs `health_check`, and rolls
    /// back to the backup if `health_check` returns `false`.
    ///
    /// # Errors
    /// Returns an error string on I/O failure or failed post-update health verification.
    pub fn apply_with_health_check(
        &self,
        new_bytes: &[u8],
        health_check: impl FnOnce(&[u8]) -> bool,
    ) -> Result<(), String> {
        let backup_path = self.target.with_extension("bak");
        let previous =
            fs::read(&self.target).map_err(|e| format!("failed reading current binary: {e}"))?;
        fs::write(&backup_path, &previous)
            .map_err(|e| format!("failed writing update backup: {e}"))?;
        let tmp_path = self.target.with_extension("update.tmp");
        fs::write(&tmp_path, new_bytes)
            .map_err(|e| format!("failed writing candidate binary: {e}"))?;
        fs::rename(&tmp_path, &self.target)
            .map_err(|e| format!("failed replacing target binary: {e}"))?;

        let installed = fs::read(&self.target).unwrap_or_default();
        if !health_check(&installed) {
            // 启动/健康探针未通过，立即用备份镜像恢复旧版本保证应用可启动。
            let _ = fs::write(&self.target, &previous);
            return Err(String::from(
                "post-update health check failed; rolled back to previous binary",
            ));
        }
        Ok(())
    }
}

/// Candidate-verified hot reloader preserving focus and scroll state across live swaps and
/// rejecting broken builds without replacing the active UI.
#[derive(Debug, Clone)]
pub struct VerifiedDevReloader {
    active_revision: String,
    focus_id: String,
    scroll_y: f32,
}

impl VerifiedDevReloader {
    /// Creates a reloader anchored at `initial_revision` with captured `focus_id` and `scroll_y`.
    #[must_use]
    pub fn new(
        initial_revision: impl Into<String>,
        focus_id: impl Into<String>,
        scroll_y: f32,
    ) -> Self {
        Self {
            active_revision: initial_revision.into(),
            focus_id: focus_id.into(),
            scroll_y,
        }
    }

    /// Attempts to swap to `candidate_revision`; only commits if `candidate_verified` is `true`.
    ///
    /// # Errors
    /// Returns an error when candidate validation fails, leaving active UI and state intact.
    pub fn try_swap(
        &mut self,
        candidate_revision: impl Into<String>,
        candidate_verified: bool,
    ) -> Result<(), String> {
        if !candidate_verified {
            return Err(String::from(
                "candidate build failed verification; keeping active UI",
            ));
        }
        self.active_revision = candidate_revision.into();
        Ok(())
    }

    /// Active loaded build revision.
    #[must_use]
    pub fn active_revision(&self) -> &str {
        &self.active_revision
    }

    /// Preserved focused element identifier.
    #[must_use]
    pub fn focus_id(&self) -> &str {
        &self.focus_id
    }

    /// Preserved viewport scroll offset.
    #[must_use]
    pub const fn scroll_y(&self) -> f32 {
        self.scroll_y
    }
}

/// Verifies that every symbol referenced by generated catalog documentation exists in source code.
#[derive(Debug, Default)]
pub struct DocSymbolVerifier;

impl DocSymbolVerifier {
    /// Returns all `documented_symbols` missing from `source_corpus` (empty = passed).
    #[must_use]
    pub fn verify<'a>(documented_symbols: &[&'a str], source_corpus: &str) -> Vec<&'a str> {
        documented_symbols
            .iter()
            .copied()
            .filter(|sym| !source_corpus.contains(sym))
            .collect()
    }
}

/// Single parameter specification inside a [`ToolSpec`].
#[derive(Debug, Clone)]
pub struct ToolParamSpec {
    name: String,
    json_type: String,
    required: bool,
    description: String,
}

impl ToolParamSpec {
    /// Creates a parameter descriptor shared by CLI help and MCP JSON schema generation.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        json_type: impl Into<String>,
        required: bool,
        description: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            json_type: json_type.into(),
            required,
            description: description.into(),
        }
    }
}

/// Single-source command/tool specification emitting both human CLI `--help` text and MCP JSON
/// tool schema from one definition.
#[derive(Debug, Clone)]
pub struct ToolSpec {
    name: String,
    description: String,
    params: Vec<ToolParamSpec>,
}

impl ToolSpec {
    /// Creates a tool specification.
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            params: Vec::new(),
        }
    }

    /// Appends a parameter specification.
    #[must_use]
    pub fn with_param(mut self, param: ToolParamSpec) -> Self {
        self.params.push(param);
        self
    }

    /// Emits formatted CLI `--help` text.
    #[must_use]
    pub fn to_cli_help(&self) -> String {
        let mut out = format!("apex {} — {}\nOptions:\n", self.name, self.description);
        for p in &self.params {
            let req = if p.required { " (required)" } else { "" };
            out.push_str(&format!(
                "  --{} <{}>  {}{}\n",
                p.name, p.json_type, p.description, req
            ));
        }
        out
    }

    /// Emits an MCP-compatible JSON tool schema descriptor.
    #[must_use]
    pub fn to_mcp_schema_json(&self) -> String {
        let props: Vec<String> = self
            .params
            .iter()
            .map(|p| {
                format!(
                    "\"{}\":{{\"type\":\"{}\",\"description\":\"{}\"}}",
                    p.name, p.json_type, p.description
                )
            })
            .collect();
        let required: Vec<String> = self
            .params
            .iter()
            .filter(|p| p.required)
            .map(|p| format!("\"{}\"", p.name))
            .collect();
        format!(
            "{{\"name\":\"{}\",\"description\":\"{}\",\"inputSchema\":{{\"type\":\"object\",\"properties\":{{{}}},\"required\":[{}]}}}}",
            self.name,
            self.description,
            props.join(","),
            required.join(",")
        )
    }
}
