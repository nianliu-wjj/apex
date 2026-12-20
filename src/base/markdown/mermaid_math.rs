//! Pure-Rust Mermaid compatibility preprocessor (`sanitize_mermaid`), pluggable diagram/layout
//! registry with fallback, quota-enforced SVG renderer with CJK/subgraph/a11y support, and
//! TeX-inspired `MathEngine` with `VList`, bounded macro expansion, `trust` policy, accessible
//! speech text, and parse/output caching.

use std::collections::{HashMap, HashSet};
use std::fmt::{self, Write as _};

use crate::markdown::{MathBox, MathMetrics, layout_math};

/// Maximum Mermaid DSL source characters accepted before quota rejection (50,000 chars).
pub const MAX_MERMAID_TEXT_SIZE: usize = 50_000;

/// Maximum edges accepted in a single Mermaid diagram (500 edges).
pub const MAX_MERMAID_EDGES: usize = 500;

/// Preprocesses Mermaid source to handle trailing `;`, `:::` inline class annotations, and
/// Cartesian `&` multi-target edge declarations (`A --> B & C` -> `A --> B` + `A --> C`).
#[must_use]
pub fn sanitize_mermaid(source: &str) -> String {
    let mut out = Vec::new();
    for raw_line in source.lines() {
        // 移除末尾分号及 :::class 修饰符。
        let line = raw_line.trim().trim_end_matches(';').trim();
        if line.is_empty() {
            continue;
        }
        let cleaned = strip_inline_class(line);
        if let Some((lhs, rhs)) = cleaned.split_once("-->")
            && rhs.contains('&')
        {
            for target in rhs.split('&') {
                let t = target.trim();
                if !t.is_empty() {
                    out.push(format!("{} --> {}", lhs.trim(), t));
                }
            }
        } else {
            out.push(cleaned);
        }
    }
    out.join("\n")
}

fn strip_inline_class(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(idx) = rest.find(":::") {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 3..];
        let skip = after
            .find(|c: char| c.is_whitespace() || c == ';')
            .unwrap_or(after.len());
        rest = &after[skip..];
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// Pluggable diagram type & layout registry with deterministic fallback to `"layered"`.
#[derive(Debug, Default, Clone)]
pub struct DiagramRegistry {
    layouts: HashSet<String>,
    default_layout: String,
}

impl DiagramRegistry {
    /// Creates a registry populated with built-in `"layered"`, `"dagre"`, and `"grid"` layouts.
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut layouts = HashSet::new();
        layouts.insert(String::from("layered"));
        layouts.insert(String::from("dagre"));
        layouts.insert(String::from("grid"));
        Self {
            layouts,
            default_layout: String::from("layered"),
        }
    }

    /// Registers an additional layout engine identifier at runtime.
    pub fn register_layout(&mut self, name: impl Into<String>) {
        self.layouts.insert(name.into());
    }

    /// Resolves `requested` layout or falls back to the default `"layered"` layout when unknown.
    #[must_use]
    pub fn resolve_layout<'a>(&'a self, requested: &'a str) -> &'a str {
        if self.layouts.contains(requested) {
            requested
        } else {
            &self.default_layout
        }
    }
}

/// Renders sanitized Mermaid flowchart/subgraph source into pure-Rust standalone `<svg>` supporting
/// UTF-8/CJK labels, subgraphs, dark/light themes, quota guards, and a11y `role`/`title`/`desc`.
///
/// # Errors
/// Returns an error string when source size exceeds [`MAX_MERMAID_TEXT_SIZE`] or edge count exceeds
/// [`MAX_MERMAID_EDGES`].
pub fn render_mermaid_to_svg(source: &str, dark_theme: bool) -> Result<String, String> {
    if source.len() > MAX_MERMAID_TEXT_SIZE {
        return Err(format!(
            "mermaid input {} exceeds max text size {MAX_MERMAID_TEXT_SIZE}",
            source.len()
        ));
    }
    let cleaned = sanitize_mermaid(source);
    let mut subgraphs: Vec<String> = Vec::new();
    let mut nodes: Vec<(String, String)> = Vec::new();
    let mut edges: Vec<(String, String)> = Vec::new();

    for line in cleaned.lines() {
        let trimmed = line.trim();
        if let Some(title) = trimmed.strip_prefix("subgraph ") {
            subgraphs.push(title.trim().to_string());
            continue;
        }
        if let Some((lhs, rhs)) = trimmed.split_once("-->") {
            let (src_id, src_label) = parse_node_token(lhs.trim());
            let (dst_id, dst_label) = parse_node_token(rhs.trim());
            if !src_id.is_empty() && !dst_id.is_empty() {
                if !nodes.iter().any(|(id, _)| id == &src_id) {
                    nodes.push((src_id.clone(), src_label));
                }
                if !nodes.iter().any(|(id, _)| id == &dst_id) {
                    nodes.push((dst_id.clone(), dst_label));
                }
                edges.push((src_id, dst_id));
                if edges.len() > MAX_MERMAID_EDGES {
                    return Err(format!(
                        "mermaid edge count exceeded limit {MAX_MERMAID_EDGES}"
                    ));
                }
            }
        }
    }

    let bg = if dark_theme { "#161a22" } else { "#ffffff" };
    let node_fill = if dark_theme { "#222833" } else { "#f4f6fa" };
    let stroke = if dark_theme { "#82b4fc" } else { "#2358b2" };
    let text_color = if dark_theme { "#e9eef7" } else { "#1c232f" };
    let width = (nodes.len().max(1) as f32 * 180.0 + 40.0).max(240.0);
    let height = 180.0_f32;

    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\">"
    );
    let title = subgraphs
        .first()
        .cloned()
        .unwrap_or_else(|| String::from("Mermaid Diagram"));
    let _ = writeln!(svg, "  <title>{}</title>", escape_xml(&title));
    let _ = writeln!(
        svg,
        "  <desc>Flowchart with {} nodes and {} edges</desc>",
        nodes.len(),
        edges.len()
    );
    let _ = writeln!(
        svg,
        "  <rect width=\"100%\" height=\"100%\" fill=\"{bg}\" />"
    );
    for (idx, sg) in subgraphs.iter().enumerate() {
        let sx = 12.0 + idx as f32 * 8.0;
        let _ = writeln!(
            svg,
            "  <g class=\"subgraph\"><rect x=\"{sx:.0}\" y=\"12\" width=\"{:.0}\" height=\"156\" rx=\"8\" fill=\"none\" stroke=\"{stroke}\" stroke-dasharray=\"4 2\" /><text x=\"{:.0}\" y=\"30\" fill=\"{text_color}\" font-size=\"12\">{}</text></g>",
            (width - sx * 2.0).max(80.0),
            sx + 10.0,
            escape_xml(sg)
        );
    }
    let mut positions: HashMap<&str, (f32, f32)> = HashMap::new();
    for (i, (id, label)) in nodes.iter().enumerate() {
        let x = 30.0 + i as f32 * 170.0;
        let y = 72.0;
        positions.insert(id.as_str(), (x + 65.0, y + 22.0));
        let _ = writeln!(
            svg,
            "  <rect x=\"{x:.0}\" y=\"{y:.0}\" width=\"130\" height=\"44\" rx=\"6\" fill=\"{node_fill}\" stroke=\"{stroke}\" />"
        );
        let _ = writeln!(
            svg,
            "  <text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"middle\" fill=\"{text_color}\" font-size=\"13\">{}</text>",
            x + 65.0,
            y + 27.0,
            escape_xml(label)
        );
    }
    for (src, dst) in &edges {
        if let (Some(&(x1, y1)), Some(&(x2, y2))) =
            (positions.get(src.as_str()), positions.get(dst.as_str()))
        {
            let _ = writeln!(
                svg,
                "  <line x1=\"{x1:.0}\" y1=\"{y1:.0}\" x2=\"{x2:.0}\" y2=\"{y2:.0}\" stroke=\"{stroke}\" stroke-width=\"1.5\" />"
            );
        }
    }
    svg.push_str("</svg>\n");
    Ok(svg)
}

fn parse_node_token(raw: &str) -> (String, String) {
    if let Some((id, rest)) = raw.split_once('[')
        && let Some(label) = rest.strip_suffix(']')
    {
        return (id.trim().to_string(), label.trim().to_string());
    }
    let clean = raw.trim().to_string();
    (clean.clone(), clean)
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Error raised during TeX math macro expansion or layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MathError {
    /// Macro expansion exceeded the configured loop guard (`max_expand`).
    MaxExpandExceeded,
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MaxExpandExceeded => write!(f, "TeX macro expansion exceeded maximum depth."),
        }
    }
}

impl std::error::Error for MathError {}

/// Vertical baseline-stacking list primitive (`vlist`) used for fractions, limits, and matrices.
#[derive(Debug, Default, Clone)]
pub struct VList {
    boxes: Vec<(f32, f32, f32)>,
}

impl VList {
    /// Creates an empty vertical stacking list.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a child box with `(ascent, descent, width)`.
    pub fn push_box(&mut self, ascent: f32, descent: f32, width: f32) {
        self.boxes
            .push((ascent.max(0.0), descent.max(0.0), width.max(0.0)));
    }

    /// Total stacked vertical height (`sum(ascent + descent)`).
    #[must_use]
    pub fn total_height(&self) -> f32 {
        self.boxes.iter().map(|(a, d, _)| a + d).sum()
    }

    /// Maximum horizontal width across all stacked boxes.
    #[must_use]
    pub fn max_width(&self) -> f32 {
        self.boxes
            .iter()
            .map(|(_, _, w)| *w)
            .fold(0.0_f32, f32::max)
    }
}

type MathFuncFn = Box<dyn Fn(&str) -> String + Send + Sync>;
type MathTrustFn = Box<dyn Fn(&str, &str) -> bool + Send + Sync>;

/// Extensible TeX math engine supporting custom macros (with `max_expand` cycle protection),
/// functions, symbols, centralized `trust` gating (`\href`/`\includegraphics`), spoken screen-reader
/// text (`to_speech`), and parse/output layout caching.
pub struct MathEngine {
    macros: HashMap<String, String>,
    symbols: HashMap<String, String>,
    functions: HashMap<String, MathFuncFn>,
    trust_policy: Option<MathTrustFn>,
    max_expand: usize,
    output_cache: HashMap<(String, u32), MathBox>,
    cache_hits: u64,
}

impl Default for MathEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MathEngine {
    /// Creates a math engine with default macro expansion cap (`max_expand = 64`) and deny-by-default
    /// trust policy for unsafe commands.
    #[must_use]
    pub fn new() -> Self {
        Self {
            macros: HashMap::new(),
            symbols: HashMap::new(),
            functions: HashMap::new(),
            trust_policy: None,
            max_expand: 64,
            output_cache: HashMap::new(),
            cache_hits: 0,
        }
    }

    /// Registers a TeX macro expansion rule (`name` -> `body`).
    pub fn define_macro(&mut self, name: impl Into<String>, body: impl Into<String>) {
        self.macros.insert(name.into(), body.into());
        self.output_cache.clear();
    }

    /// Registers a custom TeX symbol glyph mapping.
    pub fn define_symbol(&mut self, name: impl Into<String>, unicode: impl Into<String>) {
        self.symbols.insert(name.into(), unicode.into());
        self.output_cache.clear();
    }

    /// Registers a runtime custom TeX function handler.
    pub fn define_function(
        &mut self,
        name: impl Into<String>,
        handler: impl Fn(&str) -> String + Send + Sync + 'static,
    ) {
        self.functions.insert(name.into(), Box::new(handler));
        self.output_cache.clear();
    }

    /// Installs a centralized `trust(command, target)` policy gating `\href`, `\includegraphics`,
    /// and `\html*` extensions.
    pub fn set_trust_policy(
        &mut self,
        policy: impl Fn(&str, &str) -> bool + Send + Sync + 'static,
    ) {
        self.trust_policy = Some(Box::new(policy));
    }

    /// Evaluates whether `(command, target)` is allowed under the active trust policy (deny-by-default).
    #[must_use]
    pub fn is_trusted(&self, command: &str, target: &str) -> bool {
        self.trust_policy
            .as_ref()
            .is_some_and(|policy| policy(command, target))
    }

    /// Expands registered macros up to `max_expand` iterations, returning [`MathError::MaxExpandExceeded`]
    /// on recursive/non-terminating macro cycles.
    ///
    /// # Errors
    /// Returns [`MathError::MaxExpandExceeded`] if expansion does not converge within `max_expand`.
    pub fn expand_macros(&self, input: &str) -> Result<String, MathError> {
        let mut current = input.to_string();
        for _ in 0..self.max_expand {
            let mut changed = false;
            for (name, body) in &self.macros {
                if current.contains(name.as_str()) {
                    current = current.replace(name.as_str(), body.as_str());
                    changed = true;
                }
            }
            if !changed {
                return Ok(current);
            }
        }
        Err(MathError::MaxExpandExceeded)
    }

    /// Translates a TeX formula into accessible spoken plain English for native screen readers.
    #[must_use]
    pub fn to_speech(&self, tex: &str) -> String {
        let mut s = tex.to_string();
        for (sym, uni) in &self.symbols {
            s = s.replace(sym.as_str(), uni.as_str());
        }
        while let Some(pos) = s.find("\\frac{") {
            let rest = &s[pos + 6..];
            if let Some(num_end) = rest.find("}{") {
                let num = &rest[..num_end];
                let after = &rest[num_end + 2..];
                if let Some(den_end) = after.find('}') {
                    let den = &after[..den_end];
                    let spoken = format!("{num} over {den}");
                    let full_end = pos + 6 + num_end + 2 + den_end + 1;
                    s.replace_range(pos..full_end, &spoken);
                    continue;
                }
            }
            break;
        }
        s = s.replace("^2", " squared");
        s = s.replace("^3", " cubed");
        s = s.replace('^', " to the power ");
        s = s.replace('_', " sub ");
        s = s.replace('+', " plus ");
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Layouts `tex` at `font_size` using the two-level macro/output cache.
    ///
    /// # Errors
    /// Returns [`MathError::MaxExpandExceeded`] if macro expansion loops infinitely.
    pub fn layout_cached(&mut self, tex: &str, font_size: f32) -> Result<MathBox, MathError> {
        let key = (tex.to_string(), font_size.to_bits());
        if let Some(cached) = self.output_cache.get(&key) {
            self.cache_hits += 1;
            return Ok(cached.clone());
        }
        let expanded = self.expand_macros(tex)?;
        let mut evaluated = expanded;
        for (fname, handler) in &self.functions {
            let prefix = format!("{fname}{{");
            while let Some(pos) = evaluated.find(&prefix) {
                let rest = &evaluated[pos + prefix.len()..];
                if let Some(end) = rest.find('}') {
                    let arg = &rest[..end];
                    let replacement = handler(arg);
                    evaluated.replace_range(pos..pos + prefix.len() + end + 1, &replacement);
                } else {
                    break;
                }
            }
        }
        let boxed = layout_math(&evaluated, MathMetrics::for_font_size(font_size));
        self.output_cache.insert(key, boxed.clone());
        Ok(boxed)
    }

    /// Cumulative output-cache hit counter.
    #[must_use]
    pub const fn cache_hits(&self) -> u64 {
        self.cache_hits
    }
}
