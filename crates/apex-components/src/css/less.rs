//! Less-style variables, nested rules, basic value evaluation, and line maps, plus CSS
//! `@layer`, `@container`, and widget subpart helpers.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{Arguments, Write as _};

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

/// Pure-Rust Less stylesheet compiler supporting lazy variables, interpolation, nested selectors (`&`),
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
        let locations = Locations::new(file, source);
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
        Ok(LessCompileOutput {
            css: writer.css,
            source_map: writer.source_map,
            cache_key: compute_cache_key(source, &self.modify_vars),
        })
    }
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
    if let Some(open) = trimmed.find('(')
        && trimmed.ends_with(')')
        && matches!(&trimmed[..open], "mix" | "tint" | "shade")
    {
        let mut start = open + 1;
        // shortcut: split simple color arguments until the value evaluator handles nested expressions.
        let parts: Vec<_> = trimmed[start..trimmed.len() - 1]
            .split(',')
            .map(|part| {
                let end = start + part.len();
                let span = raw.slice(start, end);
                start = end + 1;
                span
            })
            .collect();
        let mut eval = |arg| eval_value(locations, arg, scope, variables, depth + 1, false);
        let colors = match (&trimmed[..open], parts.as_slice()) {
            ("mix", [a, b, weight]) => (
                parse_hex_color(&eval(*b)?),
                parse_hex_color(&eval(*a)?),
                parse_percent(&eval(*weight)?),
            ),
            (function, [base, weight]) if matches!(function, "tint" | "shade") => (
                parse_hex_color(&eval(*base)?),
                Some(if function == "tint" {
                    Color::rgb(255, 255, 255)
                } else {
                    Color::rgb(0, 0, 0)
                }),
                parse_percent(&eval(*weight)?),
            ),
            _ => (None, None, None),
        };
        if let (Some(a), Some(b), Some(w)) = colors {
            let color = OklabColor::from_color(a)
                .lerp(OklabColor::from_color(b), w)
                .to_color();
            return Ok(format!("#{:06x}", color.rgb32()));
        }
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
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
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
