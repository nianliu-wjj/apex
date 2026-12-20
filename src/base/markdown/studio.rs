//! Dual-view Markdown editor state machine, MarkText-style block input rules, bidirectional
//! block-aligned sync scroll with 100ms echo suppression, preview-edit write-back patches,
//! Obsidian wiki link & cycle-safe embeds, Marp slide decks, single-file HTML export, and
//! deterministic input/block resource budgets.

use std::collections::HashSet;
use std::fmt::Write as _;

/// Echo suppression window (milliseconds) preventing bidirectional scroll feedback loops.
pub const ECHO_SUPPRESSION_MS: u64 = 100;

/// Active presentation mode of the single-source Markdown editor.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MarkdownViewMode {
    /// Raw Markdown source text view.
    Source,
    /// Single-buffer instant live preview where syntax markers remain true document text.
    #[default]
    LivePreview,
    /// Side-by-side split view synchronized via [`SyncScrollMap`].
    Split,
}

/// Evaluates MarkText-style block input prefixes at line start and returns a canonical block command.
#[must_use]
pub fn apply_block_input_rule(prefix: &str) -> Option<&'static str> {
    match prefix {
        "# " => Some("heading:1"),
        "## " => Some("heading:2"),
        "### " => Some("heading:3"),
        "#### " => Some("heading:4"),
        "> " => Some("blockquote"),
        "- [ ] " | "- [x] " | "- [X] " => Some("task_list"),
        "- " | "* " | "+ " => Some("bullet_list"),
        "---" | "***" => Some("thematic_break"),
        "```" => Some("code_fence"),
        _ => None,
    }
}

/// Mapping anchor connecting a source Markdown line span to a preview layout Y span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceAnchor {
    start_line: usize,
    end_line: usize,
    top_y: f32,
    bottom_y: f32,
}

impl SourceAnchor {
    /// Creates a source-to-preview block anchor.
    #[must_use]
    pub const fn new(start_line: usize, end_line: usize, top_y: f32, bottom_y: f32) -> Self {
        Self {
            start_line,
            end_line,
            top_y,
            bottom_y,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScrollDriver {
    None,
    Source,
    Preview,
}

/// Bidirectional block-aligned scroll synchronizer with 100ms echo suppression preventing reverse
/// feedback jitter in split editor/preview layouts.
#[derive(Debug, Clone)]
pub struct SyncScrollMap {
    anchors: Vec<SourceAnchor>,
    last_driver: ScrollDriver,
    last_event_ms: u64,
}

impl SyncScrollMap {
    /// Creates a synchronizer from ordered block anchors.
    #[must_use]
    pub fn new(anchors: Vec<SourceAnchor>) -> Self {
        Self {
            anchors,
            last_driver: ScrollDriver::None,
            last_event_ms: 0,
        }
    }

    /// Maps a fractional source line number to its interpolated preview Y coordinate, returning
    /// `None` if suppressed by a recent preview-driven scroll within 100ms.
    pub fn source_line_to_preview_y(&mut self, line: f32, now_ms: u64) -> Option<f32> {
        if self.last_driver == ScrollDriver::Preview
            && now_ms.saturating_sub(self.last_event_ms) < ECHO_SUPPRESSION_MS
        {
            return None;
        }
        self.last_driver = ScrollDriver::Source;
        self.last_event_ms = now_ms;
        for anchor in &self.anchors {
            let s0 = anchor.start_line as f32;
            let s1 = anchor.end_line.max(anchor.start_line + 1) as f32;
            if line >= s0 && line <= s1 {
                let ratio = ((line - s0) / (s1 - s0)).clamp(0.0, 1.0);
                return Some(anchor.top_y + (anchor.bottom_y - anchor.top_y) * ratio);
            }
        }
        self.anchors.last().map(|a| a.bottom_y)
    }

    /// Maps a preview Y coordinate back to its interpolated source line, returning `None` if
    /// suppressed by a recent source-driven scroll within 100ms.
    pub fn preview_y_to_source_line(&mut self, y: f32, now_ms: u64) -> Option<f32> {
        if self.last_driver == ScrollDriver::Source
            && now_ms.saturating_sub(self.last_event_ms) < ECHO_SUPPRESSION_MS
        {
            return None;
        }
        self.last_driver = ScrollDriver::Preview;
        self.last_event_ms = now_ms;
        for anchor in &self.anchors {
            if y >= anchor.top_y && y <= anchor.bottom_y {
                let span = (anchor.bottom_y - anchor.top_y).max(1e-4);
                let ratio = ((y - anchor.top_y) / span).clamp(0.0, 1.0);
                let s0 = anchor.start_line as f32;
                let s1 = anchor.end_line.max(anchor.start_line + 1) as f32;
                return Some(s0 + (s1 - s0) * ratio);
            }
        }
        self.anchors.last().map(|a| a.end_line as f32)
    }
}

/// Source-mapped write-back patch translating an inline preview edit on lines `[start_line..end_line)`
/// back into the canonical Markdown source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewEditPatch {
    start_line: usize,
    end_line: usize,
    replacement: String,
}

impl PreviewEditPatch {
    /// Creates a preview write-back patch targeting 0-based source lines `[start_line..end_line)`.
    #[must_use]
    pub fn new(start_line: usize, end_line: usize, replacement: impl Into<String>) -> Self {
        Self {
            start_line,
            end_line: end_line.max(start_line),
            replacement: replacement.into(),
        }
    }

    /// Applies the patch to `source` and returns the updated Markdown text.
    #[must_use]
    pub fn apply(&self, source: &str) -> String {
        let lines: Vec<&str> = source.lines().collect();
        let start = self.start_line.min(lines.len());
        let end = self.end_line.min(lines.len());
        let mut out = Vec::with_capacity(lines.len() + 1);
        out.extend(lines[..start].iter().copied());
        out.push(self.replacement.as_str());
        out.extend(lines[end..].iter().copied());
        out.join("\n")
    }
}

/// Parsed Obsidian-style `[[target]]` or `![[target#section]]` wiki link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLink {
    target: String,
    section: Option<String>,
    embed: bool,
}

impl WikiLink {
    /// Referenced note/asset target name.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Optional `#section` heading anchor.
    #[must_use]
    pub fn section(&self) -> Option<&str> {
        self.section.as_deref()
    }

    /// Whether the syntax used `![[...]]` transclusion embed form.
    #[must_use]
    pub const fn is_embed(&self) -> bool {
        self.embed
    }
}

/// Scans `text` for Obsidian-style wiki links and embeds (`[[...]]` and `![[...]]`).
#[must_use]
pub fn parse_wiki_links(text: &str) -> Vec<WikiLink> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i + 3 < bytes.len() {
        let (embed, start) = if bytes[i..].starts_with(b"![[") {
            (true, i + 3)
        } else if bytes[i..].starts_with(b"[[") {
            (false, i + 2)
        } else {
            i += 1;
            continue;
        };
        if let Some(rel_end) = text[start..].find("]]") {
            let inner = text[start..start + rel_end].trim();
            if !inner.is_empty() {
                let (target, section) = match inner.split_once('#') {
                    Some((t, s)) => (t.trim().to_string(), Some(s.trim().to_string())),
                    None => (inner.to_string(), None),
                };
                out.push(WikiLink {
                    target,
                    section,
                    embed,
                });
            }
            i = start + rel_end + 2;
        } else {
            break;
        }
    }
    out
}

/// Result of resolving recursive `![[target]]` embeds with depth limiting and cycle detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiEmbedResolution {
    expanded: String,
    had_cycle: bool,
}

impl WikiEmbedResolution {
    /// Expanded content up to `max_depth`.
    #[must_use]
    pub fn expanded(&self) -> &str {
        &self.expanded
    }

    /// Whether a cyclic transclusion reference was detected and broken.
    #[must_use]
    pub const fn had_cycle(&self) -> bool {
        self.had_cycle
    }
}

/// Resolves recursive Obsidian embeds starting at `root_target` up to `max_depth` (typically 2)
/// while breaking cycles deterministically.
pub fn resolve_wiki_embed(
    root_target: &str,
    max_depth: usize,
    mut loader: impl FnMut(&str) -> Option<String>,
) -> WikiEmbedResolution {
    let mut visited = HashSet::new();
    let mut had_cycle = false;
    let expanded = expand_embed_recursive(
        root_target,
        0,
        max_depth,
        &mut visited,
        &mut had_cycle,
        &mut loader,
    );
    WikiEmbedResolution {
        expanded,
        had_cycle,
    }
}

fn expand_embed_recursive(
    target: &str,
    depth: usize,
    max_depth: usize,
    visited: &mut HashSet<String>,
    had_cycle: &mut bool,
    loader: &mut impl FnMut(&str) -> Option<String>,
) -> String {
    if !visited.insert(target.to_string()) {
        *had_cycle = true;
        return format!("<!-- cycle: {target} -->");
    }
    let Some(content) = loader(target) else {
        visited.remove(target);
        return String::new();
    };
    if depth >= max_depth {
        // 深度上限处扫描子嵌入是否构成环后再停止展开。
        for link in parse_wiki_links(&content) {
            if link.is_embed() && visited.contains(link.target()) {
                *had_cycle = true;
            }
        }
        visited.remove(target);
        return content;
    }
    let mut out = content.clone();
    for link in parse_wiki_links(&content) {
        if link.is_embed() {
            let nested = expand_embed_recursive(
                link.target(),
                depth + 1,
                max_depth,
                visited,
                had_cycle,
                loader,
            );
            let token = format!("![[{}]]", link.target());
            out = out.replace(&token, &nested);
        }
    }
    visited.remove(target);
    out
}

/// Parsed Marp presentation slide deck (`marp: true` frontmatter split by top-level `---`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarpDeck {
    is_marp: bool,
    slides: Vec<String>,
}

impl MarpDeck {
    /// Whether the document declared `marp: true` in its YAML frontmatter.
    #[must_use]
    pub const fn is_marp(&self) -> bool {
        self.is_marp
    }

    /// Individual slide Markdown bodies.
    #[must_use]
    pub fn slides(&self) -> &[String] {
        &self.slides
    }
}

/// Parses YAML frontmatter (`marp: true`) and splits top-level `---` horizontal rules into slides.
#[must_use]
pub fn parse_marp_slides(markdown: &str) -> MarpDeck {
    let mut lines = markdown.lines();
    let mut is_marp = false;
    let mut body_lines: Vec<&str> = Vec::new();
    if lines.next().map(str::trim) == Some("---") {
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
            if line.trim().eq_ignore_ascii_case("marp: true") {
                is_marp = true;
            }
        }
        body_lines.extend(lines);
    } else {
        body_lines.extend(markdown.lines());
    }
    let mut slides = Vec::new();
    let mut current = Vec::new();
    let mut in_fence = false;
    for line in body_lines {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence && line.trim() == "---" {
            let slide = current.join("\n").trim().to_string();
            if !slide.is_empty() {
                slides.push(slide);
            }
            current.clear();
        } else {
            current.push(line);
        }
    }
    let tail = current.join("\n").trim().to_string();
    if !tail.is_empty() {
        slides.push(tail);
    }
    MarpDeck { is_marp, slides }
}

/// Exports `markdown` to a self-contained single-file HTML document with embedded CSS, heading TOC
/// anchors, HTML-escaped body text, and preserved Mermaid code fences for lossless degradation.
#[must_use]
pub fn export_single_file_html(title: &str, markdown: &str) -> String {
    let mut html = String::new();
    let _ = writeln!(html, "<!doctype html><html><head><meta charset=\"utf-8\">");
    let _ = writeln!(html, "<title>{}</title>", escape_html(title));
    html.push_str(
        "<style>body{font-family:system-ui,sans-serif;max-width:860px;margin:2rem auto;line-height:1.6}pre{padding:12px;background:#f4f6fa;overflow:auto}</style></head><body>\n",
    );
    let mut in_fence = false;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if let Some(lang) = trimmed.strip_prefix("```") {
            if !in_fence {
                in_fence = true;
                let cls = if lang.trim().is_empty() {
                    String::from("language-text")
                } else {
                    format!("language-{}", escape_html(lang.trim()))
                };
                let _ = writeln!(html, "<pre><code class=\"{cls}\">");
            } else {
                in_fence = false;
                html.push_str("</code></pre>\n");
            }
            continue;
        }
        if in_fence {
            let _ = writeln!(html, "{}", escape_html(line));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            let slug = slugify(rest);
            let _ = writeln!(html, "<h1 id=\"{slug}\">{}</h1>", escape_html(rest));
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            let slug = slugify(rest);
            let _ = writeln!(html, "<h2 id=\"{slug}\">{}</h2>", escape_html(rest));
        } else if !trimmed.is_empty() {
            let _ = writeln!(html, "<p>{}</p>", escape_html(trimmed));
        }
    }
    if in_fence {
        html.push_str("</code></pre>\n");
    }
    html.push_str("</body></html>\n");
    html
}

/// Hard resource-budget thresholds protecting Markdown preview against adversarial huge inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkdownBudget {
    max_input_bytes: usize,
    max_block_bytes: usize,
}

impl MarkdownBudget {
    /// ZMark-aligned safety thresholds: 8 MiB document input, 64 KiB single code/diagram block.
    pub const DEFAULT: Self = Self {
        max_input_bytes: 8 * 1024 * 1024,
        max_block_bytes: 64 * 1024,
    };

    /// Validates `input` against `max_input_bytes`.
    ///
    /// # Errors
    /// Returns an error string when `input.len() > max_input_bytes`.
    pub fn validate_input(self, input: &str) -> Result<(), String> {
        if input.len() > self.max_input_bytes {
            return Err(format!(
                "markdown input {} bytes exceeds {} limit",
                input.len(),
                self.max_input_bytes
            ));
        }
        Ok(())
    }

    /// Maximum bytes allowed per single syntax/code block.
    #[must_use]
    pub const fn max_block_bytes(self) -> usize {
        self.max_block_bytes
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn slugify(heading: &str) -> String {
    heading
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}
