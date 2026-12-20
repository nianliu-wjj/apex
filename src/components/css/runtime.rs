//! Runtime CSS `StyleEngine` with inverted selector indexing (id/class/tag), `StyleReason`
//! invalidation cache, and pure-Rust SCSS compiler (`$var`, `@mixin`/`@include`, `&` nesting).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use apex::core::Color;

use crate::components::css::CssError;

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
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ResolvedRuntimeStyle {
    color: Option<Color>,
    background: Option<Color>,
    padding: Option<f32>,
    radius: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    gap: Option<f32>,
    font_size: Option<f32>,
    opacity: Option<f32>,
    border_width: Option<f32>,
    border_color: Option<Color>,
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

    /// Resolved width in logical pixels.
    #[must_use]
    pub const fn width(&self) -> Option<f32> {
        self.width
    }

    /// Resolved height in logical pixels.
    #[must_use]
    pub const fn height(&self) -> Option<f32> {
        self.height
    }

    /// Resolved flex/grid gap in logical pixels.
    #[must_use]
    pub const fn gap(&self) -> Option<f32> {
        self.gap
    }

    /// Resolved font size in logical pixels.
    #[must_use]
    pub const fn font_size(&self) -> Option<f32> {
        self.font_size
    }

    /// Resolved opacity (`0.0..=1.0`).
    #[must_use]
    pub const fn opacity(&self) -> Option<f32> {
        self.opacity
    }

    /// Resolved border width in logical pixels.
    #[must_use]
    pub const fn border_width(&self) -> Option<f32> {
        self.border_width
    }

    /// Resolved border color.
    #[must_use]
    pub const fn border_color(&self) -> Option<Color> {
        self.border_color
    }
}

/// 按**顶层**逗号拆分选择器列表，跳过括号与引号内的逗号。
///
/// `:is(a, b)`、`:not(.x, .y)`、`:has(> .a, .b)` 的参数里含有逗号；若直接按 `,` 拆分，
/// 一条选择器会被切成多条残缺片段。返回的每个元素都是完整的选择器文本。
fn split_selector_list(input: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for ch in input.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut current)),
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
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
    width: Option<f32>,
    height: Option<f32>,
    gap: Option<f32>,
    font_size: Option<f32>,
    opacity: Option<f32>,
    border_width: Option<f32>,
    border_color: Option<Color>,
    /// 原始选择器列表，供结构匹配使用；解析失败时为 `None`（该规则按扁平方式处理）。
    structural: Option<Vec<super::selector::Selector>>,
    /// 该规则是否依赖祖先、兄弟或子节点结构，必须走完整选择器匹配。
    is_structural: bool,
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
            let mut width = None;
            let mut height = None;
            let mut gap = None;
            let mut font_size = None;
            let mut opacity = None;
            let mut border_width = None;
            let mut border_color = None;
            for decl in body.split(';') {
                let Some((prop, val)) = decl.split_once(':') else {
                    continue;
                };
                let p = prop.trim();
                let raw_v = val.trim();
                let v = raw_v.strip_suffix("!important").map_or(raw_v, str::trim);
                match p {
                    "color" => color = parse_runtime_color(v),
                    "background" | "background-color" => background = parse_runtime_color(v),
                    "padding" => padding = parse_px(v),
                    "border-radius" => radius = parse_px(v),
                    "width" => width = parse_px(v),
                    "height" => height = parse_px(v),
                    "gap" => gap = parse_px(v),
                    "font-size" => font_size = parse_px(v),
                    "opacity" => {
                        opacity = v
                            .parse::<f32>()
                            .ok()
                            .filter(|n| n.is_finite())
                            .map(|n| n.clamp(0.0, 1.0));
                    }
                    "border-width" => border_width = parse_px(v),
                    "border-color" => border_color = parse_runtime_color(v),
                    _ => {}
                }
            }
            // `sel_raw` 可能包含 `:is(a, b)` 这类带逗号的函数参数，不能直接按 `,` 拆分，
            // 否则会把一个选择器切成两半（一半是残缺的 `:is(a`）。这里按括号深度拆分。
            for part in split_selector_list(sel_raw) {
                let sel = part.trim();
                if sel.is_empty() {
                    continue;
                }
                // 结构选择器（组合子、L4 功能伪类）无法用扁平 tag/class 索引表达，
                // 因此整条规则交给 `structural` 列表按完整 `StyleNode` 匹配。
                let structural = super::selector::Selector::parse_list(sel).ok();
                let need_hover = sel.contains(":hover");
                let need_focus = sel.contains(":focus");
                let need_disabled = sel.contains(":disabled");
                // 仅为倒排索引提取「最后一个简单选择器」的 tag/class，不影响结构匹配的正确性。
                let base = sel.rsplit([' ', '>', '+', '~']).next().unwrap_or(sel);
                let base = base.split(':').next().unwrap_or_default().trim();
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
                let is_structural = structural
                    .as_ref()
                    .is_some_and(|list| list.iter().any(|selector| selector.is_structural()));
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
                    width,
                    height,
                    gap,
                    font_size,
                    opacity,
                    border_width,
                    border_color,
                    structural,
                    is_structural,
                });
            }
            rest = tail.trim();
        }
        Ok(engine)
    }

    /// 用完整 [`crate::components::css::StyleNode`]（含祖先链、前置兄弟与子节点）解析运行时样式。
    ///
    /// 与 [`Self::resolve_for`] 的区别：本入口支持 W3C Selectors Level 4 的结构选择器——
    /// 组合子（` `、`>`、`+`、`~`）、`:has()`、`:nth-child(An+B)`、`:is()`、`:where()`、
    /// `:not()`、`:focus-within`、`:only-child`、`:empty`。扁平入口无法表达这些语义，因为
    /// 它没有祖先与兄弟信息。
    ///
    /// 扁平规则同样参与匹配，因此调用方可以从旧入口平滑迁移。
    #[must_use]
    pub fn resolve_node(
        &self,
        node: &super::selector::StyleNode,
        ancestors: &[&super::selector::StyleNode],
        prev_sibling: Option<&super::selector::StyleNode>,
    ) -> ResolvedRuntimeStyle {
        let mut resolved = ResolvedRuntimeStyle::default();
        let hovered = node.is_hover();
        let focused = node.is_focus();
        let disabled = node.is_disabled();
        for rule in &self.rules {
            if rule.need_hover && !hovered {
                continue;
            }
            if rule.need_focus && !focused {
                continue;
            }
            if rule.need_disabled && !disabled {
                continue;
            }
            match (&rule.structural, rule.is_structural) {
                // 结构规则：交给完整选择器匹配，不依赖扁平 tag/class。
                (Some(selectors), true) => {
                    if !selectors
                        .iter()
                        .any(|selector| selector.matches(node, ancestors, prev_sibling))
                    {
                        continue;
                    }
                }
                // 非结构规则：沿用既有的 tag/class 快速判定。
                _ => {
                    if let Some(tag) = &rule.tag
                        && tag != node.tag()
                    {
                        continue;
                    }
                    if let Some(class) = &rule.class
                        && !node.classes().contains(class)
                    {
                        continue;
                    }
                }
            }
            if let Some(value) = rule.color {
                resolved.color = Some(value);
            }
            if let Some(value) = rule.background {
                resolved.background = Some(value);
            }
            if let Some(value) = rule.padding {
                resolved.padding = Some(value);
            }
            if let Some(value) = rule.radius {
                resolved.radius = Some(value);
            }
            if let Some(value) = rule.width {
                resolved.width = Some(value);
            }
            if let Some(value) = rule.height {
                resolved.height = Some(value);
            }
            if let Some(value) = rule.gap {
                resolved.gap = Some(value);
            }
            if let Some(value) = rule.font_size {
                resolved.font_size = Some(value);
            }
            if let Some(value) = rule.opacity {
                resolved.opacity = Some(value);
            }
            if let Some(value) = rule.border_width {
                resolved.border_width = Some(value);
            }
            if let Some(value) = rule.border_color {
                resolved.border_color = Some(value);
            }
        }
        resolved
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
    if rule.width.is_some() {
        out.width = rule.width;
    }
    if rule.height.is_some() {
        out.height = rule.height;
    }
    if rule.gap.is_some() {
        out.gap = rule.gap;
    }
    if rule.font_size.is_some() {
        out.font_size = rule.font_size;
    }
    if rule.opacity.is_some() {
        out.opacity = rule.opacity;
    }
    if rule.border_width.is_some() {
        out.border_width = rule.border_width;
    }
    if rule.border_color.is_some() {
        out.border_color = rule.border_color;
    }
}

/// 解析运行时 CSS 颜色：支持 `#hex`、`rgb()/rgba()`、`hsl()/hsla()`、`oklch()` 与 `var(--x, fallback)`。
fn parse_runtime_color(raw: &str) -> Option<Color> {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("var(")
        .and_then(|s| s.strip_suffix(')'))
        && let Some((_, fb)) = inner.split_once(',')
    {
        return parse_runtime_color(fb.trim());
    }
    if let Some(c) = parse_hex(trimmed) {
        return Some(c);
    }
    super::stylesheet::parse_color(trimmed).map(|rgba| *rgba.color())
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
