//! Tailwind CSS v4 指令：`@theme` / `@utility` / `@custom-variant` / `@source`。
//!
//! 这四个 at-rule 是 Tailwind v4 相对 v3 的主要变化：主题不再由 `tailwind.config.js`
//! 定义，而是写在 CSS 里；自定义工具类用 `@utility` 声明；变体用 `@custom-variant`；
//! 内容扫描范围用 `@source` 声明。Apex 不运行 PostCSS，因此这里做的是**解析 + 求值**：
//!
//! - `@theme` 把 `--color-*` / `--spacing-*` / `--radius-*` / `--breakpoint-*` /
//!   `--font-*` 归并成一份命名空间表，供 [`crate::components::css::UtilityCompiler`] 查表。
//! - `@utility` 把「类名 → 声明列表」注册成可直接编译的原子类。
//! - `@custom-variant` 把「变体名 → 选择器片段」记下来，供选择器匹配阶段展开。
//! - `@source` 把内容扫描根目录记下来，供 `apex css check` 使用。
//!
//! 解析是宽容的：未知指令、无法求值的值都记入 `diagnostics` 而不是报错——样式表
//! 通常来自第三方分发包，因一个未知 token 就整体失败会让集成体验很差。

use std::collections::BTreeMap;

/// 一条解析诊断。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectiveDiagnostic {
    line: usize,
    kind: DiagnosticKind,
    detail: String,
}

impl DirectiveDiagnostic {
    /// 1 基行号。
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// 诊断类别。
    #[must_use]
    pub const fn kind(&self) -> DiagnosticKind {
        self.kind
    }

    /// 人类可读细节。
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

/// 诊断类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// 无法识别的 at-rule，已跳过。
    UnknownDirective,
    /// `@theme` 中的值无法求值。
    UnresolvedThemeValue,
    /// `@source` 路径为空。
    EmptySource,
    /// `@utility` 缺少声明块。
    EmptyUtility,
}

/// 解析后的 Tailwind v4 指令集合。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TailwindDirectives {
    theme: BTreeMap<String, String>,
    utilities: BTreeMap<String, String>,
    variants: BTreeMap<String, String>,
    sources: Vec<String>,
    diagnostics: Vec<DirectiveDiagnostic>,
}

impl TailwindDirectives {
    /// 解析一段 CSS 文本中的 Tailwind v4 指令。
    ///
    /// 只识别 block 形式的 at-rule（`@theme { }`、`@utility name { }`、
    /// `@custom-variant name { }`）与无块形式（`@source "path";`）。
    /// 其余 at-rule 原样留给 [`crate::components::css::StyleSheet`] 处理。
    #[must_use]
    pub fn parse(css: &str) -> Self {
        let mut out = Self::default();
        let bytes = css.as_bytes();
        let mut index = 0usize;
        let mut line = 1usize;

        while index < bytes.len() {
            // 前进到下一个 '@'，同时维护行号。
            while index < bytes.len() && bytes[index] != b'@' {
                if bytes[index] == b'\n' {
                    line += 1;
                }
                index += 1;
            }
            if index >= bytes.len() {
                break;
            }
            let directive_line = line;
            index += 1;
            let name_start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'-')
            {
                index += 1;
            }
            let name = &css[name_start..index];
            // 跳过前导空白。
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                if bytes[index] == b'\n' {
                    line += 1;
                }
                index += 1;
            }

            match name {
                "theme" | "utility" | "custom-variant" => {
                    // 这两种指令后可能有名字（@utility foo），再到 '{'。
                    let header_start = index;
                    let mut scan = index;
                    while scan < bytes.len() && bytes[scan] != b'{' && bytes[scan] != b';' {
                        scan += 1;
                    }
                    let extra = css[header_start..scan].trim().to_owned();
                    if scan >= bytes.len() || bytes[scan] == b';' {
                        out.diagnostics.push(DirectiveDiagnostic {
                            line: directive_line,
                            kind: DiagnosticKind::UnknownDirective,
                            detail: format!("@{name} without a declaration block"),
                        });
                        index = scan.saturating_add(1);
                        continue;
                    }
                    // 扫描匹配的 '}'，支持嵌套。
                    let body_start = scan + 1;
                    let mut depth = 1usize;
                    let mut body_end = body_start;
                    let mut cursor = body_start;
                    while cursor < bytes.len() && depth > 0 {
                        match bytes[cursor] {
                            b'{' => depth += 1,
                            b'}' => depth -= 1,
                            b'\n' => line += 1,
                            _ => {}
                        }
                        cursor += 1;
                        if depth == 0 {
                            body_end = cursor - 1;
                        }
                    }
                    let body = &css[body_start..body_end];
                    out.apply_block(name, &extra, body, directive_line);
                    index = cursor;
                }
                "source" => {
                    // @source "path";  或  @source 'path';
                    let rest_start = index;
                    let mut scan = index;
                    while scan < bytes.len() && bytes[scan] != b';' {
                        if bytes[scan] == b'\n' {
                            line += 1;
                        }
                        scan += 1;
                    }
                    let raw = css[rest_start..scan].trim();
                    let path = raw.trim_matches(|c| c == '"' || c == '\'').trim();
                    if path.is_empty() {
                        out.diagnostics.push(DirectiveDiagnostic {
                            line: directive_line,
                            kind: DiagnosticKind::EmptySource,
                            detail: "@source without a path".to_owned(),
                        });
                    } else {
                        out.sources.push(path.to_owned());
                    }
                    index = scan.saturating_add(1);
                }
                _ => {
                    // 其它 at-rule（@media/@keyframes/@import…）交给 StyleSheet。
                    out.diagnostics.push(DirectiveDiagnostic {
                        line: directive_line,
                        kind: DiagnosticKind::UnknownDirective,
                        detail: format!("@{name} is not a Tailwind v4 directive"),
                    });
                }
            }
        }
        out
    }

    fn apply_block(&mut self, name: &str, extra: &str, body: &str, line: usize) {
        match name {
            "theme" => {
                for (key, value) in parse_declarations(body) {
                    if key.starts_with("--") {
                        self.theme.insert(key, value);
                    } else {
                        self.diagnostics.push(DirectiveDiagnostic {
                            line,
                            kind: DiagnosticKind::UnresolvedThemeValue,
                            detail: format!("'{key}' is not a custom property"),
                        });
                    }
                }
            }
            "utility" => {
                let class = extra.trim();
                if class.is_empty() {
                    self.diagnostics.push(DirectiveDiagnostic {
                        line,
                        kind: DiagnosticKind::EmptyUtility,
                        detail: "@utility without a class name".to_owned(),
                    });
                } else {
                    self.utilities
                        .insert(class.to_owned(), body.trim().to_owned());
                }
            }
            "custom-variant" => {
                let variant = extra.trim();
                if variant.is_empty() {
                    self.diagnostics.push(DirectiveDiagnostic {
                        line,
                        kind: DiagnosticKind::UnknownDirective,
                        detail: "@custom-variant without a name".to_owned(),
                    });
                } else {
                    self.variants
                        .insert(variant.to_owned(), body.trim().to_owned());
                }
            }
            _ => {}
        }
    }

    /// `@theme` 收集到的自定义属性表（键含 `--` 前缀）。
    #[must_use]
    pub const fn theme(&self) -> &BTreeMap<String, String> {
        &self.theme
    }

    /// 按命名空间查主题值，例如 `namespace("color")` 返回所有 `--color-*` 的短名。
    #[must_use]
    pub fn theme_namespace(&self, namespace: &str) -> BTreeMap<String, String> {
        let prefix = format!("--{namespace}-");
        self.theme
            .iter()
            .filter_map(|(key, value)| {
                key.strip_prefix(&prefix)
                    .map(|short| (short.to_owned(), value.clone()))
            })
            .collect()
    }

    /// `@utility` 注册的自定义原子类。
    #[must_use]
    pub const fn utilities(&self) -> &BTreeMap<String, String> {
        &self.utilities
    }

    /// `@custom-variant` 注册的变体。
    #[must_use]
    pub const fn variants(&self) -> &BTreeMap<String, String> {
        &self.variants
    }

    /// `@source` 声明的扫描路径。
    #[must_use]
    pub fn sources(&self) -> &[String] {
        &self.sources
    }

    /// 解析诊断。
    #[must_use]
    pub fn diagnostics(&self) -> &[DirectiveDiagnostic] {
        &self.diagnostics
    }

    /// 是否没有任何指令。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.theme.is_empty()
            && self.utilities.is_empty()
            && self.variants.is_empty()
            && self.sources.is_empty()
    }
}

/// 解析 `prop: value;` 声明列表，忽略注释与空声明。
fn parse_declarations(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw in body.split(';') {
        let line = strip_comments(raw);
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if !key.is_empty() && !value.is_empty() {
            out.push((key.to_owned(), value.to_owned()));
        }
    }
    out
}

/// 去掉 `/* ... */` 与 `//` 行注释。
fn strip_comments(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut prev = '\0';
            for inner in chars.by_ref() {
                if prev == '*' && inner == '/' {
                    break;
                }
                prev = inner;
            }
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'/') {
            break;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_block_collects_custom_properties() {
        let css = r"
@theme {
  --color-brand: #0f172a;
  --radius-card: 12px;
  --spacing-gutter: 1.5rem;
  not-a-property: 4px;
}
";
        let directives = TailwindDirectives::parse(css);
        assert_eq!(
            directives.theme().get("--color-brand").map(String::as_str),
            Some("#0f172a")
        );
        assert_eq!(directives.theme_namespace("color").len(), 1);
        assert_eq!(directives.theme_namespace("radius").len(), 1);
        assert_eq!(directives.theme_namespace("spacing").len(), 1);
        // 非自定义属性被记为诊断而不是被静默接受。
        assert_eq!(directives.diagnostics().len(), 1);
        assert_eq!(
            directives.diagnostics()[0].kind(),
            DiagnosticKind::UnresolvedThemeValue
        );
    }

    #[test]
    fn utility_and_custom_variant_register_bodies() {
        let css = r"
@utility tab-4 { tab-size: 4; }
@utility text-balance { text-wrap: balance; }
@custom-variant hocus { &:hover, &:focus { @slot; } }
";
        let directives = TailwindDirectives::parse(css);
        assert_eq!(directives.utilities().len(), 2);
        assert!(directives.utilities().contains_key("tab-4"));
        assert_eq!(
            directives
                .utilities()
                .get("text-balance")
                .map(String::as_str),
            Some("text-wrap: balance;")
        );
        assert_eq!(directives.variants().len(), 1);
        assert!(directives.variants().contains_key("hocus"));
    }

    #[test]
    fn source_directive_accepts_both_quote_styles() {
        let css = r#"
@source "./src";
@source '../lib';
@source ;
"#;
        let directives = TailwindDirectives::parse(css);
        assert_eq!(directives.sources(), ["./src", "../lib"]);
        assert_eq!(directives.diagnostics().len(), 1);
        assert_eq!(
            directives.diagnostics()[0].kind(),
            DiagnosticKind::EmptySource
        );
    }

    #[test]
    fn other_at_rules_are_left_to_the_stylesheet_parser() {
        let css = "@media (min-width: 600px) { .a { color: red; } }";
        let directives = TailwindDirectives::parse(css);
        assert!(directives.is_empty());
        assert_eq!(directives.diagnostics().len(), 1);
        assert_eq!(
            directives.diagnostics()[0].kind(),
            DiagnosticKind::UnknownDirective
        );
    }

    #[test]
    fn nested_blocks_are_scanned_to_the_matching_brace() {
        let css = r#"
@utility complex {
  .inner { color: red; }
  &:hover { color: blue; }
}
@source "./after";
"#;
        let directives = TailwindDirectives::parse(css);
        assert_eq!(directives.utilities().len(), 1);
        // 嵌套块被正确跳过，后续 @source 仍被解析。
        assert_eq!(directives.sources(), ["./after"]);
    }

    #[test]
    fn comments_are_ignored_inside_theme() {
        let css = r"
@theme {
  /* palette */
  --color-ink: #111; // trailing comment
}
";
        let directives = TailwindDirectives::parse(css);
        assert_eq!(
            directives.theme().get("--color-ink").map(String::as_str),
            Some("#111")
        );
        assert!(directives.diagnostics().is_empty());
    }

    #[test]
    fn directive_without_block_is_reported() {
        let directives = TailwindDirectives::parse("@utility bare;");
        assert_eq!(directives.diagnostics().len(), 1);
        assert_eq!(
            directives.diagnostics()[0].kind(),
            DiagnosticKind::UnknownDirective
        );
    }
}
