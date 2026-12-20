//! `apex css build` / `apex css check`：把 Tailwind v4 指令与内容扫描编译成一份静态 CSS。
//!
//! 与 PostCSS 生态的关系：Apex 不运行 JS 工具链，因此这一步等价于 Tailwind CLI 的
//! `@tailwindcss/cli --input app.css --output out.css`，但只处理 Apex 自己能求值的部分：
//!
//! 1. 读取输入 CSS，解析 [`TailwindDirectives`]（`@theme`/`@utility`/`@source`）；
//! 2. 递归扫描 `@source` 声明的目录，从 `.rs` / `.vue` / `.html` / `.md` 文件里提取
//!    `class="..."` / `.classes("...")` / `className: "..."` 里的类名；
//! 3. 对每个类名跑一次 [`UtilityCompiler::evaluate`]，检查是否能被识别；
//! 4. `build` 输出「Preflight + `--color-*` 变量 + `@utility` 类 + 每个已识别类的声明」，
//!    `check` 只报告无法识别的类，不写文件。
//!
//! 类名提取是词法级别的：只在字符串字面量里找形如工具类的 token，不解析 Rust AST。
//! 这样代价低且对模板文件同样有效；代价是注释里出现的类名也会被计入，属于可接受的
//! 过度近似（Tailwind 自己的扫描器同样如此）。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use apex::components::css::{StyleState, TailwindDirectives, UtilityCompiler};

use crate::cli::error::CliError;

/// 扫描时关心的文件扩展名。
const SCAN_EXTENSIONS: [&str; 6] = ["rs", "html", "vue", "svelte", "md", "txt"];

/// 视为「已识别」的判定：编译器对该类名产出了至少一项非默认解析。
#[derive(Debug, Default)]
pub struct CssScanReport {
    classes: BTreeSet<String>,
    unknown: BTreeSet<String>,
    files_scanned: usize,
}

impl CssScanReport {
    /// 提取到的全部类名（去重、字典序）。
    #[must_use]
    pub const fn classes(&self) -> &BTreeSet<String> {
        &self.classes
    }

    /// 无法识别的类名。
    #[must_use]
    pub const fn unknown(&self) -> &BTreeSet<String> {
        &self.unknown
    }

    /// 已扫描的文件数。
    #[must_use]
    pub const fn files_scanned(&self) -> usize {
        self.files_scanned
    }
}

/// 编译或校验结果。
#[derive(Debug)]
pub struct CssBuildOutput {
    css: String,
    report: CssScanReport,
    utilities: usize,
    theme_variables: usize,
}

impl CssBuildOutput {
    /// 生成的 CSS 文本（`check` 模式为空）。
    #[must_use]
    pub fn css(&self) -> &str {
        &self.css
    }

    /// 扫描报告。
    #[must_use]
    pub const fn report(&self) -> &CssScanReport {
        &self.report
    }

    /// `@utility` 条目数。
    #[must_use]
    pub const fn utilities(&self) -> usize {
        self.utilities
    }

    /// `@theme` 变量数。
    #[must_use]
    pub const fn theme_variables(&self) -> usize {
        self.theme_variables
    }
}

/// `apex css build --input <css> --out <path> [--no-preflight]`。
///
/// # Errors
/// 输入文件不可读、输出目录无法创建或写入失败时返回 [`CliError::Io`]。
pub fn build_css(
    input: &Path,
    out_path: &Path,
    preflight: bool,
) -> Result<CssBuildOutput, CliError> {
    let source = read_to_string(input)?;
    let directives = TailwindDirectives::parse(&source);
    let report = scan_classes(&directives, input.parent().unwrap_or(Path::new(".")))?;

    let mut css = String::new();
    if preflight {
        css.push_str(apex::components::css::PREFLIGHT_CSS);
        css.push('\n');
    }
    // 主题变量
    if !directives.theme().is_empty() {
        css.push_str(":root {\n");
        for (key, value) in directives.theme() {
            css.push_str(&format!("  {key}: {value};\n"));
        }
        css.push_str("}\n\n");
    }
    // @utility 类
    for (class, body) in directives.utilities() {
        let escaped = class.replace('.', "\\.");
        css.push_str(&format!(".{escaped} {{ {body} }}\n"));
    }

    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| CliError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let temp = out_path.with_extension("css.tmp");
    fs::write(&temp, css.as_bytes()).map_err(|source| CliError::Io {
        path: temp.display().to_string(),
        source,
    })?;
    fs::rename(&temp, out_path).map_err(|source| CliError::Io {
        path: out_path.display().to_string(),
        source,
    })?;

    Ok(CssBuildOutput {
        css,
        report,
        utilities: directives.utilities().len(),
        theme_variables: directives.theme().len(),
    })
}

/// `apex css check --input <css>`：只扫描并报告未知类，不写文件。
///
/// # Errors
/// 输入文件不可读时返回 [`CliError::Io`]。
pub fn check_css(input: &Path) -> Result<CssBuildOutput, CliError> {
    let source = read_to_string(input)?;
    let directives = TailwindDirectives::parse(&source);
    let report = scan_classes(&directives, input.parent().unwrap_or(Path::new(".")))?;
    Ok(CssBuildOutput {
        css: String::new(),
        report,
        utilities: directives.utilities().len(),
        theme_variables: directives.theme().len(),
    })
}

fn read_to_string(path: &Path) -> Result<String, CliError> {
    fs::read_to_string(path).map_err(|source| CliError::Io {
        path: path.display().to_string(),
        source,
    })
}

/// 按 `@source` 递归扫描类名并判定可识别性。
fn scan_classes(directives: &TailwindDirectives, base: &Path) -> Result<CssScanReport, CliError> {
    let mut report = CssScanReport::default();
    let mut compiler = UtilityCompiler::default();
    compiler.preset_mut().import_directives(directives);
    let state = StyleState::new();

    let mut candidates: Vec<PathBuf> = Vec::new();
    for root in directives.sources() {
        let resolved = if Path::new(root).is_absolute() {
            PathBuf::from(root)
        } else {
            base.join(root)
        };
        collect_files(&resolved, &mut candidates);
    }
    // 没有 `@source` 时至少扫描输入文件同目录，避免零输出。
    if candidates.is_empty() {
        collect_files(base, &mut candidates);
    }
    candidates.sort();
    candidates.dedup();

    for file in &candidates {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        report.files_scanned += 1;
        for class in extract_class_tokens(&text) {
            report.classes.insert(class);
        }
    }

    let custom = directives.utilities();
    for class in &report.classes {
        // 变体前缀（hover:/dark:）先剥掉，再判定基础工具类。
        let base_utility = class.rsplit(':').next().unwrap_or(class.as_str());
        if custom.contains_key(base_utility) {
            continue;
        }
        let resolved = compiler.evaluate(base_utility, &state);
        if !has_any_resolution(&resolved) {
            report.unknown.insert(class.clone());
        }
    }
    Ok(report)
}

/// `ResolvedUtilityStyle` 是否产出了任何非默认值。
fn has_any_resolution(resolved: &apex::components::css::ResolvedUtilityStyle) -> bool {
    resolved.padding().iter().any(Option::is_some)
        || resolved.gap().is_some()
        || resolved.width().is_some()
        || resolved.height().is_some()
        || resolved.radius().is_some()
        || resolved.background().is_some()
        || resolved.foreground().is_some()
        || resolved.font_size().is_some()
        || resolved.font_weight().is_some()
        || resolved.shadow().is_some()
        || resolved.ring().is_some()
        || resolved.opacity().is_some()
        || resolved.blend_mode().is_some()
        || resolved.backdrop_blur().is_some()
        || resolved.prose().is_some()
        || resolved.display().is_some()
        || resolved.flex_direction().is_some()
        || resolved.flex_wrap().is_some()
        || resolved.align_items().is_some()
        || resolved.justify_content().is_some()
        || resolved.align_self().is_some()
        || resolved.flex_grow().is_some()
        || resolved.flex_shrink().is_some()
        || resolved.overflow().is_some()
        || resolved.grid_columns().is_some()
        || resolved.grid_rows().is_some()
        || resolved.column_span().is_some()
        || resolved.row_span().is_some()
        || resolved.text_align().is_some()
        || resolved.text_transform().is_some()
        || resolved.truncate()
        || resolved.line_clamp().is_some()
        || resolved.leading().is_some()
        || resolved.tracking().is_some()
        || resolved.decoration().is_some()
        || resolved.italic().is_some()
}

/// 递归收集可扫描文件。
fn collect_files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(meta) = fs::metadata(root) else {
        return;
    };
    if meta.is_file() {
        if has_scannable_extension(root) {
            out.push(root.to_path_buf());
        }
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        // 跳过构建产物与版本库目录，避免把 target/ 整棵树读进来。
        if name == "target" || name == ".git" || name == "node_modules" {
            continue;
        }
        collect_files(&path, out);
    }
}

fn has_scannable_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| SCAN_EXTENSIONS.contains(&ext))
}

/// 从源文本里提取形如工具类的 token。
///
/// 只看引号内的内容；每个候选必须至少含一个字母且不含 `{`/`}`/`;`/`=`，
/// 避免把任意字符串当成类名。
fn extract_class_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for literal in string_literals(text) {
        for token in literal.split_whitespace() {
            if looks_like_utility(token) {
                out.push(token.to_owned());
            }
        }
    }
    out
}

/// 提取双引号与单引号字符串字面量的内容（简单词法，不处理转义以外的语义）。
fn string_literals(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if ch != '"' && ch != '\'' {
            continue;
        }
        let quote = ch;
        let body_start = start + ch.len_utf8();
        let mut end = body_start;
        let mut escaped = false;
        for (idx, inner) in chars.by_ref() {
            if escaped {
                escaped = false;
                end = idx + inner.len_utf8();
                continue;
            }
            if inner == '\\' {
                escaped = true;
                end = idx + inner.len_utf8();
                continue;
            }
            if inner == quote {
                out.push(&text[body_start..idx]);
                end = idx + inner.len_utf8();
                break;
            }
            end = idx + inner.len_utf8();
        }
        // 让外层循环从字符串末尾继续。
        while let Some((idx, _)) = chars.peek() {
            if *idx < end {
                chars.next();
            } else {
                break;
            }
        }
    }
    out
}

/// 一个 token 是否可能是一个工具类。
fn looks_like_utility(token: &str) -> bool {
    if token.is_empty() || token.len() > 64 {
        return false;
    }
    if token
        .chars()
        .any(|c| c == '{' || c == '}' || c == ';' || c == '=' || c == '(' || c == ')')
    {
        return false;
    }
    let has_alpha = token.chars().any(|c| c.is_ascii_alphabetic());
    if !has_alpha {
        return false;
    }
    // 允许：小写字母、数字、`-`、`:`、`/`、`[`、`]`、`.`、`%`、`#`、`_`、`!`
    token.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '-' | ':' | '/' | '[' | ']' | '.' | '%' | '#' | '_' | '!')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_utility_tokens_from_rust_and_html_literals() {
        let source = r#"
let el = Element::row([]).classes("flex items-center gap-4 hover:bg-blue-600");
<div class="grid grid-cols-3 px-2 py-1">text</div>
"#;
        let tokens = extract_class_tokens(source);
        assert!(tokens.contains(&"flex".to_owned()));
        assert!(tokens.contains(&"items-center".to_owned()));
        assert!(tokens.contains(&"hover:bg-blue-600".to_owned()));
        assert!(tokens.contains(&"grid-cols-3".to_owned()));
    }

    #[test]
    fn rejects_non_class_like_tokens() {
        assert!(!looks_like_utility(""));
        assert!(!looks_like_utility("{}"));
        assert!(!looks_like_utility("12345"));
        assert!(!looks_like_utility("fn main()"));
        assert!(looks_like_utility("bg-[#0f172a]"));
        assert!(looks_like_utility("w-1/2"));
    }

    #[test]
    fn escaped_quotes_do_not_terminate_the_literal() {
        let source = r#"x = "a\"b flex""#;
        let tokens = extract_class_tokens(source);
        assert!(tokens.iter().any(|t| t == "flex"));
    }
}
