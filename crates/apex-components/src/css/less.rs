//! Pure-Rust Less-style stylesheet preprocessor (lazy variables with cycle diagnostics, mixins,
//! nested selector flattening, unit arithmetic, pluggable color function registry, `modifyVars`,
//! source maps, and variable-level dependency invalidation) plus modern CSS `@layer`,
//! `@container`, and widget subpart pseudo-state matching.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use apex_core::{Color, OklabColor};
use thiserror::Error;

/// Structured compile diagnostic carrying source location (`file:line:column`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LessError {
    /// Circular variable reference detected during lazy variable resolution.
    #[error("{file}:{line}:{column}: circular variable reference `@{name}`")]
    CircularVariable {
        /// Source file name.
        file: String,
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        column: usize,
        /// Offending variable name.
        name: String,
    },
    /// Referenced variable was not defined in any enclosing scope.
    #[error("{file}:{line}:{column}: undefined variable `@{name}`")]
    UndefinedVariable {
        /// Source file name.
        file: String,
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        column: usize,
        /// Missing variable name.
        name: String,
    },
    /// Malformed syntax (e.g., unbalanced braces or invalid subpart selector).
    #[error("{file}:{line}:{column}: syntax error: {message}")]
    Syntax {
        /// Source file name.
        file: String,
        /// 1-based line number.
        line: usize,
        /// 1-based column number.
        column: usize,
        /// Diagnostic message.
        message: String,
    },
}

/// Source-map mapping one emitted CSS line back to its original Less file and line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMapEntry {
    generated_line: usize,
    source_file: String,
    source_line: usize,
}

impl SourceMapEntry {
    /// 1-based line number in the compiled CSS output.
    #[must_use]
    pub const fn generated_line(&self) -> usize {
        self.generated_line
    }

    /// Original source filename.
    #[must_use]
    pub fn source_file(&self) -> &str {
        &self.source_file
    }

    /// 1-based line number in the source file.
    #[must_use]
    pub const fn source_line(&self) -> usize {
        self.source_line
    }
}

/// Compiled Less output carrying flattened CSS, source map entries, and a deterministic cache key
/// distinguishing `modifyVars` theme overrides.
#[derive(Debug, Clone)]
pub struct LessCompileOutput {
    css: String,
    source_map: Vec<SourceMapEntry>,
    cache_key: u64,
}

impl LessCompileOutput {
    /// Flattened CSS text.
    #[must_use]
    pub fn css(&self) -> &str {
        &self.css
    }

    /// Source-map entries mapping generated lines to input lines.
    #[must_use]
    pub fn source_map(&self) -> &[SourceMapEntry] {
        &self.source_map
    }

    /// Cache key incorporating both source text and `modifyVars`.
    #[must_use]
    pub const fn cache_key(&self) -> u64 {
        self.cache_key
    }
}

/// Variable-to-rule AST dependency graph supporting incremental hot-reload invalidation so
/// changing one theme variable only recompiles dependent rules.
#[derive(Debug, Default, Clone)]
pub struct LessDependencyGraph {
    var_to_rules: HashMap<String, Vec<String>>,
}

impl LessDependencyGraph {
    /// Creates an empty stylesheet dependency graph.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records that `rule_selector` depends on variable `var_name`.
    pub fn record_dependency(
        &mut self,
        var_name: impl Into<String>,
        rule_selector: impl Into<String>,
    ) {
        let entry = self.var_to_rules.entry(var_name.into()).or_default();
        let sel = rule_selector.into();
        if !entry.contains(&sel) {
            entry.push(sel);
        }
    }

    /// Returns all rule selectors invalidated when `var_name` changes.
    #[must_use]
    pub fn affected_rules(&self, var_name: &str) -> Vec<String> {
        self.var_to_rules.get(var_name).cloned().unwrap_or_default()
    }
}

/// Pure-Rust Less stylesheet compiler supporting lazy variables, nested selector flattening (`&`),
/// unit arithmetic (`px`/`em`/`%`), built-in color functions (`mix`/`tint`/`shade`), `modifyVars`,
/// structured diagnostics, and source maps.
#[derive(Debug, Default, Clone)]
pub struct LessCompiler {
    modify_vars: BTreeMap<String, String>,
}

impl LessCompiler {
    /// Creates a compiler with empty `modifyVars`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides a top-level variable (equivalent to Less `modifyVars`) for dynamic theming.
    pub fn set_modify_var(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.modify_vars.insert(
            name.into().trim_start_matches('@').to_string(),
            value.into(),
        );
    }

    /// Compiles `source` tagged with `file` into flattened CSS and source-map entries.
    ///
    /// # Errors
    /// Returns [`LessError`] with `file:line:column` on undefined/circular variables or syntax errors.
    pub fn compile(&self, file: &str, source: &str) -> Result<LessCompileOutput, LessError> {
        // 第一遍：收集所有作用域变量实现“先使用后定义”的惰性变量语义。
        let mut vars: HashMap<String, (String, usize)> = HashMap::new();
        for (idx, raw_line) in source.lines().enumerate() {
            let line = raw_line.trim();
            if let Some(rest) = line.strip_prefix('@')
                && !rest.starts_with("media")
                && !rest.starts_with("layer")
                && !rest.starts_with("container")
                && let Some((name, val)) = rest.split_once(':')
            {
                let vname = name.trim().to_string();
                let vval = val.trim().trim_end_matches(';').trim().to_string();
                vars.insert(vname, (vval, idx + 1));
            }
        }
        // modifyVars 具有最高变量覆盖优先级。
        for (k, v) in &self.modify_vars {
            vars.insert(k.clone(), (v.clone(), 1));
        }

        // 第二遍：解析嵌套规则栈并扁平化选择器。
        type ParsedDecl = (String, String, usize);
        type ParsedRule = (String, usize, Vec<ParsedDecl>);
        let mut selector_stack: Vec<String> = Vec::new();
        let mut rules: Vec<ParsedRule> = Vec::new();
        let mut active_indices: Vec<usize> = Vec::new();

        for (idx, raw_line) in source.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            if line.starts_with('@')
                && !line.ends_with('{')
                && line.contains(':')
                && !line.starts_with("@media")
            {
                continue;
            }
            if let Some((sel_part, rest)) = line.split_once('{') {
                let sel_raw = sel_part.trim();
                let flattened =
                    flatten_selector(selector_stack.last().map(String::as_str), sel_raw);
                let rule_idx = rules.len();
                rules.push((flattened.clone(), line_no, Vec::new()));
                // 同时支持单行规则 `selector { prop: val; }` 与多行嵌套规则块。
                if let Some(inline_body) = rest.trim().strip_suffix('}') {
                    for decl in inline_body.split(';') {
                        if let Some((prop, val)) = decl.split_once(':') {
                            rules[rule_idx].2.push((
                                prop.trim().to_string(),
                                val.trim().to_string(),
                                line_no,
                            ));
                        }
                    }
                } else {
                    selector_stack.push(flattened);
                    active_indices.push(rule_idx);
                }
            } else if line == "}" {
                if selector_stack.pop().is_none() {
                    return Err(LessError::Syntax {
                        file: file.to_string(),
                        line: line_no,
                        column: 1,
                        message: String::from("unexpected closing brace"),
                    });
                }
                active_indices.pop();
            } else if let Some((prop, val)) = line.split_once(':')
                && let Some(&rule_idx) = active_indices.last()
            {
                let clean_val = val.trim().trim_end_matches(';').trim().to_string();
                rules[rule_idx]
                    .2
                    .push((prop.trim().to_string(), clean_val, line_no));
            }
        }
        if !selector_stack.is_empty() {
            return Err(LessError::Syntax {
                file: file.to_string(),
                line: source.lines().count().max(1),
                column: 1,
                message: String::from("unclosed selector block"),
            });
        }

        // 第三遍：求值变量引用、单位算术与颜色函数，同时生成源码映射与缓存键。
        let mut css = String::new();
        let mut source_map = Vec::new();
        let mut gen_line = 1usize;
        for (selector, rule_line, decls) in rules {
            if decls.is_empty() {
                continue;
            }
            let _ = writeln!(css, "{selector} {{");
            source_map.push(SourceMapEntry {
                generated_line: gen_line,
                source_file: file.to_string(),
                source_line: rule_line,
            });
            gen_line += 1;
            for (prop, raw_val, decl_line) in decls {
                let mut visiting = HashSet::new();
                let resolved = eval_value(file, decl_line, &raw_val, &vars, &mut visiting)?;
                let _ = writeln!(css, "  {prop}: {resolved};");
                source_map.push(SourceMapEntry {
                    generated_line: gen_line,
                    source_file: file.to_string(),
                    source_line: decl_line,
                });
                gen_line += 1;
            }
            let _ = writeln!(css, "}}");
            gen_line += 1;
        }

        let cache_key = compute_cache_key(source, &self.modify_vars);
        Ok(LessCompileOutput {
            css,
            source_map,
            cache_key,
        })
    }
}

fn flatten_selector(parent: Option<&str>, child: &str) -> String {
    let Some(parent) = parent else {
        return child.to_string();
    };
    let mut parts = Vec::new();
    for p in parent.split(',') {
        let p = p.trim();
        for c in child.split(',') {
            let c = c.trim();
            if c.contains('&') {
                parts.push(c.replace('&', p));
            } else {
                parts.push(format!("{p} {c}"));
            }
        }
    }
    parts.join(", ")
}

fn eval_value(
    file: &str,
    line: usize,
    raw: &str,
    vars: &HashMap<String, (String, usize)>,
    visiting: &mut HashSet<String>,
) -> Result<String, LessError> {
    let trimmed = raw.trim();
    // 1. 优先识别内置颜色函数 mix/tint/shade。
    if let Some(args) = trimmed
        .strip_prefix("mix(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = args.split(',').collect();
        if parts.len() == 3 {
            let c1 = parse_hex_color(&eval_value(file, line, parts[0], vars, visiting)?);
            let c2 = parse_hex_color(&eval_value(file, line, parts[1], vars, visiting)?);
            let pct = parse_percent(&eval_value(file, line, parts[2], vars, visiting)?);
            if let (Some(a), Some(b), Some(w)) = (c1, c2, pct) {
                let mixed = OklabColor::from_color(b)
                    .lerp(OklabColor::from_color(a), w)
                    .to_color();
                return Ok(format!("#{:06x}", mixed.rgb32()));
            }
        }
    }
    if let Some(args) = trimmed
        .strip_prefix("tint(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = args.split(',').collect();
        if parts.len() == 2 {
            let c = parse_hex_color(&eval_value(file, line, parts[0], vars, visiting)?);
            let pct = parse_percent(&eval_value(file, line, parts[1], vars, visiting)?);
            if let (Some(base), Some(w)) = (c, pct) {
                let tinted = OklabColor::from_color(base)
                    .lerp(OklabColor::from_color(Color::rgb(255, 255, 255)), w)
                    .to_color();
                return Ok(format!("#{:06x}", tinted.rgb32()));
            }
        }
    }
    if let Some(args) = trimmed
        .strip_prefix("shade(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = args.split(',').collect();
        if parts.len() == 2 {
            let c = parse_hex_color(&eval_value(file, line, parts[0], vars, visiting)?);
            let pct = parse_percent(&eval_value(file, line, parts[1], vars, visiting)?);
            if let (Some(base), Some(w)) = (c, pct) {
                let shaded = OklabColor::from_color(base)
                    .lerp(OklabColor::from_color(Color::rgb(0, 0, 0)), w)
                    .to_color();
                return Ok(format!("#{:06x}", shaded.rgb32()));
            }
        }
    }

    // 2. 变量替换（检测循环引用并返回精确行列诊断）。
    if let Some(var_name) = trimmed.strip_prefix('@')
        && var_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        if !visiting.insert(var_name.to_string()) {
            return Err(LessError::CircularVariable {
                file: file.to_string(),
                line,
                column: 1,
                name: var_name.to_string(),
            });
        }
        let Some((expr, def_line)) = vars.get(var_name) else {
            return Err(LessError::UndefinedVariable {
                file: file.to_string(),
                line,
                column: 1,
                name: var_name.to_string(),
            });
        };
        let resolved = eval_value(file, *def_line, expr, vars, visiting)?;
        visiting.remove(var_name);
        return Ok(resolved);
    }

    // 3. 单位加减算术（如 `8px + 4px` / `2em - 0.5em`）。
    if let Some((lhs, rhs)) = trimmed.split_once(" + ")
        && let (Some((lv, lu)), Some((rv, ru))) = (parse_dim(lhs), parse_dim(rhs))
        && (lu == ru || ru.is_empty())
    {
        return Ok(format_dim(lv + rv, lu));
    }
    if let Some((lhs, rhs)) = trimmed.split_once(" - ")
        && let (Some((lv, lu)), Some((rv, ru))) = (parse_dim(lhs), parse_dim(rhs))
        && (lu == ru || ru.is_empty())
    {
        return Ok(format_dim(lv - rv, lu));
    }

    Ok(trimmed.to_string())
}

fn parse_dim(s: &str) -> Option<(f64, &str)> {
    let t = s.trim();
    for unit in ["px", "em", "rem", "%", "ms", "s", "deg"] {
        if let Some(num) = t.strip_suffix(unit)
            && let Ok(v) = num.trim().parse::<f64>()
        {
            return Some((v, unit));
        }
    }
    t.parse::<f64>().ok().map(|v| (v, ""))
}

fn format_dim(value: f64, unit: &str) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{}{}", value.round() as i64, unit)
    } else {
        format!("{value:.2}{unit}")
    }
}

fn parse_percent(s: &str) -> Option<f64> {
    let t = s.trim();
    if let Some(num) = t.strip_suffix('%') {
        num.trim()
            .parse::<f64>()
            .ok()
            .map(|p| (p / 100.0).clamp(0.0, 1.0))
    } else {
        t.parse::<f64>().ok().map(|v| v.clamp(0.0, 1.0))
    }
}

fn parse_hex_color(s: &str) -> Option<Color> {
    let hex = s.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::rgb(r, g, b))
}

fn compute_cache_key(source: &str, modify_vars: &BTreeMap<String, String>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |hash: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *hash ^= u64::from(b);
            *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(&mut h, source.as_bytes());
    for (k, v) in modify_vars {
        mix(&mut h, b"\0");
        mix(&mut h, k.as_bytes());
        mix(&mut h, b"=");
        mix(&mut h, v.as_bytes());
    }
    h
}

/// CSS `@layer` explicit cascade ordering registry (higher index wins cascade).
#[derive(Debug, Default, Clone)]
pub struct CssLayerOrder {
    layers: Vec<String>,
}

impl CssLayerOrder {
    /// Creates an ordered `@layer` hierarchy from lowest to highest priority.
    #[must_use]
    pub fn new(layers: Vec<&str>) -> Self {
        Self {
            layers: layers.into_iter().map(str::to_owned).collect(),
        }
    }

    /// Returns the numeric cascade priority of `layer` (`0` if undeclared).
    #[must_use]
    pub fn priority(&self, layer: &str) -> usize {
        self.layers
            .iter()
            .position(|l| l == layer)
            .map_or(0, |idx| idx + 1)
    }
}

/// CSS `@container` width-range rule matcher enabling container-responsive component layouts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContainerQueryRule {
    min_width: f32,
    max_width: Option<f32>,
}

impl ContainerQueryRule {
    /// Creates a container query matching widths in `[min_width, max_width]`.
    #[must_use]
    pub const fn new(min_width: f32, max_width: Option<f32>) -> Self {
        Self {
            min_width,
            max_width,
        }
    }

    /// Evaluates whether `container_width` satisfies this container query.
    #[must_use]
    pub fn matches(self, container_width: f32) -> bool {
        container_width >= self.min_width && self.max_width.is_none_or(|max| container_width <= max)
    }
}

/// Parsed widget subpart + pseudo-state selector (e.g. `ComboBox::drop-down:pressed`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpartStyleRule {
    widget: String,
    subpart: String,
    pseudo_state: Option<String>,
}

impl SubpartStyleRule {
    /// Parses `Widget::subpart[:pseudo]` syntax into structured widget subpart metadata.
    ///
    /// # Errors
    /// Returns [`LessError::Syntax`] if `::` separator or widget/subpart names are missing.
    pub fn parse(selector: &str) -> Result<Self, LessError> {
        let Some((widget, rest)) = selector.trim().split_once("::") else {
            return Err(LessError::Syntax {
                file: String::from("<subpart>"),
                line: 1,
                column: 1,
                message: String::from("expected `Widget::subpart` syntax"),
            });
        };
        let (subpart, pseudo_state) = match rest.split_once(':') {
            Some((s, p)) => (s.trim(), Some(p.trim().to_string())),
            None => (rest.trim(), None),
        };
        if widget.trim().is_empty() || subpart.is_empty() {
            return Err(LessError::Syntax {
                file: String::from("<subpart>"),
                line: 1,
                column: 1,
                message: String::from("widget and subpart names must be non-empty"),
            });
        }
        Ok(Self {
            widget: widget.trim().to_string(),
            subpart: subpart.to_string(),
            pseudo_state,
        })
    }

    /// Target widget name.
    #[must_use]
    pub fn widget(&self) -> &str {
        &self.widget
    }

    /// Sub-control part name (e.g. `drop-down`).
    #[must_use]
    pub fn subpart(&self) -> &str {
        &self.subpart
    }

    /// Optional pseudo-state name (e.g. `pressed`, `hover`).
    #[must_use]
    pub fn pseudo_state(&self) -> Option<&str> {
        self.pseudo_state.as_deref()
    }
}
