//! Full CSS stylesheet parser, W3C cascade solver (specificity + `!important` + source order +
//! inheritance + custom `--var`/`var()` resolution + `@media` + `@keyframes`), and `Element` adapter.

use std::collections::BTreeMap;

use apex::core::{Color, Rgba};
use apex_macros::{AllArgsConstructor, Getter};
use thiserror::Error;

use crate::components::TextLineHeight;
use crate::components::config::Direction;
use crate::components::css::animation::{CssAnimationSpec, KeyframeStop, KeyframesRule};
use crate::components::css::media::{MediaEnv, MediaQuery};
use crate::components::css::selector::{Selector, Specificity, StyleNode};
use crate::components::element::Element;

/// Parse error emitted by [`StyleSheet::parse`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CssError {
    /// Invalid CSS selector syntax.
    #[error("invalid CSS selector: '{0}'")]
    InvalidSelector(String),
    /// Invalid `@media` query syntax.
    #[error("invalid CSS @media query: '{0}'")]
    InvalidMediaQuery(String),
    /// Unbalanced braces or malformed rule block.
    #[error("malformed CSS block: {0}")]
    Syntax(String),
}

/// Typed CSS declaration value.
#[derive(Debug, Clone, PartialEq)]
pub enum CssValue {
    /// Length in logical pixels (`px` or `rem * 16`).
    Length(f32),
    /// Unitless scalar number (`opacity`, `flex-grow`, etc.).
    Number(f32),
    /// Parsed sRGB / straight-alpha color (`#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(...)`, `rgba(...)`, named).
    Color(Rgba),
    /// Keyword, custom-property reference `var(...)`, or raw string token.
    Keyword(String),
}

/// One CSS `property: value [!important]` declaration.
#[derive(Debug, Clone, PartialEq, Getter, AllArgsConstructor)]
pub struct Declaration {
    property: String,
    value: CssValue,
    important: bool,
}

/// One parsed CSS style rule optionally gated by an enclosing `@media` query.
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct StyleRule {
    selectors: Vec<Selector>,
    declarations: Vec<Declaration>,
    media: Option<MediaQuery>,
    source_order: usize,
}

/// Parsed CSS stylesheet holding ordered style rules and named `@keyframes` animations.
#[derive(Debug, Default, Clone, PartialEq, Getter)]
pub struct StyleSheet {
    rules: Vec<StyleRule>,
    keyframes: BTreeMap<String, KeyframesRule>,
}

/// Cascaded & inherited computed CSS properties for a single styled node.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ComputedStyle {
    properties: BTreeMap<String, CssValue>,
    custom_vars: BTreeMap<String, String>,
}

impl ComputedStyle {
    /// Looks up any resolved CSS property value by lowercase name.
    #[must_use]
    pub fn property(&self, name: &str) -> Option<&CssValue> {
        self.properties.get(name)
    }

    /// Resolved `width` in logical pixels.
    #[must_use]
    pub fn width(&self) -> Option<f32> {
        self.length_prop("width")
    }

    /// Resolved `height` in logical pixels.
    #[must_use]
    pub fn height(&self) -> Option<f32> {
        self.length_prop("height")
    }

    /// Resolved `padding` in logical pixels.
    #[must_use]
    pub fn padding(&self) -> Option<f32> {
        self.length_prop("padding")
    }

    /// Resolved `gap` in logical pixels.
    #[must_use]
    pub fn gap(&self) -> Option<f32> {
        self.length_prop("gap")
    }

    /// Resolved `border-radius` in logical pixels.
    #[must_use]
    pub fn border_radius(&self) -> Option<f32> {
        self.length_prop("border-radius")
    }

    /// Resolved `font-size` in logical pixels.
    #[must_use]
    pub fn font_size(&self) -> Option<f32> {
        self.length_prop("font-size")
    }

    /// Resolved numeric font weight before conversion to Apex's integer shaping weight.
    #[must_use]
    pub fn font_weight(&self) -> Option<f32> {
        match self.properties.get("font-weight")? {
            CssValue::Number(weight) => Some(*weight),
            _ => None,
        }
    }

    /// Resolved line height; inherited unitless values still scale with the local font size.
    #[must_use]
    pub fn line_height(&self) -> Option<TextLineHeight> {
        match self.properties.get("line-height")? {
            CssValue::Length(px) => Some(TextLineHeight::absolute(*px)),
            CssValue::Number(ratio) => Some(TextLineHeight::relative(*ratio)),
            CssValue::Keyword(word) if word == "normal" => Some(TextLineHeight::Normal),
            _ => None,
        }
    }

    /// Resolved `background-color`.
    #[must_use]
    pub fn background_color(&self) -> Option<Rgba> {
        self.color_prop("background-color")
            .or_else(|| self.color_prop("background"))
    }

    /// Resolved foreground `color`.
    #[must_use]
    pub fn color(&self) -> Option<Rgba> {
        self.color_prop("color")
    }

    /// Applies resolved CSS properties onto an Apex [`Element`] builder cleanly.
    pub fn apply_to(&self, mut el: Element) -> Element {
        if let Some(w) = self.width() {
            el = el.width(w);
        }
        if let Some(h) = self.height() {
            el = el.height(h);
        }
        if let Some(p) = self.padding() {
            el = el.padding(p);
        }
        if let Some(g) = self.gap() {
            el = el.gap(g);
        }
        if let Some(r) = self.border_radius() {
            el = el.radius(r);
        }
        if let Some(fs) = self.font_size() {
            el = el.font_size(fs);
        }
        if let Some(weight) = self.font_weight() {
            // shortcut: round at the element boundary until native shaping uses fractional weights.
            el = el.font_weight(weight.round() as u16);
        }
        if let Some(height) = self.line_height() {
            el = el.line_height(height);
        }
        if let Some(bg) = self.background_color() {
            el = el.background(bg);
        }
        if let Some(fg) = self.color() {
            el = el.foreground(fg);
        }
        if let Some(CssValue::Keyword(dir)) = self.properties.get("direction") {
            if dir.eq_ignore_ascii_case("rtl") {
                el = el.direction(Direction::Rtl);
            } else if dir.eq_ignore_ascii_case("ltr") {
                el = el.direction(Direction::Ltr);
            }
        }
        if let Some(CssValue::Keyword(family)) = self.properties.get("font-family") {
            el = el.font_family(family.trim_matches('"').trim_matches('\'').to_owned());
        }
        el
    }

    fn length_prop(&self, name: &str) -> Option<f32> {
        match self.properties.get(name) {
            Some(CssValue::Length(v) | CssValue::Number(v)) => Some(*v),
            _ => None,
        }
    }

    fn color_prop(&self, name: &str) -> Option<Rgba> {
        match self.properties.get(name) {
            Some(CssValue::Color(c)) => Some(*c),
            _ => None,
        }
    }
}

impl StyleSheet {
    /// Parses a complete CSS stylesheet supporting comments, selectors, `!important`,
    /// `--custom` variables, `@media` blocks, and `@keyframes` blocks.
    ///
    /// # Errors
    /// Returns [`CssError`] if selector, `@media`, or block syntax is malformed.
    pub fn parse(css: &str) -> Result<Self, CssError> {
        let stripped = strip_comments(css);
        let mut sheet = Self::default();
        let mut order = 0usize;
        parse_blocks(&stripped, None, &mut sheet, &mut order)?;
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex::components::css",
            rules = sheet.rules.len(),
            keyframes = sheet.keyframes.len(),
            "parsed CSS stylesheet"
        );
        Ok(sheet)
    }

    /// Computes cascaded, inherited, variable-resolved, and animated [`ComputedStyle`] for `node`.
    #[must_use]
    pub fn compute_style(
        &self,
        node: &StyleNode,
        ancestors: &[&StyleNode],
        prev_sibling: Option<&StyleNode>,
        env: &MediaEnv,
        parent_style: Option<&ComputedStyle>,
        elapsed_ms: f32,
    ) -> ComputedStyle {
        let mut computed = ComputedStyle::default();

        // 1. 继承可继承属性与 CSS 自定义变量（--*）。
        if let Some(parent) = parent_style {
            for (k, v) in &parent.custom_vars {
                computed.custom_vars.insert(k.clone(), v.clone());
            }
            for prop in [
                "color",
                "font-size",
                "font-family",
                "font-weight",
                "line-height",
                "direction",
            ] {
                if let Some(val) = parent.properties.get(prop) {
                    computed.properties.insert(prop.to_owned(), val.clone());
                }
            }
        }

        // 2. 收集全部命中的规则声明并按 W3C 优先级排序：(important, specificity, source_order)。
        let mut matched: Vec<(bool, Specificity, usize, &Declaration)> = Vec::new();
        for rule in &self.rules {
            if let Some(media) = &rule.media
                && !media.matches(env)
            {
                continue;
            }
            let best_spec = rule
                .selectors
                .iter()
                .filter(|sel| sel.matches(node, ancestors, prev_sibling))
                .map(Selector::specificity)
                .max();
            if let Some(spec) = best_spec {
                for decl in &rule.declarations {
                    matched.push((decl.is_important(), spec, rule.source_order, decl));
                }
            }
        }
        matched.sort_by_key(|&(imp, spec, order, _)| (imp, spec, order));

        // 3. 先落盘自定义变量，再解析其余声明里的 `var(--token, fallback)` 引用。
        for &(_, _, _, decl) in &matched {
            if decl.property().starts_with("--") {
                computed
                    .custom_vars
                    .insert(decl.property().clone(), value_to_raw(decl.value()));
            }
        }
        for &(_, _, _, decl) in &matched {
            if decl.property().starts_with("--") {
                continue;
            }
            let resolved = resolve_var(decl.value(), &computed.custom_vars);
            computed
                .properties
                .insert(decl.property().clone(), resolved);
        }

        // 4. 若节点命中 CSS `animation:`，采样 `@keyframes` 并叠加动画帧属性。
        if let Some(CssValue::Keyword(anim_raw)) = computed.properties.get("animation").cloned()
            && let Some(spec) = CssAnimationSpec::parse_shorthand(&anim_raw)
            && let Some(kf) = self.keyframes.get(spec.name())
        {
            let sampled = kf.sample(elapsed_ms, &spec, env.is_reduced_motion());
            for (k, v) in sampled {
                let resolved = resolve_var(&v, &computed.custom_vars);
                computed.properties.insert(k, resolved);
            }
        }

        if let Some(weight) = computed.properties.get_mut("font-weight") {
            let inherited = parent_style
                .and_then(ComputedStyle::font_weight)
                .unwrap_or(400.0);
            *weight = CssValue::Number(compute_font_weight(weight, inherited).unwrap_or(inherited));
        }
        if let Some(height) = computed.properties.get("line-height") {
            let inherited = || {
                parent_style
                    .and_then(|p| p.property("line-height"))
                    .cloned()
            };
            let value = match height {
                CssValue::Keyword(word) if word.eq_ignore_ascii_case("initial") => None,
                CssValue::Keyword(word)
                    if word.eq_ignore_ascii_case("inherit")
                        || word.eq_ignore_ascii_case("unset") =>
                {
                    inherited()
                }
                _ => compute_line_height(height, computed.font_size().unwrap_or(16.0))
                    .or_else(inherited),
            };
            computed.properties.insert(
                "line-height".to_owned(),
                value.unwrap_or_else(|| CssValue::Keyword("normal".to_owned())),
            );
        }
        computed
    }
}

fn compute_font_weight(value: &CssValue, inherited: f32) -> Option<f32> {
    match value {
        CssValue::Number(weight) if (1.0..=1000.0).contains(weight) => Some(*weight),
        CssValue::Keyword(word) if word.eq_ignore_ascii_case("bolder") => Some(match inherited {
            w if w < 350.0 => 400.0,
            w if w < 550.0 => 700.0,
            w if w < 900.0 => 900.0,
            w => w,
        }),
        CssValue::Keyword(word) if word.eq_ignore_ascii_case("lighter") => Some(match inherited {
            w if w < 100.0 => w,
            w if w < 550.0 => 100.0,
            w if w < 750.0 => 400.0,
            _ => 700.0,
        }),
        CssValue::Keyword(word) if word.eq_ignore_ascii_case("bold") => Some(700.0),
        CssValue::Keyword(word)
            if word.eq_ignore_ascii_case("normal") || word.eq_ignore_ascii_case("initial") =>
        {
            Some(400.0)
        }
        _ => None,
    }
}

/// shortcut: handle the line-height units used by the stylesheet adapter; extend when CSS math and other relative lengths are supported.
fn compute_line_height(value: &CssValue, font_size: f32) -> Option<CssValue> {
    let nonnegative = |v: f32| (v.is_finite() && v >= 0.0).then_some(v);
    match value {
        CssValue::Length(px) => nonnegative(*px).map(CssValue::Length),
        CssValue::Number(ratio) => nonnegative(*ratio).map(CssValue::Number),
        CssValue::Keyword(word) if word.eq_ignore_ascii_case("normal") => {
            Some(CssValue::Keyword("normal".to_owned()))
        }
        CssValue::Keyword(word) => {
            let word = word.to_ascii_lowercase();
            let (number, basis) = if let Some(number) = word.strip_suffix('%') {
                (number, font_size / 100.0)
            } else {
                (word.strip_suffix("em")?, font_size)
            };
            let ratio = nonnegative(number.parse::<f32>().ok()?)?;
            nonnegative(ratio * basis).map(CssValue::Length)
        }
        _ => None,
    }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let bytes = css.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            let ch = css[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn parse_blocks(
    input: &str,
    enclosing_media: Option<&MediaQuery>,
    sheet: &mut StyleSheet,
    order: &mut usize,
) -> Result<(), CssError> {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let header_start = i;
        while i < bytes.len() && bytes[i] != b'{' {
            i += 1;
        }
        if i >= bytes.len() {
            let tail = input[header_start..].trim();
            if tail.is_empty() {
                break;
            }
            return Err(CssError::Syntax(format!("missing '{{' after '{tail}'")));
        }
        let header = input[header_start..i].trim();
        i += 1; // skip '{'
        let body_start = i;
        let mut depth = 1usize;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        if depth != 0 {
            return Err(CssError::Syntax(format!("unclosed block for '{header}'")));
        }
        let body = &input[body_start..i - 1];

        if let Some(media_prelude) = header.strip_prefix("@media") {
            let query = MediaQuery::parse(media_prelude)?;
            parse_blocks(body, Some(&query), sheet, order)?;
        } else if let Some(kf_name) = header.strip_prefix("@keyframes") {
            let name = kf_name.trim();
            if name.is_empty() {
                return Err(CssError::Syntax("missing @keyframes name".to_owned()));
            }
            let stops = parse_keyframes_body(body)?;
            sheet
                .keyframes
                .insert(name.to_owned(), KeyframesRule::new(name, stops));
        } else {
            let selectors = Selector::parse_list(header)?;
            let declarations = parse_declarations(body);
            *order += 1;
            sheet.rules.push(StyleRule {
                selectors,
                declarations,
                media: enclosing_media.cloned(),
                source_order: *order,
            });
        }
    }
    Ok(())
}

fn parse_keyframes_body(body: &str) -> Result<Vec<KeyframeStop>, CssError> {
    let bytes = body.as_bytes();
    let mut i = 0usize;
    let mut stops = Vec::new();
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len() && bytes[i] != b'{' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let label = body[start..i].trim();
        i += 1;
        let decl_start = i;
        while i < bytes.len() && bytes[i] != b'}' {
            i += 1;
        }
        if i >= bytes.len() {
            return Err(CssError::Syntax(format!("unclosed keyframe '{label}'")));
        }
        let decls = parse_declarations(&body[decl_start..i]);
        i += 1;

        let map: BTreeMap<String, CssValue> = decls
            .into_iter()
            .map(|d| (d.property().clone(), d.value().clone()))
            .collect();
        for token in label.split(',') {
            let t = token.trim().to_ascii_lowercase();
            let offset = if t == "from" {
                0.0
            } else if t == "to" {
                1.0
            } else if let Some(pct) = t.strip_suffix('%') {
                pct.trim()
                    .parse::<f32>()
                    .map_err(|_| CssError::Syntax(format!("invalid keyframe stop '{t}'")))?
                    .clamp(0.0, 100.0)
                    / 100.0
            } else {
                return Err(CssError::Syntax(format!("invalid keyframe stop '{t}'")));
            };
            stops.push(KeyframeStop::with_all(offset, map.clone()));
        }
    }
    Ok(stops)
}

fn parse_declarations(body: &str) -> Vec<Declaration> {
    let mut out = Vec::new();
    for entry in body.split(';') {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((raw_prop, raw_val)) = trimmed.split_once(':') else {
            continue;
        };
        let prop = raw_prop.trim().to_ascii_lowercase();
        if prop.is_empty() {
            continue;
        }
        let mut val_str = raw_val.trim();
        let important = if let Some(before) = val_str.strip_suffix("!important") {
            val_str = before.trim();
            true
        } else {
            false
        };
        let value = parse_value(val_str);
        let invalid = match prop.as_str() {
            "line-height" => compute_line_height(&value, 1.0).is_none(),
            "font-weight" => compute_font_weight(&value, 400.0).is_none(),
            _ => false,
        };
        if invalid
            && !val_str.starts_with("var(")
            && !["initial", "inherit", "unset"]
                .iter()
                .any(|word| val_str.eq_ignore_ascii_case(word))
        {
            continue;
        }
        out.push(Declaration::with_all(prop, value, important));
    }
    out
}

fn parse_value(raw: &str) -> CssValue {
    let trimmed = raw.trim();
    if let Some(color) = parse_color(trimmed) {
        return CssValue::Color(color);
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(px) = lower.strip_suffix("px")
        && let Ok(v) = px.trim().parse::<f32>()
    {
        return CssValue::Length(v);
    }
    if let Some(rem) = lower.strip_suffix("rem")
        && let Ok(v) = rem.trim().parse::<f32>()
    {
        return CssValue::Length(v * 16.0);
    }
    if let Ok(v) = lower.parse::<f32>() {
        return CssValue::Number(v);
    }
    CssValue::Keyword(trimmed.to_owned())
}

pub(super) fn parse_color(raw: &str) -> Option<Rgba> {
    if let Some(hex) = raw.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let bytes: Vec<u8> = match hex.len() {
            3 => hex
                .chars()
                .map(|c| c.to_digit(16).map(|d| (d * 17) as u8))
                .collect::<Option<Vec<u8>>>()?,
            6 | 8 => (0..hex.len())
                .step_by(2)
                .map(|idx| u8::from_str_radix(&hex[idx..idx + 2], 16).ok())
                .collect::<Option<Vec<u8>>>()?,
            _ => return None,
        };
        let alpha = if bytes.len() == 4 { bytes[3] } else { 255 };
        return Some(Rgba::new(Color::rgb(bytes[0], bytes[1], bytes[2]), alpha));
    }
    let lower = raw.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4 {
            let r = parts[0].parse::<u8>().ok()?;
            let g = parts[1].parse::<u8>().ok()?;
            let b = parts[2].parse::<u8>().ok()?;
            let a_f = parts[3]
                .parse::<f32>()
                .ok()
                .filter(|a| a.is_finite())?
                .clamp(0.0, 1.0);
            return Some(Rgba::new(Color::rgb(r, g, b), (a_f * 255.0).round() as u8));
        }
    }
    if let Some(inner) = lower.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 {
            let r = parts[0].parse::<u8>().ok()?;
            let g = parts[1].parse::<u8>().ok()?;
            let b = parts[2].parse::<u8>().ok()?;
            return Some(Rgba::new(Color::rgb(r, g, b), 255));
        }
    }
    match lower.as_str() {
        "transparent" => Some(Rgba::new(Color::rgb(0, 0, 0), 0)),
        "white" => Some(Rgba::new(Color::rgb(255, 255, 255), 255)),
        "black" => Some(Rgba::new(Color::rgb(0, 0, 0), 255)),
        "red" => Some(Rgba::new(Color::rgb(255, 0, 0), 255)),
        "green" => Some(Rgba::new(Color::rgb(0, 128, 0), 255)),
        "blue" => Some(Color::rgb(0, 0, 255).into()),
        "purple" => Some(Color::rgb(128, 0, 128).into()),
        "pink" => Some(Color::rgb(255, 192, 203).into()),
        "aqua" | "cyan" => Some(Color::rgb(0, 255, 255).into()),
        _ => None,
    }
}

fn value_to_raw(value: &CssValue) -> String {
    match value {
        CssValue::Length(v) => format!("{v}px"),
        CssValue::Number(v) => v.to_string(),
        CssValue::Color(c) => format!(
            "rgba({},{},{},{})",
            c.color().red(),
            c.color().green(),
            c.color().blue(),
            f32::from(*c.alpha()) / 255.0
        ),
        CssValue::Keyword(k) => k.clone(),
    }
}

fn resolve_var(value: &CssValue, vars: &BTreeMap<String, String>) -> CssValue {
    let CssValue::Keyword(raw) = value else {
        return value.clone();
    };
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("var(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (name, fallback) = match inner.split_once(',') {
            Some((n, fb)) => (n.trim(), Some(fb.trim())),
            None => (inner.trim(), None),
        };
        if let Some(found) = vars.get(name) {
            return parse_value(found);
        }
        if let Some(fb) = fallback {
            return parse_value(fb);
        }
    }
    value.clone()
}
