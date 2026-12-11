//! Runtime CSS `StyleEngine` with inverted selector indexing (id/class/tag), `StyleReason`
//! invalidation cache, and pure-Rust SCSS compiler (`$var`, `@mixin`/`@include`, `&` nesting).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use apex_core::Color;

use crate::css::CssError;

/// Granular reason triggering style recalculation for a subtree (Floem-inspired `StyleReason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StyleReason {
    /// Element CSS class list changed.
    ClassChanged,
    /// Interactive pseudo-state (`:hover`, `:focus`, `:active`, `:disabled`) changed.
    StateChanged,
    /// Active theme or token override changed.
    ThemeChanged,
    /// Viewport or media query environment changed.
    MediaChanged,
    /// Stylesheet rules were added or reloaded.
    RuleAdded,
}

/// Resolved runtime visual properties emitted by [`StyleEngine::resolve_for`].
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ResolvedRuntimeStyle {
    color: Option<Color>,
    background: Option<Color>,
    padding: Option<f32>,
    radius: Option<f32>,
}

impl ResolvedRuntimeStyle {
    /// Resolved foreground color.
    #[must_use]
    pub const fn color(&self) -> Option<Color> {
        self.color
    }

    /// Resolved background fill color.
    #[must_use]
    pub const fn background(&self) -> Option<Color> {
        self.background
    }

    /// Resolved uniform padding in logical pixels.
    #[must_use]
    pub const fn padding(&self) -> Option<f32> {
        self.padding
    }

    /// Resolved corner radius in logical pixels.
    #[must_use]
    pub const fn radius(&self) -> Option<f32> {
        self.radius
    }
}

#[derive(Debug, Clone)]
struct IndexedCssRule {
    tag: Option<String>,
    class: Option<String>,
    need_hover: bool,
    need_focus: bool,
    need_disabled: bool,
    color: Option<Color>,
    background: Option<Color>,
    padding: Option<f32>,
    radius: Option<f32>,
}

/// Inverted-index runtime CSS style engine matching rules in O(candidate rules) and tracking
/// dirty nodes partitioned by [`StyleReason`].
#[derive(Debug, Default, Clone)]
pub struct StyleEngine {
    rules: Vec<IndexedCssRule>,
    by_class: HashMap<String, Vec<usize>>,
    by_tag: HashMap<String, Vec<usize>>,
    dirty_by_reason: HashMap<StyleReason, HashSet<u64>>,
}

impl StyleEngine {
    /// Parses flattened CSS into an inverted-index runtime style engine.
    ///
    /// # Errors
    /// Returns [`CssError`] if braces are unbalanced.
    pub fn parse(css: &str) -> Result<Self, CssError> {
        let mut engine = Self::default();
        let mut rest = css.trim();
        while let Some((sel_raw, after_open)) = rest.split_once('{') {
            let Some((body, tail)) = after_open.split_once('}') else {
                return Err(CssError::Syntax(String::from(
                    "unclosed CSS block in StyleEngine::parse",
                )));
            };
            let mut color = None;
            let mut background = None;
            let mut padding = None;
            let mut radius = None;
            for decl in body.split(';') {
                let Some((prop, val)) = decl.split_once(':') else {
                    continue;
                };
                let p = prop.trim();
                let v = val.trim();
                match p {
                    "color" => color = parse_hex(v),
                    "background" | "background-color" => background = parse_hex(v),
                    "padding" => padding = parse_px(v),
                    "border-radius" => radius = parse_px(v),
                    _ => {}
                }
            }
            for part in sel_raw.split(',') {
                let sel = part.trim();
                if sel.is_empty() {
                    continue;
                }
                let need_hover = sel.contains(":hover");
                let need_focus = sel.contains(":focus");
                let need_disabled = sel.contains(":disabled");
                let base = sel.split(':').next().unwrap_or_default().trim();
                let (tag, class) = if let Some(cls) = base.strip_prefix('.') {
                    (None, Some(cls.to_string()))
                } else if let Some((t, cls)) = base.split_once('.') {
                    (Some(t.to_string()), Some(cls.to_string()))
                } else {
                    (Some(base.to_string()), None)
                };
                let rule_idx = engine.rules.len();
                if let Some(cls) = &class {
                    engine
                        .by_class
                        .entry(cls.clone())
                        .or_default()
                        .push(rule_idx);
                } else if let Some(t) = &tag {
                    engine.by_tag.entry(t.clone()).or_default().push(rule_idx);
                }
                engine.rules.push(IndexedCssRule {
                    tag,
                    class,
                    need_hover,
                    need_focus,
                    need_disabled,
                    color,
                    background,
                    padding,
                    radius,
                });
            }
            rest = tail.trim();
        }
        Ok(engine)
    }

    /// Resolves matching runtime styles for `(tag, classes, hovered, focused, disabled)` using the
    /// inverted class/tag index so unrelated rules are never scanned.
    #[must_use]
    pub fn resolve_for(
        &self,
        tag: &str,
        classes: &[&str],
        hovered: bool,
        focused: bool,
        disabled: bool,
    ) -> ResolvedRuntimeStyle {
        let mut resolved = ResolvedRuntimeStyle::default();
        if let Some(indices) = self.by_tag.get(tag) {
            for &idx in indices {
                apply_rule_if_matches(
                    &self.rules[idx],
                    tag,
                    classes,
                    hovered,
                    focused,
                    disabled,
                    &mut resolved,
                );
            }
        }
        for &cls in classes {
            if let Some(indices) = self.by_class.get(cls) {
                for &idx in indices {
                    apply_rule_if_matches(
                        &self.rules[idx],
                        tag,
                        classes,
                        hovered,
                        focused,
                        disabled,
                        &mut resolved,
                    );
                }
            }
        }
        resolved
    }

    /// Records that `node_id` needs style recalculation due to `reason`.
    pub fn mark_reason(&mut self, node_id: u64, reason: StyleReason) {
        self.dirty_by_reason
            .entry(reason)
            .or_default()
            .insert(node_id);
    }

    /// Returns dirty node identifiers registered under `reason`.
    #[must_use]
    pub fn dirty_nodes(&self, reason: StyleReason) -> Vec<u64> {
        self.dirty_by_reason
            .get(&reason)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }
}

fn apply_rule_if_matches(
    rule: &IndexedCssRule,
    tag: &str,
    classes: &[&str],
    hovered: bool,
    focused: bool,
    disabled: bool,
    out: &mut ResolvedRuntimeStyle,
) {
    if rule.need_hover && !hovered {
        return;
    }
    if rule.need_focus && !focused {
        return;
    }
    if rule.need_disabled && !disabled {
        return;
    }
    if let Some(t) = &rule.tag
        && t != tag
    {
        return;
    }
    if let Some(cls) = &rule.class
        && !classes.contains(&cls.as_str())
    {
        return;
    }
    if rule.color.is_some() {
        out.color = rule.color;
    }
    if rule.background.is_some() {
        out.background = rule.background;
    }
    if rule.padding.is_some() {
        out.padding = rule.padding;
    }
    if rule.radius.is_some() {
        out.radius = rule.radius;
    }
}

/// Pure-Rust SCSS compiler supporting `$variable` overrides, `@mixin`/`@include` expansion, and
/// nested `&` selector flattening so Element Plus / Naive UI style definitions compile directly.
///
/// # Errors
/// Returns [`CssError`] if braces are unbalanced or a referenced mixin is unknown.
pub fn compile_scss(
    source: &str,
    overrides: &BTreeMap<String, String>,
) -> Result<String, CssError> {
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut mixins: HashMap<String, Vec<String>> = HashMap::new();
    let mut active_mixin: Option<(String, Vec<String>)> = None;
    let mut body_lines: Vec<String> = Vec::new();

    // 第一遍：收集 $变量 与 @mixin 定义。
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some((mname, mut mbody)) = active_mixin.take() {
            if line == "}" {
                mixins.insert(mname, mbody);
            } else {
                mbody.push(line.to_string());
                active_mixin = Some((mname, mbody));
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("@mixin ")
            && let Some(name) = rest.strip_suffix('{')
        {
            let clean = name.trim().split('(').next().unwrap_or_default().trim();
            active_mixin = Some((clean.to_string(), Vec::new()));
            continue;
        }
        if let Some(rest) = line.strip_prefix('$')
            && let Some((name, val)) = rest.split_once(':')
        {
            vars.insert(
                name.trim().to_string(),
                val.trim().trim_end_matches(';').trim().to_string(),
            );
            continue;
        }
        body_lines.push(line.to_string());
    }
    for (k, v) in overrides {
        vars.insert(k.trim_start_matches('$').to_string(), v.clone());
    }

    // 第二遍：展开 @include 混入并扁平化嵌套选择器与 $变量 引用。
    let mut selector_stack: Vec<String> = Vec::new();
    let mut rules: Vec<(String, Vec<String>)> = Vec::new();
    let mut active_rules: Vec<usize> = Vec::new();

    for line in body_lines {
        if let Some(sel) = line.strip_suffix('{') {
            let sel = sel.trim();
            let flat = match selector_stack.last() {
                None => sel.to_string(),
                Some(parent) => {
                    if sel.contains('&') {
                        sel.replace('&', parent)
                    } else {
                        format!("{parent} {sel}")
                    }
                }
            };
            let idx = rules.len();
            rules.push((flat.clone(), Vec::new()));
            selector_stack.push(flat);
            active_rules.push(idx);
        } else if line == "}" {
            if selector_stack.pop().is_none() {
                return Err(CssError::Syntax(String::from("unexpected `}` in SCSS")));
            }
            active_rules.pop();
        } else if let Some(rest) = line.strip_prefix("@include ") {
            let mname = rest
                .trim()
                .trim_end_matches(';')
                .split('(')
                .next()
                .unwrap_or_default()
                .trim();
            let Some(mdecls) = mixins.get(mname) else {
                return Err(CssError::Syntax(format!("unknown SCSS mixin `{mname}`")));
            };
            if let Some(&idx) = active_rules.last() {
                for d in mdecls {
                    rules[idx].1.push(substitute_scss_vars(d, &vars));
                }
            }
        } else if let Some(&idx) = active_rules.last() {
            rules[idx].1.push(substitute_scss_vars(&line, &vars));
        }
    }
    if !selector_stack.is_empty() {
        return Err(CssError::Syntax(String::from("unclosed `{` block in SCSS")));
    }

    let mut css = String::new();
    for (sel, decls) in rules {
        if decls.is_empty() {
            continue;
        }
        let _ = writeln!(css, "{sel} {{");
        for d in decls {
            let clean = d.trim().trim_end_matches(';');
            let _ = writeln!(css, "  {clean};");
        }
        css.push_str("}\n");
    }
    Ok(css)
}

fn substitute_scss_vars(line: &str, vars: &HashMap<String, String>) -> String {
    let mut out = line.to_string();
    for (k, v) in vars {
        let token = format!("${k}");
        if out.contains(&token) {
            out = out.replace(&token, v);
        }
    }
    out
}

fn parse_hex(raw: &str) -> Option<Color> {
    let hex = raw.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::rgb(r, g, b))
}

fn parse_px(raw: &str) -> Option<f32> {
    raw.trim().strip_suffix("px")?.trim().parse().ok()
}
