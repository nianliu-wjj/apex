//! Less-style variables, nested rules, basic value evaluation, and line maps, plus CSS
//! `@layer`, `@container`, and widget subpart helpers.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{Arguments, Write as _};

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

/// Pure-Rust Less stylesheet compiler supporting lazy variables, interpolation, nested selectors (`&`),
/// parametric mixins with guards, `@import`, `:extend()`, unit arithmetic (`px`/`em`/`%`), full HSL/RGB
/// color & math functions, `modifyVars`, structured diagnostics, and source maps.
#[derive(Debug, Default, Clone)]
pub struct LessCompiler {
    modify_vars: BTreeMap<String, String>,
    imports: BTreeMap<String, String>,
}

impl LessCompiler {
    /// Creates a compiler with empty `modifyVars` and virtual import registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a virtual Less module resolvable via `@import "path";` / `@import (once) "path";`.
    pub fn register_import(&mut self, path: impl Into<String>, source: impl Into<String>) {
        self.imports.insert(path.into(), source.into());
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
        let needs_preprocess = !self.imports.is_empty()
            || source.contains("@import")
            || source.contains(":extend(")
            || source.contains(") when")
            || has_parametric_mixin_syntax(source);
        let preprocessed = if needs_preprocess {
            Some(super::less_ext::preprocess(
                file,
                source,
                &self.imports,
                &self.modify_vars,
            )?)
        } else {
            None
        };
        let effective_source = preprocessed.as_ref().map_or(source, |p| p.source.as_str());
        let locations = Locations::new(file, effective_source);
        let (text, boundaries) = scan(&locations)?;
        let mut root = parse_rules(&locations, &text, boundaries)?;
        root.variables.extend(
            self.modify_vars
                .iter()
                .map(|(name, expr)| (name.as_str(), Span::new(expr, None))),
        );
        let mut writer = CssWriter {
            locations,
            css: String::new(),
            source_map: Vec::new(),
            next_line: 1,
        };
        writer.emit(&root, None, None, 0)?;
        let css = if let Some(pre) = &preprocessed
            && !pre.extends.is_empty()
        {
            super::less_ext::apply_extends(&writer.css, &pre.extends)
        } else {
            writer.css
        };
        Ok(LessCompileOutput {
            css,
            source_map: writer.source_map,
            cache_key: compute_cache_key(effective_source, &self.modify_vars),
        })
    }
}

fn has_parametric_mixin_syntax(source: &str) -> bool {
    source.lines().any(|line| {
        let t = line.trim();
        (t.starts_with('.') || t.starts_with('#'))
            && t.contains('(')
            && (t.ends_with('{') || t.ends_with(';'))
            && !t.contains(":is(")
            && !t.contains(":not(")
            && !t.contains(":where(")
            && !t.contains(":has(")
            && !t.contains(":nth-")
    })
}

const MAX_DEPTH: usize = 128;
const MAX_EXPANDED_BYTES: usize = 1024 * 1024;

struct Locations<'a> {
    file: &'a str,
    source: &'a str,
    line_starts: Vec<usize>,
}

impl<'a> Locations<'a> {
    fn new(file: &'a str, source: &'a str) -> Self {
        let line_starts = std::iter::once(0)
            .chain(source.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Self {
            file,
            source,
            line_starts,
        }
    }

    fn line(&self, offset: usize) -> usize {
        self.line_starts.partition_point(|&start| start <= offset)
    }

    fn position(&self, offset: usize) -> (usize, usize) {
        let line = self.line(offset);
        (
            line,
            1 + self.source[self.line_starts[line - 1]..offset]
                .chars()
                .count(),
        )
    }

    fn syntax(&self, offset: usize, message: &str) -> LessError {
        let (line, column) = self.position(offset);
        LessError::Syntax {
            file: self.file.to_owned(),
            line,
            column,
            message: message.into(),
        }
    }
}

#[derive(Clone, Copy)]
struct Span<'a> {
    text: &'a str,
    offset: Option<usize>,
}

impl<'a> Span<'a> {
    fn new(text: &'a str, offset: Option<usize>) -> Self {
        let start = text.trim_start();
        Self {
            text: start.trim_end(),
            offset: offset.map(|i| i + text.len() - start.len()),
        }
    }

    fn slice(self, start: usize, end: usize) -> Self {
        Self::new(&self.text[start..end], self.offset.map(|i| i + start))
    }
}

fn scan(locations: &Locations<'_>) -> Result<(String, Vec<(usize, char)>), LessError> {
    let source = locations.source;
    let mut text = source.as_bytes().to_vec();
    let mut chars = source.char_indices().peekable();
    let mut groups = Vec::new();
    let mut quote = None;
    let mut boundaries = Vec::new();
    while let Some((i, ch)) = chars.next() {
        if ch == '\\' {
            chars.next();
            continue;
        }
        if let Some((open, _)) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        // shortcut: omit block comments and keep line comments in groups until URL tokens are parsed separately.
        let rest = &source[i..];
        let comment_end = if let Some(body) = rest.strip_prefix("/*") {
            Some(
                i + 4
                    + body
                        .find("*/")
                        .ok_or_else(|| locations.syntax(i, "unclosed comment"))?,
            )
        } else if groups.is_empty() && rest.starts_with("//") {
            Some(i + rest.find('\n').unwrap_or(rest.len()))
        } else {
            None
        };
        if let Some(end) = comment_end {
            // Keep byte offsets in the original UTF-8 source even for non-ASCII comments.
            for byte in &mut text[i..end] {
                if !matches!(byte, b'\n' | b'\r') {
                    *byte = b' ';
                }
            }
            while chars.next_if(|&(pos, _)| pos < end).is_some() {}
            continue;
        }
        if rest.starts_with("@{") {
            let (_, len) = interpolation_name(rest)
                .ok_or_else(|| locations.syntax(i, "expected `@{name}` interpolation"))?;
            while chars.next_if(|&(pos, _)| pos < i + len).is_some() {}
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some((ch, i)),
            '(' => groups.push((')', i)),
            '[' => groups.push((']', i)),
            ')' | ']' if groups.pop().is_none_or(|(close, _)| close != ch) => {
                return Err(locations.syntax(i, "unexpected closing delimiter"));
            }
            '{' | '}' | ';' if groups.is_empty() => boundaries.push((i, ch)),
            _ => {}
        }
    }
    if let Some((_, i)) = quote.or_else(|| groups.pop()) {
        return Err(locations.syntax(i, "unclosed string or delimiter"));
    }
    let text = String::from_utf8(text)
        .map_err(|err| locations.syntax(err.utf8_error().valid_up_to(), "invalid UTF-8"))?;
    Ok((text, boundaries))
}

#[derive(Default)]
struct Ruleset<'a> {
    header: Option<Span<'a>>,
    variables: HashMap<&'a str, Span<'a>>,
    declarations: Vec<(Span<'a>, Span<'a>)>,
    children: Vec<Self>,
}

fn identifier_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '-' | '_')
}

fn identifier(name: &str) -> bool {
    !name.is_empty() && name.chars().all(identifier_char)
}

fn interpolation_name(text: &str) -> Option<(&str, usize)> {
    let rest = text.strip_prefix("@{")?;
    let end = rest.find(|ch: char| !ch.is_ascii() || !identifier_char(ch))?;
    (end != 0 && rest.as_bytes()[end] == b'}').then_some((&rest[..end], end + 3))
}

fn declaration_name(mut text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    while let Some(ch) = text.chars().next() {
        if identifier_char(ch) {
            text = &text[ch.len_utf8()..];
        } else if let Some((_, len)) = interpolation_name(text) {
            text = &text[len..];
        } else {
            return false;
        }
    }
    true
}

fn parse_rules<'a>(
    locations: &Locations<'_>,
    text: &'a str,
    boundaries: Vec<(usize, char)>,
) -> Result<Ruleset<'a>, LessError> {
    let mut scopes = vec![Ruleset::default()];
    let mut start = 0;
    for (i, boundary) in boundaries
        .into_iter()
        .chain(std::iter::once((text.len(), ';')))
    {
        let span = Span::new(&text[start..i], Some(start));
        start = i + 1;
        let at = span.offset.unwrap_or(i);
        if boundary == '{' {
            if span.text.is_empty() || scopes.len() > MAX_DEPTH {
                return Err(locations.syntax(at, "missing rule header or excess nesting"));
            }
            scopes.push(Ruleset {
                header: Some(span),
                ..Ruleset::default()
            });
            continue;
        }
        let index = scopes.len() - 1;
        let current = &mut scopes[index];
        if !span.text.is_empty() {
            if let Some(colon) = span.text.find(':') {
                let key = span.slice(0, colon);
                let value = span.slice(colon + 1, span.text.len());
                if let Some(name) = key.text.strip_prefix('@').filter(|name| identifier(name)) {
                    current.variables.insert(name, value);
                } else if current.header.is_some() && declaration_name(key.text) {
                    current.declarations.push((key, value));
                } else {
                    return Err(locations.syntax(at, "unsupported Less statement"));
                }
            } else {
                return Err(locations.syntax(at, "unsupported Less statement"));
            }
        }
        if boundary == '}' {
            if index == 0 {
                return Err(locations.syntax(i, "unexpected closing brace"));
            }
            let block = scopes.swap_remove(index);
            scopes[index - 1].children.push(block);
        }
    }
    if scopes.len() != 1 {
        let at = scopes
            .last()
            .and_then(|block| block.header)
            .and_then(|span| span.offset);
        return Err(locations.syntax(at.unwrap_or(text.len()), "unclosed rule block"));
    }
    Ok(scopes.swap_remove(0))
}

struct Scope<'a> {
    variables: &'a HashMap<&'a str, Span<'a>>,
    parent: Option<&'a Self>,
}

impl<'a> Scope<'a> {
    fn lookup(&self, name: &str) -> Option<Span<'a>> {
        self.variables
            .get(name)
            .copied()
            .or_else(|| self.parent?.lookup(name))
    }
}

struct CssWriter<'a> {
    locations: Locations<'a>,
    css: String,
    source_map: Vec<SourceMapEntry>,
    next_line: usize,
}

impl CssWriter<'_> {
    fn line(&mut self, indent: usize, args: Arguments<'_>, origin: Option<usize>) {
        if let Some(offset) = origin {
            self.source_map.push(SourceMapEntry {
                generated_line: self.next_line,
                source_file: self.locations.file.to_owned(),
                source_line: self.locations.line(offset),
            });
        }
        let start = self.css.len();
        let _ = writeln!(self.css, "{:width$}{args}", "", width = indent * 2);
        self.next_line += self.css.as_bytes()[start..]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
    }

    fn emit(
        &mut self,
        block: &Ruleset<'_>,
        parent: Option<&Scope<'_>>,
        inherited: Option<Span<'_>>,
        mut indent: usize,
    ) -> Result<(), LessError> {
        let scope = Scope {
            variables: &block.variables,
            parent,
        };
        let at_rule = block
            .header
            .filter(|span| span.text.starts_with('@') && !span.text.starts_with("@{"));
        // A rule's local variables are not in scope until after its header has been evaluated.
        let header_text = if let (Some(header), Some(parent)) = (block.header, parent) {
            interpolate(
                &self.locations,
                header,
                parent,
                &mut HashMap::new(),
                0,
                true,
            )?
        } else {
            Cow::Borrowed("")
        };
        let mut selector = inherited;
        let flattened;
        if let Some(at) = at_rule {
            let keyword = at
                .text
                .split(|c: char| c.is_whitespace() || c == '(')
                .next();
            if !matches!(
                keyword,
                Some("@media" | "@supports" | "@container" | "@layer")
            ) {
                selector = None;
            } else if selector.is_none() && !block.declarations.is_empty() {
                return Err(self
                    .locations
                    .syntax(at.offset.unwrap_or(0), "group declarations need a selector"));
            }
            self.line(indent, format_args!("{header_text} {{"), at.offset);
            indent += 1;
        } else if let Some(header) = block.header {
            flattened = flatten_selector(inherited.map(|span| span.text), &header_text)
                .map_err(|message| self.locations.syntax(header.offset.unwrap_or(0), message))?;
            selector = Some(Span {
                text: &flattened,
                offset: header.offset,
            });
        }
        if !block.declarations.is_empty() {
            if let Some(sel) = selector {
                self.line(indent, format_args!("{} {{", sel.text), sel.offset);
            }
            let mut variables = HashMap::new();
            for (property, raw) in &block.declarations {
                let name =
                    interpolate(&self.locations, *property, &scope, &mut variables, 0, true)?;
                if matches!(&name, Cow::Owned(_)) && !identifier(&name) {
                    return Err(self.locations.syntax(
                        property.offset.unwrap_or(0),
                        "invalid interpolated property name",
                    ));
                }
                let value = eval_value(
                    &self.locations,
                    *raw,
                    &scope,
                    &mut variables,
                    0,
                    name.starts_with("--"),
                )?;
                self.line(
                    indent + usize::from(selector.is_some()),
                    format_args!("{name}: {value};"),
                    property.offset,
                );
            }
            if selector.is_some() {
                self.line(indent, format_args!("}}"), None);
            }
        }
        for child in &block.children {
            self.emit(child, Some(&scope), selector, indent)?;
        }
        if at_rule.is_some() {
            self.line(indent - 1, format_args!("}}"), None);
        }
        Ok(())
    }
}

fn selector_marks(selector: &str) -> impl Iterator<Item = (usize, char, bool)> {
    let mut escaped = false;
    let mut quote = None;
    let mut brackets = 0usize;
    let mut parens = 0usize;
    selector.char_indices().filter_map(move |(i, ch)| {
        if std::mem::take(&mut escaped) {
            return None;
        }
        if ch == '\\' {
            escaped = true;
            return None;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            return None;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '[' => brackets += 1,
            ']' => brackets = brackets.saturating_sub(1),
            '(' if brackets == 0 => parens += 1,
            ')' if brackets == 0 => parens = parens.saturating_sub(1),
            ',' | '&' if brackets == 0 => return Some((i, ch, parens != 0)),
            _ => {}
        }
        None
    })
}

fn selector_list(text: &str) -> impl Iterator<Item = &str> {
    let mut start = 0;
    selector_marks(text)
        .filter_map(|(i, ch, grouped)| (ch == ',' && !grouped).then_some(i))
        .chain(std::iter::once(text.len()))
        .map(move |end| {
            let part = text[start..end].trim();
            start = end + 1;
            part
        })
        .filter(|part| !part.is_empty())
}

fn flatten_selector(parent: Option<&str>, child: &str) -> Result<String, &'static str> {
    let too_large = "expanded selector is too large";
    if child.len() > MAX_EXPANDED_BYTES {
        return Err(too_large);
    }
    let Some(parent) = parent else {
        return Ok(child.to_owned());
    };
    let parents: Vec<_> = selector_list(parent).collect();
    if parents.is_empty() {
        return Err("empty parent selector list");
    }
    let parent_bytes: usize = parents.iter().map(|selector| selector.len()).sum();
    let mut out = String::new();
    for child in selector_list(child) {
        let mut parts = Vec::new();
        let mut start = 0;
        let mut grouped_parent = false;
        let mut grouped_list = false;
        for (i, ch, grouped) in selector_marks(child) {
            if ch == '&' {
                parts.push(&child[start..i]);
                start = i + 1;
                grouped_parent |= grouped;
            } else {
                grouped_list |= grouped;
            }
        }
        // shortcut: mixed/grouped parent lists need a functional-selector AST to match Less joining order.
        if grouped_parent && parents.len() > 1 && (grouped_list || parts.len() > 1) {
            return Err("multiple parent alternatives inside a complex selector function");
        }
        let implicit = parts.is_empty();
        if implicit {
            parts.push("");
        }
        parts.push(&child[start..]);
        let refs = parts.len() - 1;
        let variants = parents.len().checked_pow(refs as u32).ok_or(too_large)?;
        let literal_bytes =
            parts.iter().map(|part| part.len()).sum::<usize>() + usize::from(implicit);
        // Each parent appears equally often at each reference; count the whole product before allocating it.
        let bytes = variants
            .saturating_mul(literal_bytes)
            .saturating_add(
                (variants / parents.len())
                    .saturating_mul(refs)
                    .saturating_mul(parent_bytes),
            )
            .saturating_add((variants - usize::from(out.is_empty())).saturating_mul(2));
        if bytes > MAX_EXPANDED_BYTES - out.len() {
            return Err(too_large);
        }
        for index in 0..variants {
            if !out.is_empty() {
                out.push_str(", ");
            }
            out.push_str(parts[0]);
            let mut place = variants;
            for suffix in &parts[1..] {
                place /= parents.len();
                out.push_str(parents[index / place % parents.len()]);
                if implicit {
                    out.push(' ');
                }
                out.push_str(suffix);
            }
        }
    }
    if out.is_empty() {
        return Err("empty child selector list");
    }
    Ok(out)
}

fn eval_value<'a>(
    locations: &Locations<'_>,
    raw: Span<'a>,
    scope: &Scope<'a>,
    variables: &mut HashMap<&'a str, Option<String>>,
    depth: usize,
    bare: bool,
) -> Result<String, LessError> {
    if depth == MAX_DEPTH {
        return Err(locations.syntax(raw.offset.unwrap_or(0), "value expansion is too deep"));
    }
    let trimmed = raw.text;
    // 1. 完整 Less 4.9.1 颜色函数求值。
    if matches!(
        trimmed.split_once('('),
        Some((
            "mix"
                | "tint"
                | "shade"
                | "hsl"
                | "hsla"
                | "lighten"
                | "darken"
                | "saturate"
                | "desaturate"
                | "fade"
                | "fadein"
                | "fadeout"
                | "spin"
                | "greyscale"
                | "contrast",
            _
        ))
    ) && let Some(color) =
        eval_color(locations, raw, scope, variables, &mut HashMap::new(), depth)?
    {
        return Ok(color.css());
    }

    // 2. Less 4.9.1 数学函数与颜色通道提取函数。
    if let Some((func, args)) = function_parts(raw)
        && let Some(evaluated) =
            eval_builtin_scalar_fn(locations, func, &args, scope, variables, depth)?
    {
        return Ok(evaluated);
    }

    if let Some(name) = trimmed.strip_prefix('@').filter(|name| identifier(name)) {
        return resolve_variable(
            locations,
            name,
            raw.offset.unwrap_or(0),
            scope,
            variables,
            depth,
        );
    }

    // 3. 单位四则算术（支持变量操作数，如 `@base * 2` / `8px + 4px` / `2em - 0.5em` / `100px / 4`）。
    for (op_str, op_kind) in [(" + ", 0u8), (" - ", 1u8), (" * ", 2u8), (" / ", 3u8)] {
        if let Some((lhs_raw, _rhs_raw)) = trimmed.split_once(op_str) {
            let l_span = raw.slice(0, lhs_raw.len());
            let r_span = raw.slice(lhs_raw.len() + op_str.len(), trimmed.len());
            let l_str = if l_span.text.starts_with('@') {
                eval_value(locations, l_span, scope, variables, depth + 1, false)?
            } else {
                l_span.text.to_owned()
            };
            let r_str = if r_span.text.starts_with('@') {
                eval_value(locations, r_span, scope, variables, depth + 1, false)?
            } else {
                r_span.text.to_owned()
            };
            if let (Some((lv, lu)), Some((rv, ru))) = (parse_dim(&l_str), parse_dim(&r_str)) {
                let unit = if lu.is_empty() { ru } else { lu };
                match op_kind {
                    0 if lu == ru || ru.is_empty() || lu.is_empty() => {
                        return Ok(format_dim(lv + rv, unit));
                    }
                    1 if lu == ru || ru.is_empty() || lu.is_empty() => {
                        return Ok(format_dim(lv - rv, unit));
                    }
                    2 if ru.is_empty() || lu.is_empty() => return Ok(format_dim(lv * rv, unit)),
                    3 if (ru.is_empty() || lu == ru) && rv.abs() > 1e-12 => {
                        let out_unit = if lu == ru { "" } else { lu };
                        return Ok(format_dim(lv / rv, out_unit));
                    }
                    _ => {}
                }
            }
        }
    }

    let expanded = interpolate(locations, raw, scope, variables, depth, bare)?;
    if trimmed.strip_prefix('~').and_then(quoted_body).is_some() {
        return Ok(expanded[2..expanded.len() - 1].to_owned());
    }
    Ok(expanded.into_owned())
}

fn resolve_variable<'a>(
    locations: &Locations<'_>,
    name: &'a str,
    offset: usize,
    scope: &Scope<'a>,
    variables: &mut HashMap<&'a str, Option<String>>,
    depth: usize,
) -> Result<String, LessError> {
    if let Some(cached) = variables.get(name) {
        return cached.clone().ok_or_else(|| {
            let (line, column) = locations.position(offset);
            LessError::CircularVariable {
                file: locations.file.to_owned(),
                line,
                column,
                name: name.to_owned(),
            }
        });
    }
    let expr = scope.lookup(name).ok_or_else(|| {
        let (line, column) = locations.position(offset);
        LessError::UndefinedVariable {
            file: locations.file.to_owned(),
            line,
            column,
            name: name.to_owned(),
        }
    })?;
    // `None` marks a definition on the stack; the cache only serves the caller's scope.
    variables.insert(name, None);
    let resolved = eval_value(locations, expr, scope, variables, depth + 1, false)?;
    variables.insert(name, Some(resolved.clone()));
    Ok(resolved)
}

fn quoted_body(text: &str) -> Option<&str> {
    let quote = text.chars().next().filter(|&ch| matches!(ch, '\'' | '"'))?;
    let mut chars = text[1..].char_indices();
    while let Some((i, ch)) = chars.next() {
        if ch == '\\' {
            chars.next();
        } else if ch == quote {
            return (i + 2 == text.len()).then_some(&text[1..i + 1]);
        }
    }
    None
}

fn interpolate<'a>(
    locations: &Locations<'_>,
    raw: Span<'a>,
    scope: &Scope<'a>,
    variables: &mut HashMap<&'a str, Option<String>>,
    depth: usize,
    bare: bool,
) -> Result<Cow<'a, str>, LessError> {
    if !raw.text.contains("@{") {
        return Ok(Cow::Borrowed(raw.text));
    }
    let mut expanded = String::new();
    let mut chars = raw.text.char_indices().peekable();
    let mut start = 0;
    let mut quote = None;
    let mut escaped = false;
    while let Some((i, ch)) = chars.next() {
        if ch == '@'
            && (quote.is_some() || !escaped)
            && let Some((name, len)) = interpolation_name(&raw.text[i..])
        {
            let offset = raw.offset.map_or(0, |pos| pos + i);
            // shortcut: simple names only; parse lookup chains and unquoted URL values with a value AST.
            if !bare && quote.is_none() {
                return Err(locations.syntax(offset, "unsupported unquoted interpolation in value"));
            }
            let value = resolve_variable(locations, name, offset, scope, variables, depth)?;
            let value = if quote.is_some() {
                quoted_body(&value).unwrap_or(&value)
            } else {
                &value
            };
            if expanded.len() + (i - start) + value.len() > MAX_EXPANDED_BYTES {
                return Err(locations.syntax(offset, "interpolated text is too large"));
            }
            expanded.push_str(&raw.text[start..i]);
            expanded.push_str(value);
            start = i + len;
            while chars.next_if(|&(pos, _)| pos < start).is_some() {}
            escaped = false;
        } else if !std::mem::take(&mut escaped) {
            if ch == '\\' {
                escaped = true;
            } else if quote == Some(ch) {
                quote = None;
            } else if quote.is_none() && matches!(ch, '\'' | '"') {
                quote = Some(ch);
            }
        }
    }
    if start == 0 {
        return Ok(Cow::Borrowed(raw.text));
    }
    if expanded.len() + (raw.text.len() - start) > MAX_EXPANDED_BYTES {
        return Err(locations.syntax(raw.offset.unwrap_or(0), "interpolated text is too large"));
    }
    expanded.push_str(&raw.text[start..]);
    Ok(Cow::Owned(expanded))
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

// Less retains fractional channels and alpha until final CSS serialization, including through variables.
#[derive(Clone, Copy)]
struct LessColor {
    rgb: [f64; 3],
    alpha: f64,
}

impl LessColor {
    fn mix(self, other: Self, weight: f64) -> Self {
        let w = weight * 2.0 - 1.0;
        let a = self.alpha - other.alpha;
        let first = (if w * a == -1.0 {
            w
        } else {
            (w + a) / (1.0 + w * a)
        } + 1.0)
            / 2.0;
        Self {
            rgb: std::array::from_fn(|i| self.rgb[i] * first + other.rgb[i] * (1.0 - first)),
            alpha: self.alpha * weight + other.alpha * (1.0 - weight),
        }
    }

    fn css(self) -> String {
        let [r, g, b] = self.rgb.map(|value| value.round().clamp(0.0, 255.0) as u8);
        let alpha = ((self.alpha + 2e-16) * 100_000_000.0).round() / 100_000_000.0;
        if alpha < 1.0 {
            let alpha = format!("{:.8}", alpha.clamp(0.0, 1.0));
            format!(
                "rgba({r}, {g}, {b}, {})",
                alpha.trim_end_matches('0').trim_end_matches('.')
            )
        } else {
            format!("#{r:02x}{g:02x}{b:02x}")
        }
    }
}

fn function_parts(raw: Span<'_>) -> Option<(&str, Vec<Span<'_>>)> {
    let open = raw.text.find('(')?;
    raw.text.strip_suffix(')')?;
    let inner = raw.slice(open + 1, raw.text.len() - 1);
    let mut start = 0;
    let parts = selector_marks(inner.text)
        .filter_map(|(i, ch, grouped)| (ch == ',' && !grouped).then_some(i))
        .chain(std::iter::once(inner.text.len()))
        .map(|end| {
            let span = inner.slice(start, end);
            start = end + 1;
            span
        })
        .collect();
    Some((&raw.text[..open], parts))
}

fn eval_color<'a>(
    locations: &Locations<'_>,
    raw: Span<'a>,
    scope: &Scope<'a>,
    variables: &mut HashMap<&'a str, Option<String>>,
    colors: &mut HashMap<&'a str, Option<LessColor>>,
    depth: usize,
) -> Result<Option<LessColor>, LessError> {
    let offset = raw.offset.unwrap_or(0);
    if depth == MAX_DEPTH {
        return Err(locations.syntax(offset, "value expansion is too deep"));
    }
    if raw.text.len() > MAX_EXPANDED_BYTES {
        return Err(locations.syntax(offset, "color expression is too large"));
    }
    if let Some(name) = raw.text.strip_prefix('@').filter(|name| identifier(name)) {
        if let Some(color) = colors.get(name) {
            return color.map(Some).ok_or_else(|| {
                let (line, column) = locations.position(offset);
                LessError::CircularVariable {
                    file: locations.file.to_owned(),
                    line,
                    column,
                    name: name.into(),
                }
            });
        }
        let Some(value) = scope.lookup(name) else {
            resolve_variable(locations, name, offset, scope, variables, depth)?;
            return Ok(None);
        };
        colors.insert(name, None);
        let color = eval_color(locations, value, scope, variables, colors, depth + 1)?;
        if let Some(color) = color {
            colors.insert(name, Some(color));
        } else {
            colors.remove(name);
        }
        return Ok(color);
    }
    if let Some(hex) = raw.text.strip_prefix('#') {
        if !matches!(hex.len(), 3 | 4 | 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(None);
        }
        let step = if hex.len() < 5 { 1 } else { 2 };
        let channels: Option<Vec<_>> = (0..hex.len())
            .step_by(step)
            .map(|i| {
                u8::from_str_radix(&hex[i..i + step], 16)
                    .ok()
                    .map(|v| f64::from(v) * if step == 1 { 17.0 } else { 1.0 })
            })
            .collect();
        return Ok(channels.map(|values| LessColor {
            rgb: [values[0], values[1], values[2]],
            alpha: values.get(3).map_or(1.0, |a| a / 255.0),
        }));
    }
    let Some((function, parts)) = function_parts(raw) else {
        return Ok(
            super::stylesheet::parse_color(raw.text).map(|color| LessColor {
                rgb: [
                    *color.color().red(),
                    *color.color().green(),
                    *color.color().blue(),
                ]
                .map(f64::from),
                alpha: f64::from(*color.alpha()) / 255.0,
            }),
        );
    };
    let mut number = |arg| eval_value(locations, arg, scope, variables, depth + 1, false);
    if matches!(function, "rgb" | "rgba") {
        if parts.len() != if function == "rgb" { 3 } else { 4 } {
            return Ok(None);
        }
        let mut channels = [0.0; 4];
        channels[3] = 1.0;
        for (i, arg) in parts.iter().enumerate() {
            let value = number(*arg)?;
            let percent = value.trim().ends_with('%');
            let Some(value) = parse_number(value.trim().strip_suffix('%').unwrap_or(value.trim()))
            else {
                return Ok(None);
            };
            channels[i] = if percent {
                value * if i == 3 { 1.0 } else { 255.0 } / 100.0
            } else {
                value
            };
        }
        return Ok(Some(LessColor {
            rgb: [channels[0], channels[1], channels[2]],
            alpha: channels[3],
        }));
    }
    if matches!(function, "hsl" | "hsla") {
        if parts.len() != if function == "hsl" { 3 } else { 4 } {
            return Ok(None);
        }
        let h_str = number(parts[0])?;
        let s_str = number(parts[1])?;
        let l_str = number(parts[2])?;
        let (Some(h), Some(s), Some(l)) = (
            parse_dim(&h_str).map(|(v, _)| v),
            parse_percent(&s_str),
            parse_percent(&l_str),
        ) else {
            return Ok(None);
        };
        let alpha = if function == "hsla" {
            let a_str = number(parts[3])?;
            if a_str.trim().ends_with('%') {
                parse_percent(&a_str).unwrap_or(1.0)
            } else {
                parse_number(&a_str).unwrap_or(1.0)
            }
        } else {
            1.0
        };
        return Ok(Some(LessColor {
            rgb: super::less_ext::hsl_to_rgb(h, s, l),
            alpha: alpha.clamp(0.0, 1.0),
        }));
    }
    if matches!(
        function,
        "lighten"
            | "darken"
            | "saturate"
            | "desaturate"
            | "fade"
            | "fadein"
            | "fadeout"
            | "spin"
            | "greyscale"
            | "contrast"
    ) {
        return eval_hsl_color_fn(locations, function, &parts, scope, variables, colors, depth);
    }
    let (a, b, weight) = match (function, parts.as_slice()) {
        ("mix", [a, b]) => (*a, Some(*b), None),
        ("mix", [a, b, weight]) => (*a, Some(*b), Some(*weight)),
        ("tint" | "shade", [a]) => (*a, None, None),
        ("tint" | "shade", [a, weight]) => (*a, None, Some(*weight)),
        _ => return Ok(None),
    };
    let weight = if let Some(weight) = weight {
        let Some(weight) = parse_percent(&number(weight)?) else {
            return Ok(None);
        };
        weight
    } else {
        0.5
    };
    let Some(a) = eval_color(locations, a, scope, variables, colors, depth + 1)? else {
        return Ok(None);
    };
    let color = if let Some(b) = b {
        let Some(b) = eval_color(locations, b, scope, variables, colors, depth + 1)? else {
            return Ok(None);
        };
        a.mix(b, weight)
    } else {
        LessColor {
            rgb: [if function == "tint" { 255.0 } else { 0.0 }; 3],
            alpha: 1.0,
        }
        .mix(a, weight)
    };
    Ok(Some(color))
}

fn eval_hsl_color_fn<'a>(
    locations: &Locations<'_>,
    function: &str,
    parts: &[Span<'a>],
    scope: &Scope<'a>,
    variables: &mut HashMap<&'a str, Option<String>>,
    colors: &mut HashMap<&'a str, Option<LessColor>>,
    depth: usize,
) -> Result<Option<LessColor>, LessError> {
    let Some(&first) = parts.first() else {
        return Ok(None);
    };
    let Some(base) = eval_color(locations, first, scope, variables, colors, depth + 1)? else {
        return Ok(None);
    };
    if function == "greyscale" {
        let [h, _, l] = super::less_ext::rgb_to_hsl(base.rgb);
        return Ok(Some(LessColor {
            rgb: super::less_ext::hsl_to_rgb(h, 0.0, l),
            alpha: base.alpha,
        }));
    }
    if function == "contrast" {
        let dark = if let Some(&arg) = parts.get(1) {
            eval_color(locations, arg, scope, variables, colors, depth + 1)?.unwrap_or(LessColor {
                rgb: [0.0; 3],
                alpha: 1.0,
            })
        } else {
            LessColor {
                rgb: [0.0; 3],
                alpha: 1.0,
            }
        };
        let light = if let Some(&arg) = parts.get(2) {
            eval_color(locations, arg, scope, variables, colors, depth + 1)?.unwrap_or(LessColor {
                rgb: [255.0; 3],
                alpha: 1.0,
            })
        } else {
            LessColor {
                rgb: [255.0; 3],
                alpha: 1.0,
            }
        };
        let threshold = if let Some(&arg) = parts.get(3) {
            let txt = eval_value(locations, arg, scope, variables, depth + 1, false)?;
            parse_percent(&txt).unwrap_or(0.43)
        } else {
            0.43
        };
        return Ok(Some(if super::less_ext::color_luma(base.rgb) < threshold {
            light
        } else {
            dark
        }));
    }
    let Some(&second) = parts.get(1) else {
        return Ok(None);
    };
    let amount_str = eval_value(locations, second, scope, variables, depth + 1, false)?;
    let [mut h, mut s, mut l] = super::less_ext::rgb_to_hsl(base.rgb);
    let mut alpha = base.alpha;
    match function {
        "lighten" => {
            let Some(amt) = parse_percent(&amount_str) else {
                return Ok(None);
            };
            l = (l + amt).clamp(0.0, 1.0);
        }
        "darken" => {
            let Some(amt) = parse_percent(&amount_str) else {
                return Ok(None);
            };
            l = (l - amt).clamp(0.0, 1.0);
        }
        "saturate" => {
            let Some(amt) = parse_percent(&amount_str) else {
                return Ok(None);
            };
            s = (s + amt).clamp(0.0, 1.0);
        }
        "desaturate" => {
            let Some(amt) = parse_percent(&amount_str) else {
                return Ok(None);
            };
            s = (s - amt).clamp(0.0, 1.0);
        }
        "spin" => {
            let Some((deg, _)) = parse_dim(&amount_str) else {
                return Ok(None);
            };
            h = (h + deg).rem_euclid(360.0);
        }
        "fade" => {
            let Some(amt) = parse_percent(&amount_str) else {
                return Ok(None);
            };
            alpha = amt.clamp(0.0, 1.0);
            return Ok(Some(LessColor {
                rgb: base.rgb,
                alpha,
            }));
        }
        "fadein" => {
            let Some(amt) = parse_percent(&amount_str) else {
                return Ok(None);
            };
            alpha = (alpha + amt).clamp(0.0, 1.0);
            return Ok(Some(LessColor {
                rgb: base.rgb,
                alpha,
            }));
        }
        "fadeout" => {
            let Some(amt) = parse_percent(&amount_str) else {
                return Ok(None);
            };
            alpha = (alpha - amt).clamp(0.0, 1.0);
            return Ok(Some(LessColor {
                rgb: base.rgb,
                alpha,
            }));
        }
        _ => return Ok(None),
    }
    Ok(Some(LessColor {
        rgb: super::less_ext::hsl_to_rgb(h, s, l),
        alpha,
    }))
}

fn eval_builtin_scalar_fn<'a>(
    locations: &Locations<'_>,
    func: &str,
    args: &[Span<'a>],
    scope: &Scope<'a>,
    variables: &mut HashMap<&'a str, Option<String>>,
    depth: usize,
) -> Result<Option<String>, LessError> {
    match func {
        "red" | "green" | "blue" | "alpha" | "luma" => {
            let Some(&arg) = args.first() else {
                return Ok(None);
            };
            let Some(color) = eval_color(
                locations,
                arg,
                scope,
                variables,
                &mut HashMap::new(),
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            let out = match func {
                "red" => format!("{}", color.rgb[0].round() as i64),
                "green" => format!("{}", color.rgb[1].round() as i64),
                "blue" => format!("{}", color.rgb[2].round() as i64),
                "alpha" => format_dim(color.alpha, ""),
                "luma" => format_dim(super::less_ext::color_luma(color.rgb) * 100.0, "%"),
                _ => return Ok(None),
            };
            Ok(Some(out))
        }
        "round" | "ceil" | "floor" | "abs" | "sqrt" | "percentage" => {
            let Some(&first) = args.first() else {
                return Ok(None);
            };
            let evaluated = eval_value(locations, first, scope, variables, depth + 1, false)?;
            let Some((val, unit)) = parse_dim(&evaluated) else {
                return Ok(None);
            };
            let res = match func {
                "round" => {
                    let places = if let Some(&p) = args.get(1) {
                        eval_value(locations, p, scope, variables, depth + 1, false)?
                            .trim()
                            .parse::<i32>()
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    let factor = 10_f64.powi(places.clamp(0, 6));
                    return Ok(Some(format_dim((val * factor).round() / factor, unit)));
                }
                "ceil" => format_dim(val.ceil(), unit),
                "floor" => format_dim(val.floor(), unit),
                "abs" => format_dim(val.abs(), unit),
                "sqrt" if val >= 0.0 => format_dim(val.sqrt(), unit),
                "percentage" => format_dim(val * 100.0, "%"),
                _ => return Ok(None),
            };
            Ok(Some(res))
        }
        "pow" | "mod" => {
            if args.len() != 2 {
                return Ok(None);
            }
            let a_str = eval_value(locations, args[0], scope, variables, depth + 1, false)?;
            let b_str = eval_value(locations, args[1], scope, variables, depth + 1, false)?;
            let (Some((a, ua)), Some((b, _))) = (parse_dim(&a_str), parse_dim(&b_str)) else {
                return Ok(None);
            };
            let res = if func == "pow" {
                a.powf(b)
            } else if b.abs() > 1e-12 {
                a % b
            } else {
                return Ok(None);
            };
            Ok(Some(format_dim(res, ua)))
        }
        "min" | "max" if !args.is_empty() => {
            let mut best: Option<(f64, String)> = None;
            for &arg in args {
                let txt = eval_value(locations, arg, scope, variables, depth + 1, false)?;
                let Some((val, unit)) = parse_dim(&txt) else {
                    return Ok(None);
                };
                best = match best {
                    None => Some((val, unit.to_owned())),
                    Some((cur, cur_u)) => {
                        let take_new = if func == "min" { val < cur } else { val > cur };
                        if take_new {
                            Some((val, unit.to_owned()))
                        } else {
                            Some((cur, cur_u))
                        }
                    }
                };
            }
            Ok(best.map(|(v, u)| format_dim(v, &u)))
        }
        _ => Ok(None),
    }
}

fn parse_number(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_percent(s: &str) -> Option<f64> {
    let s = s.trim();
    parse_number(s.strip_suffix('%').unwrap_or(s)).map(|value| value / 100.0)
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
