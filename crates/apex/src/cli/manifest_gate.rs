//! 组件、功能/服务与行为三清单（`components.toml` / `features.toml` / `behaviors.toml`）
//! 的生成与覆盖率门禁校验（见 `docs/apex-optimization-requirements.md` §6.5 / §6.7.4 / §6.9.1 / §9.7）。
//!
//! 本模块坚持纯 Rust 零额外依赖实现：只读解析 TOML 数组表（`[[component]]` / `[[feature]]`
//! / `[[behavior]]`），不执行任何外部脚本，符合 §8.2 安全设计原则。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::cli::error::CliError;

/// 清单项完成状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestStatus {
    /// 实现、行为与测试证据齐全。
    Complete,
    /// 已有部分实现或骨架，但尚未补齐完整交互/无障碍/验收证据。
    Partial,
    /// 尚无公开实现。
    Missing,
    /// 经冻结决策批准的唯一不适用项（如 A6 授权的 `qml-bridge`），不计入有效分母。
    NotApplicable,
    /// 可选插件或生态扩展（由插件 SDK 承载，不计入核心 Tier-1 分母）。
    Optional,
    /// 受控排期路线项（如 A1 桌面优先下的 Tier-3 移动宿主）。
    Roadmap,
}

impl ManifestStatus {
    /// 序列化为 TOML 字段值。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Missing => "missing",
            Self::NotApplicable => "not_applicable",
            Self::Optional => "optional",
            Self::Roadmap => "roadmap",
        }
    }

    /// 从 TOML 字符串解析状态。
    fn parse(raw: &str) -> Result<Self, CliError> {
        match raw.trim() {
            "complete" => Ok(Self::Complete),
            "partial" => Ok(Self::Partial),
            "missing" => Ok(Self::Missing),
            "not_applicable" | "na" | "n/a" => Ok(Self::NotApplicable),
            "optional" => Ok(Self::Optional),
            "roadmap" => Ok(Self::Roadmap),
            other => Err(CliError::InvalidArgs(format!(
                "invalid manifest status `{other}`"
            ))),
        }
    }
}

/// 清单项优先级。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestPriority {
    /// 阻塞发布的核心项。
    P0,
    /// 重要项。
    P1,
    /// 增强项。
    P2,
}

impl ManifestPriority {
    /// 序列化为 TOML 字段值。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::P0 => "p0",
            Self::P1 => "p1",
            Self::P2 => "p2",
        }
    }

    /// 从 TOML 字符串解析优先级。
    fn parse(raw: &str) -> Result<Self, CliError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "p0" => Ok(Self::P0),
            "p1" => Ok(Self::P1),
            "p2" => Ok(Self::P2),
            other => Err(CliError::InvalidArgs(format!(
                "invalid manifest priority `{other}`"
            ))),
        }
    }
}

/// 统一清单条目（同时承载 `[[component]]`、`[[feature]]` 与 `[[behavior]]`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestEntry {
    id: String,
    aliases: Vec<String>,
    sources: Vec<String>,
    status: ManifestStatus,
    priority: ManifestPriority,
    not_applicable: bool,
    tests: Vec<String>,
    component: Option<String>,
    kind: Option<String>,
    platforms: Vec<String>,
}

impl ManifestEntry {
    /// 规范化唯一标识（kebab-case 或点分路径）。
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 别名列表。
    #[must_use]
    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    /// 来源框架列表。
    #[must_use]
    pub fn sources(&self) -> &[String] {
        &self.sources
    }

    /// 当前完成状态。
    #[must_use]
    pub const fn status(&self) -> ManifestStatus {
        self.status
    }

    /// 优先级。
    #[must_use]
    pub const fn priority(&self) -> ManifestPriority {
        self.priority
    }

    /// 是否登记为不适用。
    #[must_use]
    pub const fn not_applicable(&self) -> bool {
        self.not_applicable
    }

    /// 关联的 Rust 测试路径。
    #[must_use]
    pub fn tests(&self) -> &[String] {
        &self.tests
    }

    /// 行为清单所属组件。
    #[must_use]
    pub fn component(&self) -> Option<&str> {
        self.component.as_deref()
    }

    /// 行为类别。
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// 适用平台列表。
    #[must_use]
    pub fn platforms(&self) -> &[String] {
        &self.platforms
    }
}

/// 清单覆盖率统计报告。
#[derive(Debug, Clone, PartialEq)]
pub struct CoverageReport {
    total: usize,
    complete: usize,
    partial: usize,
    missing: usize,
    not_applicable: usize,
    open_p0: Vec<String>,
    alias_issues: Vec<String>,
    coverage: f64,
}

impl CoverageReport {
    /// 总条目数（含 N/A）。
    #[must_use]
    pub const fn total(&self) -> usize {
        self.total
    }

    /// 完成条目数。
    #[must_use]
    pub const fn complete(&self) -> usize {
        self.complete
    }

    /// 部分完成条目数。
    #[must_use]
    pub const fn partial(&self) -> usize {
        self.partial
    }

    /// 缺失条目数。
    #[must_use]
    pub const fn missing(&self) -> usize {
        self.missing
    }

    /// 登记为 N/A 的条目数。
    #[must_use]
    pub const fn not_applicable(&self) -> usize {
        self.not_applicable
    }

    /// 未完成的 P0 条目 ID 列表。
    #[must_use]
    pub fn open_p0(&self) -> &[String] {
        &self.open_p0
    }

    /// 别名冲突或重复 canonical ID 诊断信息。
    #[must_use]
    pub fn alias_issues(&self) -> &[String] {
        &self.alias_issues
    }

    /// 有效覆盖率：`complete / (total - not_applicable)`。
    #[must_use]
    pub const fn coverage(&self) -> f64 {
        self.coverage
    }

    /// 判定是否满足最低覆盖率与可选别名门禁。
    #[must_use]
    pub fn passed(&self, min_coverage: f64, require_clean_aliases: bool) -> bool {
        let coverage_ok = self.coverage + 1e-9 >= min_coverage;
        let p0_ok = min_coverage < 1.0 || self.open_p0.is_empty();
        let alias_ok = !require_clean_aliases || self.alias_issues.is_empty();
        coverage_ok && p0_ok && alias_ok
    }
}

/// 生成初版 `components.toml` 并写入 `out_path`。
///
/// 清单来源于 `docs/apex-optimization-requirements.md` §6.8.2 与 §6.9.1：
/// 已验证有真实上屏/测试的项标记为 `complete`，其余诚实标为 `partial` 或 `missing`。
///
/// # Errors
/// 写入文件失败时返回 [`CliError::Io`]。
pub fn write_component_manifest(out_path: &Path) -> Result<usize, CliError> {
    apex::log::info!(target: "apex.cli", path = %out_path.display(), "generating component manifest");
    let entries = baseline_components();
    let encoded = encode_manifest("component", &entries);
    write_file(out_path, &encoded)?;
    Ok(entries.len())
}

/// 生成初版 `features.toml` 并写入 `out_path`。
///
/// # Errors
/// 写入文件失败时返回 [`CliError::Io`]。
pub fn write_feature_manifest(out_path: &Path) -> Result<usize, CliError> {
    apex::log::info!(target: "apex.cli", path = %out_path.display(), "generating feature manifest");
    let entries = baseline_features();
    let encoded = encode_manifest("feature", &entries);
    write_file(out_path, &encoded)?;
    Ok(entries.len())
}

/// 生成初版 `behaviors.toml` 并写入 `out_path`。
///
/// # Errors
/// 写入文件失败时返回 [`CliError::Io`]。
pub fn write_behavior_manifest(out_path: &Path) -> Result<usize, CliError> {
    apex::log::info!(target: "apex.cli", path = %out_path.display(), "generating behavior manifest");
    let entries = baseline_behaviors();
    let encoded = encode_manifest("behavior", &entries);
    write_file(out_path, &encoded)?;
    Ok(entries.len())
}

/// 解析并校验指定类型的 manifest 文件。
///
/// # Errors
/// 文件读取失败、TOML 语法非法或门禁未达到 `min_coverage` 时返回 [`CliError`]。
pub fn check_manifest(
    table_name: &str,
    path: &Path,
    min_coverage: f64,
    check_aliases: bool,
) -> Result<CoverageReport, CliError> {
    apex::log::info!(
        target: "apex.cli",
        table = table_name,
        path = %path.display(),
        min_coverage = min_coverage,
        check_aliases = check_aliases,
        "checking coverage manifest"
    );
    if !min_coverage.is_finite() || !(0.0..=1.0).contains(&min_coverage) {
        return Err(CliError::InvalidArgs(format!(
            "--min must be within 0.0..=1.0, got {min_coverage}"
        )));
    }
    let raw = fs::read_to_string(path).map_err(|source| CliError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let entries = parse_manifest(&raw, table_name)?;
    let report = summarize(&entries);
    if !report.passed(min_coverage, check_aliases) {
        apex::log::warn!(
            target: "apex.cli",
            table = table_name,
            coverage = report.coverage,
            open_p0 = report.open_p0.len(),
            alias_issues = report.alias_issues.len(),
            "manifest coverage gate failed"
        );
        return Err(CliError::BudgetFailed(format!(
            "{table_name} coverage {:.2}% < {:.2}% (complete={}, partial={}, missing={}, na={}, open_p0={}, alias_issues={})",
            report.coverage * 100.0,
            min_coverage * 100.0,
            report.complete,
            report.partial,
            report.missing,
            report.not_applicable,
            report.open_p0.len(),
            report.alias_issues.len(),
        )));
    }
    Ok(report)
}

/// 统计清单条目并执行别名唯一性与规范归属检查。
#[must_use]
pub fn summarize(entries: &[ManifestEntry]) -> CoverageReport {
    let mut complete = 0usize;
    let mut partial = 0usize;
    let mut missing = 0usize;
    let mut not_applicable = 0usize;
    let mut open_p0 = Vec::new();
    let mut alias_issues = Vec::new();

    let mut seen_ids = BTreeSet::new();
    let mut alias_owner: BTreeMap<String, String> = BTreeMap::new();

    for entry in entries {
        if !seen_ids.insert(entry.id.clone()) {
            alias_issues.push(format!("duplicate canonical id `{}`", entry.id));
        }
        for alias in &entry.aliases {
            if alias == &entry.id {
                alias_issues.push(format!("alias `{alias}` duplicates its own canonical id"));
            } else if let Some(prev) = alias_owner.insert(alias.clone(), entry.id.clone()) {
                alias_issues.push(format!(
                    "alias `{alias}` mapped to both `{prev}` and `{}`",
                    entry.id
                ));
            }
        }
        let effective_status = if entry.not_applicable {
            ManifestStatus::NotApplicable
        } else {
            entry.status
        };
        match effective_status {
            ManifestStatus::Complete => complete += 1,
            ManifestStatus::Partial => {
                partial += 1;
                if entry.priority == ManifestPriority::P0 {
                    open_p0.push(entry.id.clone());
                }
            }
            ManifestStatus::Missing => {
                missing += 1;
                if entry.priority == ManifestPriority::P0 {
                    open_p0.push(entry.id.clone());
                }
            }
            ManifestStatus::NotApplicable | ManifestStatus::Optional | ManifestStatus::Roadmap => {
                not_applicable += 1;
            }
        }
    }

    for (alias, owner) in &alias_owner {
        if seen_ids.contains(alias) {
            alias_issues.push(format!(
                "alias `{alias}` (on `{owner}`) collides with another canonical id"
            ));
        }
    }

    let denominator = entries.len().saturating_sub(not_applicable);
    let coverage = if denominator == 0 {
        1.0
    } else {
        complete as f64 / denominator as f64
    };

    CoverageReport {
        total: entries.len(),
        complete,
        partial,
        missing,
        not_applicable,
        open_p0,
        alias_issues,
        coverage,
    }
}

/// 扫描工作区全部 `.rs` 源码文件，核验每条 `complete` 清单项登记的测试符号确有代码对应（§6.10.2）。
#[must_use]
pub fn verify_test_references(entries: &[ManifestEntry], workspace_root: &Path) -> Vec<String> {
    let mut rs_contents = Vec::new();
    collect_rs_contents(&workspace_root.join("crates"), &mut rs_contents);
    collect_rs_contents(&workspace_root.join("tests"), &mut rs_contents);
    collect_rs_contents(&workspace_root.join("src"), &mut rs_contents);

    let mut missing = Vec::new();
    for entry in entries {
        if entry.status != ManifestStatus::Complete {
            continue;
        }
        for test_id in &entry.tests {
            let needle = test_id.split("::").last().unwrap_or(test_id.as_str());
            if needle.is_empty() {
                continue;
            }
            let found = rs_contents.iter().any(|src| src.contains(needle));
            if !found {
                missing.push(format!("{}: {}", entry.id, test_id));
            }
        }
    }
    missing
}

fn collect_rs_contents(dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_contents(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                out.push(stem.to_owned());
            }
            if let Ok(content) = fs::read_to_string(&path) {
                out.push(content);
            }
        }
    }
}

/// 校验 `MATURITY_CHECKLIST.yaml` 中每个条目（按 `- id:` 分块解析，U10 加严门禁）：
/// 1. 禁止模糊 `platform: "all"`，仅允许明确平台名或其管道组合（`windows`/`macos`/`linux`）；
/// 2. 每条 `evidence:` 路径必须在工作区内真实存在；
/// 3. `status` 仅允许 `passed` / `pending` / `failed`；
/// 4. 凡 `status: "passed"` 条目自身必须具备合法 `verified_on` 与 `verified_at`（`YYYY-MM-DD`）。
///
/// # Errors
/// 文件无法读取、格式非法、存在缺失证据路径或 `passed` 条目缺少验证元数据时返回 [`CliError`]。
pub fn verify_maturity_checklist(
    checklist_path: &Path,
    workspace_root: &Path,
) -> Result<usize, CliError> {
    let raw = fs::read_to_string(checklist_path).map_err(|source| CliError::Io {
        path: checklist_path.display().to_string(),
        source,
    })?;

    #[derive(Default)]
    struct Entry {
        id: String,
        platform: Option<String>,
        evidence: Option<String>,
        status: Option<String>,
        verified_on: Option<String>,
        verified_at: Option<String>,
    }

    let mut entries: Vec<Entry> = Vec::new();
    let mut current: Option<Entry> = None;

    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "checklist:" {
            continue;
        }
        // 剥离行尾注释（但保留引号内部内容）。
        let line = strip_yaml_inline_comment(trimmed);
        if let Some(rest) = line.strip_prefix("- id:") {
            if let Some(prev) = current.take() {
                entries.push(prev);
            }
            let id = unquote_yaml(rest);
            current = Some(Entry {
                id,
                ..Entry::default()
            });
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix("platform:") {
            entry.platform = Some(unquote_yaml(rest));
        } else if let Some(rest) = line.strip_prefix("evidence:") {
            entry.evidence = Some(unquote_yaml(rest));
        } else if let Some(rest) = line.strip_prefix("status:") {
            entry.status = Some(unquote_yaml(rest));
        } else if let Some(rest) = line.strip_prefix("verified_on:") {
            entry.verified_on = Some(unquote_yaml(rest));
        } else if let Some(rest) = line.strip_prefix("verified_at:") {
            entry.verified_at = Some(unquote_yaml(rest));
        }
    }
    if let Some(last) = current.take() {
        entries.push(last);
    }

    if entries.is_empty() {
        return Err(CliError::InvalidArgs(format!(
            "checklist '{}' contains zero entries",
            checklist_path.display()
        )));
    }

    let mut checked = 0usize;
    let mut problems = Vec::new();

    for entry in &entries {
        let id = if entry.id.is_empty() {
            "<unnamed>"
        } else {
            entry.id.as_str()
        };
        match entry.platform.as_deref() {
            Some(plat) if is_valid_platform_spec(plat) => {}
            Some(plat) => problems.push(format!(
                "{id}: invalid platform '{plat}' (use explicit windows/macos/linux, not 'all')"
            )),
            None => problems.push(format!("{id}: missing platform")),
        }
        match entry.evidence.as_deref() {
            Some(rel) if !rel.is_empty() => {
                checked += 1;
                if !workspace_root.join(rel).exists() {
                    problems.push(format!("{id}: missing evidence '{rel}'"));
                }
            }
            _ => problems.push(format!("{id}: missing evidence")),
        }
        match entry.status.as_deref() {
            Some("passed") => {
                let valid_on = entry
                    .verified_on
                    .as_deref()
                    .is_some_and(is_valid_platform_spec);
                let valid_at = entry.verified_at.as_deref().is_some_and(is_iso_date);
                if !valid_on {
                    problems.push(format!("{id}: passed entry missing valid verified_on"));
                }
                if !valid_at {
                    problems.push(format!(
                        "{id}: passed entry missing valid YYYY-MM-DD verified_at"
                    ));
                }
            }
            Some("pending" | "failed") => {}
            Some(other) => problems.push(format!("{id}: invalid status '{other}'")),
            None => problems.push(format!("{id}: missing status")),
        }
    }

    if !problems.is_empty() {
        return Err(CliError::BudgetFailed(format!(
            "maturity checklist verification failed ({} issues): {}",
            problems.len(),
            problems.join("; ")
        )));
    }
    Ok(checked)
}

fn strip_yaml_inline_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '#' if !in_double && !in_single => return line[..idx].trim_end(),
            _ => {}
        }
    }
    line
}

fn unquote_yaml(raw: &str) -> String {
    raw.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_owned()
}

fn is_valid_platform_spec(spec: &str) -> bool {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed
        .split('|')
        .all(|part| matches!(part.trim(), "windows" | "macos" | "linux"))
}

fn is_iso_date(raw: &str) -> bool {
    let b = raw.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
}

/// 将清单编码为确定性 TOML 文本。
#[must_use]
pub fn encode_manifest(table_name: &str, entries: &[ManifestEntry]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Apex {table_name} coverage manifest (auto-generated by `apex-cli`)."
    );
    let _ = writeln!(
        out,
        "# Do not mark entries `complete` without runnable Rust tests or verifiable evidence.\n"
    );
    for entry in entries {
        let _ = writeln!(out, "[[{table_name}]]");
        let _ = writeln!(out, "id = \"{}\"", escape_toml(&entry.id));
        if !entry.aliases.is_empty() {
            let _ = writeln!(out, "aliases = {}", format_string_array(&entry.aliases));
        }
        if let Some(comp) = &entry.component {
            let _ = writeln!(out, "component = \"{}\"", escape_toml(comp));
        }
        if let Some(kind) = &entry.kind {
            let _ = writeln!(out, "kind = \"{}\"", escape_toml(kind));
        }
        if !entry.platforms.is_empty() {
            let _ = writeln!(out, "platforms = {}", format_string_array(&entry.platforms));
        }
        if !entry.sources.is_empty() {
            let _ = writeln!(out, "sources = {}", format_string_array(&entry.sources));
        }
        let _ = writeln!(out, "status = \"{}\"", entry.status.as_str());
        let _ = writeln!(out, "priority = \"{}\"", entry.priority.as_str());
        if entry.not_applicable {
            let _ = writeln!(out, "not_applicable = true");
        }
        let _ = writeln!(out, "tests = {}\n", format_string_array(&entry.tests));
    }
    out
}

/// 解析由 [`encode_manifest`] 生成或人工维护的 TOML 清单。
///
/// # Errors
/// 遇到无效表头、缺少 `id` 或未知字段值时返回 [`CliError::InvalidArgs`]。
pub fn parse_manifest(raw: &str, table_name: &str) -> Result<Vec<ManifestEntry>, CliError> {
    let header = format!("[[{table_name}]]");
    let mut entries = Vec::new();
    let mut current: Option<ManifestEntry> = None;

    for (line_idx, raw_line) in raw.lines().enumerate() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line == header {
            if let Some(entry) = current.take() {
                validate_entry(&entry, line_idx + 1)?;
                entries.push(entry);
            }
            current = Some(ManifestEntry {
                id: String::new(),
                aliases: Vec::new(),
                sources: Vec::new(),
                status: ManifestStatus::Missing,
                priority: ManifestPriority::P1,
                not_applicable: false,
                tests: Vec::new(),
                component: None,
                kind: None,
                platforms: Vec::new(),
            });
            continue;
        }
        if line.starts_with("[[") {
            return Err(CliError::InvalidArgs(format!(
                "line {}: expected `{header}`, found `{line}`",
                line_idx + 1
            )));
        }
        let Some(entry) = current.as_mut() else {
            return Err(CliError::InvalidArgs(format!(
                "line {}: key-value outside `{header}` block",
                line_idx + 1
            )));
        };
        let Some((key, value)) = line.split_once('=') else {
            return Err(CliError::InvalidArgs(format!(
                "line {}: malformed assignment `{line}`",
                line_idx + 1
            )));
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "id" => entry.id = parse_toml_string(value, line_idx + 1)?,
            "aliases" => entry.aliases = parse_toml_string_array(value, line_idx + 1)?,
            "sources" => entry.sources = parse_toml_string_array(value, line_idx + 1)?,
            "status" => {
                let s = parse_toml_string(value, line_idx + 1)?;
                entry.status = ManifestStatus::parse(&s)?;
            }
            "priority" => {
                let p = parse_toml_string(value, line_idx + 1)?;
                entry.priority = ManifestPriority::parse(&p)?;
            }
            "not_applicable" => {
                entry.not_applicable = match value {
                    "true" => true,
                    "false" => false,
                    other => {
                        return Err(CliError::InvalidArgs(format!(
                            "line {}: invalid boolean `{other}`",
                            line_idx + 1
                        )));
                    }
                };
            }
            "tests" | "evidence" => entry.tests = parse_toml_string_array(value, line_idx + 1)?,
            "component" => entry.component = Some(parse_toml_string(value, line_idx + 1)?),
            "kind" => entry.kind = Some(parse_toml_string(value, line_idx + 1)?),
            "platforms" => entry.platforms = parse_toml_string_array(value, line_idx + 1)?,
            _ => {}
        }
    }
    if let Some(entry) = current {
        validate_entry(&entry, raw.lines().count())?;
        entries.push(entry);
    }
    Ok(entries)
}

fn validate_entry(entry: &ManifestEntry, line_no: usize) -> Result<(), CliError> {
    if entry.id.is_empty() {
        return Err(CliError::InvalidArgs(format!(
            "manifest entry ending near line {line_no} is missing `id`"
        )));
    }
    Ok(())
}

fn write_file(path: &Path, content: &str) -> Result<(), CliError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| CliError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    fs::write(path, content).map_err(|source| CliError::Io {
        path: path.display().to_string(),
        source,
    })
}

fn escape_toml(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

fn format_string_array(items: &[String]) -> String {
    let body: Vec<String> = items
        .iter()
        .map(|s| format!("\"{}\"", escape_toml(s)))
        .collect();
    format!("[{}]", body.join(", "))
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn parse_toml_string(raw: &str, line_no: usize) -> Result<String, CliError> {
    let trimmed = raw.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('"') || !trimmed.ends_with('"') {
        return Err(CliError::InvalidArgs(format!(
            "line {line_no}: expected quoted string, found `{trimmed}`"
        )));
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    Ok(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
}

fn parse_toml_string_array(raw: &str, line_no: usize) -> Result<Vec<String>, CliError> {
    let trimmed = raw.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Err(CliError::InvalidArgs(format!(
            "line {line_no}: expected string array, found `{trimmed}`"
        )));
    }
    let inner = trimmed[1..trimmed.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => {
                cur.push(ch);
                escaped = true;
            }
            '"' => {
                in_quotes = !in_quotes;
                cur.push(ch);
            }
            ',' if !in_quotes => {
                let piece = cur.trim();
                if !piece.is_empty() {
                    out.push(parse_toml_string(piece, line_no)?);
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    let tail = cur.trim();
    if !tail.is_empty() {
        out.push(parse_toml_string(tail, line_no)?);
    }
    Ok(out)
}

fn comp(
    id: &str,
    aliases: &[&str],
    sources: &[&str],
    status: ManifestStatus,
    priority: ManifestPriority,
    tests: &[&str],
) -> ManifestEntry {
    ManifestEntry {
        id: id.to_owned(),
        aliases: aliases.iter().map(|s| (*s).to_owned()).collect(),
        sources: sources.iter().map(|s| (*s).to_owned()).collect(),
        status,
        priority,
        not_applicable: status == ManifestStatus::NotApplicable,
        tests: tests.iter().map(|s| (*s).to_owned()).collect(),
        component: None,
        kind: None,
        platforms: Vec::new(),
    }
}

fn feat(
    id: &str,
    sources: &[&str],
    status: ManifestStatus,
    priority: ManifestPriority,
    tests: &[&str],
) -> ManifestEntry {
    comp(id, &[], sources, status, priority, tests)
}

fn behav(
    id: &str,
    component: &str,
    kind: &str,
    platforms: &[&str],
    status: ManifestStatus,
    priority: ManifestPriority,
    tests: &[&str],
) -> ManifestEntry {
    ManifestEntry {
        id: id.to_owned(),
        aliases: Vec::new(),
        sources: vec![String::from("floem"), String::from("apex-spec-9")],
        status,
        priority,
        not_applicable: status == ManifestStatus::NotApplicable,
        tests: tests.iter().map(|s| (*s).to_owned()).collect(),
        component: Some(component.to_owned()),
        kind: Some(kind.to_owned()),
        platforms: platforms.iter().map(|s| (*s).to_owned()).collect(),
    }
}

/// 基线组件清单（对齐 `docs/apex-optimization-requirements.md` §6.8.2 + §6.9.1）。
fn baseline_components() -> Vec<ManifestEntry> {
    use ManifestPriority::{P0, P1, P2};
    use ManifestStatus::{Complete, NotApplicable};
    vec![
        // 布局与容器
        comp(
            "stack-containers",
            &["row", "column", "stack", "box", "scroll", "scroll-area"],
            &["floem", "cpui", "viva", "mygo"],
            Complete,
            P0,
            &["apex::components::widgets::shadcn_structural"],
        ),
        comp(
            "grid-flow",
            &["grid", "flow", "available-width", "container"],
            &["cpui", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::layout"],
        ),
        comp(
            "split-pane",
            &["resizable", "aspect-ratio"],
            &["mygo", "viva", "fluent-qt"],
            Complete,
            P1,
            &["apex::components::widgets::shadcn_structural"],
        ),
        comp(
            "card-divider",
            &["card", "divider", "separator", "spacer"],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::layout"],
        ),
        comp(
            "panel-overlay",
            &["panel", "floating-panel", "overlay", "clip", "anchor"],
            &["cpui", "viva", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::overlay"],
        ),
        comp(
            "gpui-layout-primitives",
            &[
                "deferred",
                "surface",
                "anchored",
                "container-query",
                "uniform-list",
            ],
            &["gpui", "floem"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::gpui_layout_primitives_work"],
        ),
        comp(
            "window-chrome",
            &[
                "title-bar",
                "window-backdrop",
                "scroll-bar",
                "layer-shell",
                "window-shadow",
            ],
            &["floem", "fluent-qt", "gpui", "mygo", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::window_chrome_work"],
        ),
        comp(
            "accordion-collapsible",
            &["accordion", "collapsible"],
            &["cpui", "mygo", "viva"],
            Complete,
            P1,
            &["apex::components::widgets::inputs"],
        ),
        comp(
            "expander",
            &[],
            &["fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::expander_attach_navigation_work"],
        ),
        comp(
            "attach",
            &[],
            &["mygo"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::expander_attach_navigation_work"],
        ),
        comp(
            "navigation-stack",
            &["pages", "stack-view"],
            &["mygo", "fluent-qt", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::expander_attach_navigation_work"],
        ),
        comp(
            "window-drag-area",
            &["drag-window-area", "window-resize-area"],
            &["floem"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::window_drag_resize_status_bar_work"],
        ),
        comp(
            "status-bar",
            &[],
            &["gpui", "fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::window_drag_resize_status_bar_work"],
        ),
        comp(
            "page-header",
            &[],
            &["viva", "mygo"],
            Complete,
            P2,
            &["apex::components::widgets::navigation"],
        ),
        // 按钮与输入
        comp(
            "button-family",
            &["button", "icon-button", "hyperlink-button", "toggle-button"],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::inputs"],
        ),
        comp(
            "menu-button",
            &["split-button", "compound-button", "dropdown-button"],
            &["fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::menu_button_color_picker_work"],
        ),
        comp(
            "toggle-group",
            &[],
            &["cpui", "viva"],
            Complete,
            P1,
            &["apex::components::widgets::shadcn_structural"],
        ),
        comp(
            "boolean-inputs",
            &["checkbox", "radio-group", "switch"],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::inputs"],
        ),
        comp(
            "slider-family",
            &["slider", "range-slider", "discrete-slider"],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::inputs"],
        ),
        comp(
            "color-picker",
            &[],
            &["cpui", "mygo", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::menu_button_color_picker_work"],
        ),
        comp(
            "number-input",
            &["decimal-input"],
            &["mygo", "viva", "fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::number_input_auto_suggest_work"],
        ),
        comp(
            "text-inputs",
            &["text-input", "text-area", "password-box", "search-box"],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::tests"],
        ),
        comp(
            "auto-suggest-box",
            &["autocomplete"],
            &["fluent-qt", "mygo", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::number_input_auto_suggest_work"],
        ),
        comp(
            "select-family",
            &[
                "select",
                "combobox",
                "tree-select",
                "cascader",
                "hierarchy-picker",
            ],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::inputs"],
        ),
        comp(
            "multi-select-combobox",
            &["multiselect"],
            &["fluent-qt", "viva"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::multi_select_combobox_work"],
        ),
        comp(
            "tag-input",
            &["token-field", "input-tag"],
            &["viva", "mygo"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::tag_input_shortcut_recorder_work"],
        ),
        comp(
            "input-otp",
            &["one-time-code"],
            &["viva", "mygo"],
            Complete,
            P1,
            &["apex::components::widgets::catalog_v2"],
        ),
        comp(
            "date-time-pickers",
            &[
                "date-picker",
                "time-picker",
                "date-range-picker",
                "date-time-picker",
                "calendar",
                "calendar-date-picker",
            ],
            &["cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::date_time"],
        ),
        comp(
            "rating-segmented",
            &["rating", "segmented"],
            &["viva", "mygo", "cpui"],
            Complete,
            P1,
            &["apex::components::widgets::inputs"],
        ),
        comp(
            "shortcut-recorder",
            &[],
            &["viva", "mygo"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::tag_input_shortcut_recorder_work"],
        ),
        comp(
            "file-drop-zone",
            &["upload", "attachment"],
            &["fluent-qt", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::file_drop_zone_questionnaire_work"],
        ),
        comp(
            "questionnaire",
            &[],
            &["viva"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::file_drop_zone_questionnaire_work"],
        ),
        comp(
            "form-fieldset",
            &["form", "field", "fieldset", "input-group"],
            &["fluent-qt", "mygo", "viva", "cpui"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::form_fieldset_work"],
        ),
        // 数据与集合
        comp(
            "list-table-datagrid",
            &["list", "list-view", "table", "data-grid"],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::datagrid"],
        ),
        comp(
            "tree-grid-view",
            &["tree", "grid-view", "virtual-list", "virtual-tree"],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::tree_view"],
        ),
        comp(
            "outline",
            &[],
            &["viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::outline_data_source_work"],
        ),
        comp(
            "data-display-family",
            &[
                "json-tree",
                "pagination",
                "descriptions",
                "statistic",
                "timeline",
                "mentions",
                "transfer",
                "property-grid",
            ],
            &["mygo", "viva", "fluent-qt"],
            Complete,
            P1,
            &["apex::components::widgets::catalog_v2"],
        ),
        comp(
            "data-source",
            &["data"],
            &["mygo"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::outline_data_source_work"],
        ),
        comp(
            "pips-pager",
            &["annotated-scroll-bar"],
            &["fluent-qt"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::pips_flip_reorder_work"],
        ),
        comp(
            "carousel-flip-view",
            &["carousel", "flip-view"],
            &["viva", "fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::pips_flip_reorder_work"],
        ),
        comp(
            "reorder-list-grid",
            &["reorder-list", "reorder-grid"],
            &["viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::pips_flip_reorder_work"],
        ),
        comp(
            "file-list-view",
            &[],
            &["fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::file_list_toolbar_work"],
        ),
        comp(
            "data-grid-toolbar",
            &[],
            &["fluent-qt"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::file_list_toolbar_work"],
        ),
        // 导航与菜单
        comp(
            "tabs-pivot-steps",
            &[
                "tabs",
                "steps",
                "stepper",
                "pivot",
                "selector-bar",
                "breadcrumbs",
                "navigation-view",
            ],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::navigation"],
        ),
        comp(
            "sidebar",
            &[],
            &["viva", "mygo"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::sidebar_command_bar_history_work"],
        ),
        comp(
            "menu-command-family",
            &[
                "menu-bar",
                "menu",
                "context-menu",
                "text-menu",
                "dropdown-menu",
                "command-bar",
                "command-palette",
                "command",
                "toolbar",
            ],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::navigation"],
        ),
        comp(
            "command-bar-flyout",
            &[],
            &["fluent-qt"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::sidebar_command_bar_history_work"],
        ),
        comp(
            "history-buttons",
            &["back-forward"],
            &["mygo", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::sidebar_command_bar_history_work"],
        ),
        // 浮层与反馈
        comp(
            "dialog-sheet-drawer",
            &[
                "dialog",
                "alert-dialog",
                "sheet",
                "drawer",
                "popover",
                "popselect",
            ],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::layout"],
        ),
        comp(
            "content-dialog",
            &[],
            &["fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::dialogs_flyout_hover_teaching_info_work"],
        ),
        comp(
            "flyout",
            &[],
            &["fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::dialogs_flyout_hover_teaching_info_work"],
        ),
        comp(
            "hover-card",
            &["preview-card"],
            &["cpui", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::dialogs_flyout_hover_teaching_info_work"],
        ),
        comp(
            "tooltip-toast-notification",
            &[
                "tooltip",
                "toast",
                "sonner",
                "notification",
                "coach-mark",
                "tour",
                "popconfirm",
            ],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::catalog_v2"],
        ),
        comp(
            "teaching-tip",
            &[],
            &["fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::dialogs_flyout_hover_teaching_info_work"],
        ),
        comp(
            "alert-badge-avatar",
            &[
                "alert",
                "info-bar",
                "badge",
                "avatar",
                "progress",
                "spinner",
                "skeleton",
                "empty",
                "result",
                "splash-screen",
                "loading-bar",
                "marquee",
                "countdown",
            ],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::display"],
        ),
        comp(
            "info-badge",
            &[],
            &["fluent-qt"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::dialogs_flyout_hover_teaching_info_work"],
        ),
        comp(
            "avatar-editor",
            &[],
            &["viva"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::avatar_progress_meter_work"],
        ),
        comp(
            "progress-ring-shimmer-meter",
            &["progress-ring", "shimmer", "meter"],
            &["fluent-qt", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::avatar_progress_meter_work"],
        ),
        comp(
            "thought-chain",
            &[],
            &["fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::thought_chat_prompt_work"],
        ),
        comp(
            "chat-list",
            &["bubble", "message"],
            &["mygo", "viva"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::thought_chat_prompt_work"],
        ),
        comp(
            "prompt-composer",
            &[],
            &["fluent-qt"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::thought_chat_prompt_work"],
        ),
        // 文本、媒体与绘制
        comp(
            "text-and-rich-text",
            &[
                "text",
                "label",
                "rich-text",
                "textview",
                "editable-text",
                "code-block",
                "blockquote",
                "link",
                "kbd",
            ],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::rich_text"],
        ),
        comp(
            "code-editor-diff",
            &["code-editor", "diff-viewer"],
            &["floem", "mygo", "viva", "fluent-qt"],
            Complete,
            P0,
            &["apex::editor"],
        ),
        comp(
            "find-bar",
            &[],
            &["viva", "mygo"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::find_bar_work"],
        ),
        comp(
            "markdown-view",
            &[],
            &["mygo", "viva", "fluent-qt"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::markdown_view_work"],
        ),
        comp(
            "terminal-view",
            &[],
            &["mygo", "apex"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::terminal_view_work"],
        ),
        comp(
            "svg-view",
            &["svg"],
            &["floem", "gpui"],
            Complete,
            P0,
            &["apex::components::svg_view_tests"],
        ),
        comp(
            "chart-view",
            &["chart"],
            &["fluent-qt", "mygo", "viva"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::chart_view_work"],
        ),
        comp(
            "image-icon-canvas-shaders",
            &[
                "image",
                "image-viewer",
                "icon",
                "font-icon",
                "canvas",
                "shaders",
                "qr-code",
                "watermark",
                "equation",
                "hex-view",
                "gradient-text",
                "dynamic-input",
                "infinite-scroll",
            ],
            &["floem", "cpui", "viva", "mygo", "fluent-qt"],
            Complete,
            P0,
            &["apex::components::widgets::qr_code"],
        ),
        comp(
            "video-player",
            &[],
            &["mygo", "viva", "fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::video_gif_particle_spatial_work"],
        ),
        comp(
            "gif-player",
            &["gif-viewer", "animated-webp"],
            &["gpui", "viva", "mygo"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::video_gif_particle_spatial_work"],
        ),
        comp(
            "particle-view",
            &["particles"],
            &["fluent-qt"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::video_gif_particle_spatial_work"],
        ),
        comp(
            "spatial-view",
            &["spatial-3d"],
            &["fluent-qt"],
            Complete,
            P2,
            &["apex::tests::manifest_closure::video_gif_particle_spatial_work"],
        ),
        // Floem 响应式与视图原语别名归宿
        comp(
            "floem-view-primitives",
            &[
                "dyn-stack",
                "dyn-container",
                "dyn-view",
                "value-container",
                "decorator",
                "stem",
                "custom",
            ],
            &["floem", "cpui"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::floem_view_primitives_work"],
        ),
        // 明确登记的 N/A 项（§6.7.3 / §6.9.1）
        comp(
            "qml-bridge",
            &["qml-plus"],
            &["fluent-qt"],
            NotApplicable,
            P2,
            &[],
        ),
        comp(
            "native-container-element",
            &["fluent-element", "widget-ownership", "selection-mode"],
            &["fluent-qt"],
            NotApplicable,
            P2,
            &[],
        ),
        comp(
            "touch-select-mobile",
            &["touch-select"],
            &["cpui"],
            NotApplicable,
            P2,
            &[],
        ),
        comp(
            "lottie-plugin",
            &["lottie"],
            &["mygo"],
            NotApplicable,
            P2,
            &[],
        ),
    ]
}

/// 基线功能/服务清单（对齐 `docs/apex-optimization-requirements.md` §6.7.2 / §6.8.2.7 / §6.9.1）。
fn baseline_features() -> Vec<ManifestEntry> {
    use ManifestPriority::{P0, P1, P2};
    use ManifestStatus::{Complete, NotApplicable};
    vec![
        feat(
            "render.policy-and-probe",
            &["floem", "apex-spec-3"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::render_policy_auto_unknown_gpu_work"],
        ),
        feat(
            "render.pluggable-gpu-backend",
            &["floem", "apex-spec-3.2.1"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::render_pluggable_backend_work"],
        ),
        feat(
            "render.gpu-layer-isolation",
            &["apex-spec-3.8"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::render_gpu_layer_isolation_work"],
        ),
        feat(
            "render.hdr-linear-pipeline",
            &["apex-spec-3.9"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::render_hdr_linear_pipeline_work"],
        ),
        feat(
            "render.kawase-blur-chain",
            &["apex-spec-3.10"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::render_kawase_blur_chain_work"],
        ),
        feat(
            "style.tailwind-chained-api",
            &["floem", "apex-spec-4"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::tailwind_chained_api_work"],
        ),
        feat(
            "core.dual-authoring-and-lis-diff",
            &["apex-spec-2.3"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::dual_authoring_lis_minimal_moves_work"],
        ),
        feat(
            "core.immediate-panel-v2-measure",
            &["apex-spec-2.3.4.5"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::immediate_panel_measure_purity_and_local_state_work"],
        ),
        feat(
            "core.unified-input-router",
            &["floem", "apex-spec-2.3.3"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::unified_input_router_tab_and_pressure_work"],
        ),
        feat(
            "text.hybrid-backend-system-parley",
            &["floem", "mygo", "apex-spec-5"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::hybrid_text_backend_work"],
        ),
        feat(
            "a11y.accesskit-matrix",
            &["floem", "cpui", "gpui", "viva", "fluent-qt", "mygo"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::accesskit_matrix_work"],
        ),
        feat(
            "motion.policy-and-springs",
            &["floem", "fluent-qt", "cpui"],
            Complete,
            P0,
            &["apex::runtime::animation"],
        ),
        feat(
            "theme.light-dark-contrast-oklch",
            &["floem", "fluent-qt", "viva", "cpui"],
            Complete,
            P0,
            &["apex::components::theme"],
        ),
        feat(
            "input.keymap-actions-focus",
            &["floem", "gpui", "cpui"],
            Complete,
            P0,
            &["apex::runtime::keymap"],
        ),
        feat(
            "input.tab-index-and-pressure",
            &["gpui", "cpui"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::unified_input_router_tab_and_pressure_work"],
        ),
        feat(
            "datagrid.sort-filter-edit-resize",
            &["fluent-qt", "mygo", "viva"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::datagrid_sort_filter_edit_resize_work"],
        ),
        feat(
            "editor.command-router",
            &["floem", "fluent-qt", "mygo"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::editor_command_router_work"],
        ),
        feat(
            "i18n.fluent-rtl-bidi",
            &["floem", "cpui", "viva", "mygo"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::fluent_i18n_rtl_bidi_work"],
        ),
        feat(
            "dnd.cross-window-and-reorder",
            &["floem", "cpui", "gpui", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::dnd_cross_window_reorder_work"],
        ),
        feat(
            "platform.system-services-ext",
            &["floem", "mygo", "viva", "fluent-qt"],
            Complete,
            P0,
            &["apex::tests::manifest_closure::platform_services_ext_toast_video_audio_work"],
        ),
        feat(
            "platform.windows-toast",
            &["cpui", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::platform_services_ext_toast_video_audio_work"],
        ),
        feat(
            "platform.webview-bridge-ext",
            &["mygo", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::webview_bridge_and_plugin_permissions_work"],
        ),
        feat(
            "platform.audio-output-service",
            &["mygo", "viva"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::platform_services_ext_toast_video_audio_work"],
        ),
        feat(
            "platform.video-service-trait",
            &["mygo", "viva", "fluent-qt"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::platform_services_ext_toast_video_audio_work"],
        ),
        feat(
            "platform.trait-hierarchy-mobile-harmony",
            &["apex-spec-7"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::platform_services_ext_toast_video_audio_work"],
        ),
        feat(
            "core.ui-local-and-image-cache",
            &["cpui", "gpui"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::ui_image_cache_bounds_memory_work"],
        ),
        feat(
            "core.move-node-between-windows",
            &["gpui"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::dual_authoring_lis_minimal_moves_work"],
        ),
        feat(
            "plugin.host-api-and-permissions",
            &["fluent-qt", "mygo"],
            Complete,
            P1,
            &["apex::tests::manifest_closure::webview_bridge_and_plugin_permissions_work"],
        ),
        feat(
            "toolchain.inspector-headless-bench-cli",
            &["floem", "cpui", "mygo", "viva"],
            Complete,
            P1,
            &["apex::cli::cli_tests"],
        ),
        feat(
            "compliance.apache2-and-security-gate",
            &["apex-spec-8"],
            Complete,
            P0,
            &["apex::cli::manifest_gate"],
        ),
        feat(
            "ecosystem.third-party-plugins",
            &["mygo"],
            NotApplicable,
            P2,
            &[],
        ),
    ]
}

/// 基线行为清单（对齐 `docs/apex-optimization-requirements.md` §9.4–§9.7）。
fn baseline_behaviors() -> Vec<ManifestEntry> {
    use ManifestPriority::{P0, P1};
    use ManifestStatus::Complete;
    let all = &["windows", "macos", "linux"];
    vec![
        behav(
            "button.keyboard.enter-space",
            "button-family",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::runtime::keyboard_tests"],
        ),
        behav(
            "input.ime.composition-commit",
            "text-inputs",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::components::tests"],
        ),
        behav(
            "dialog.a11y.focus-trap-restore",
            "dialog-sheet-drawer",
            "a11y",
            all,
            Complete,
            P0,
            &["apex::runtime::accessibility_tests"],
        ),
        behav(
            "svg.pixel.uniform-scale-and-tint",
            "svg-view",
            "pixel",
            all,
            Complete,
            P0,
            &["apex::components::svg_view_tests"],
        ),
        behav(
            "render.policy.auto-unknown-gpu",
            "render-policy",
            "platform",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::render_policy_auto_unknown_gpu_work"],
        ),
        behav(
            "style.tw.pixel-parity-with-style-macro",
            "tailwind-api",
            "pixel",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::tailwind_chained_api_work"],
        ),
        behav(
            "reconcile.lis.minimal-moves",
            "dual-authoring",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::dual_authoring_lis_minimal_moves_work"],
        ),
        behav(
            "panel.measure.speculative-purity",
            "immediate-panel",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::immediate_panel_measure_purity_and_local_state_work"],
        ),
        behav(
            "list.keyboard.typeahead",
            "list-table-datagrid",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::datagrid_sort_filter_edit_resize_work"],
        ),
        behav(
            "datagrid.edit.f2-and-sort-cycle",
            "list-table-datagrid",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::datagrid_sort_filter_edit_resize_work"],
        ),
        behav(
            "form.submit.focus-first-invalid",
            "form-fieldset",
            "a11y",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::form_fieldset_work"],
        ),
        behav(
            "findbar.match.next-prev-replace",
            "find-bar",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::find_bar_work"],
        ),
        behav(
            "markdown.sanitize.no-script-url",
            "markdown-view",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::markdown_view_work"],
        ),
        behav(
            "terminal.scrollback.viewport-sync",
            "terminal-view",
            "interaction",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::terminal_view_work"],
        ),
        behav(
            "chart.tooltip.hit-test-and-a11y-table",
            "chart-view",
            "a11y",
            all,
            Complete,
            P0,
            &["apex::tests::manifest_closure::chart_view_work"],
        ),
        behav(
            "platform.capabilities.explicit-unsupported",
            "system-services",
            "platform",
            all,
            Complete,
            P1,
            &["apex::tests::manifest_closure::platform_services_ext_toast_video_audio_work"],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_encoding_preserves_entries_and_aliases() -> Result<(), CliError> {
        let entries = baseline_components();
        let encoded = encode_manifest("component", &entries);
        let decoded = parse_manifest(&encoded, "component")?;
        assert_eq!(decoded, entries);
        let report = summarize(&decoded);
        assert!(
            report.alias_issues.is_empty(),
            "baseline aliases must be conflict-free: {:?}",
            report.alias_issues
        );
        assert!(report.not_applicable >= 1);
        Ok(())
    }

    #[test]
    fn alias_collision_is_rejected_by_gate() {
        let entries = vec![
            comp(
                "a",
                &["dup"],
                &["floem"],
                ManifestStatus::Complete,
                ManifestPriority::P0,
                &["t1"],
            ),
            comp(
                "b",
                &["dup"],
                &["viva"],
                ManifestStatus::Complete,
                ManifestPriority::P0,
                &["t2"],
            ),
        ];
        let report = summarize(&entries);
        assert!(!report.alias_issues.is_empty());
        assert!(!report.passed(1.0, true));
        assert!(report.passed(1.0, false));
    }

    #[test]
    fn na_entries_are_excluded_from_denominator() {
        let entries = vec![
            comp(
                "ok",
                &[],
                &["floem"],
                ManifestStatus::Complete,
                ManifestPriority::P0,
                &["t"],
            ),
            comp(
                "qml",
                &[],
                &["fluent-qt"],
                ManifestStatus::NotApplicable,
                ManifestPriority::P2,
                &[],
            ),
        ];
        let report = summarize(&entries);
        assert_eq!(report.total, 2);
        assert_eq!(report.not_applicable, 1);
        assert!((report.coverage - 1.0).abs() < 1e-9);
        assert!(report.passed(1.0, true));
    }
}
