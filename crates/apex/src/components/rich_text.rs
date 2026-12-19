//! Element-level rich inline text (`TextSpan`, `TextOverflow::Ellipsis`/`LineClamp`, link hit
//! testing) and built-in 200+ vector SVG `IconRegistry` with size/color caching and sanitization.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use apex::core::{Color, Rect};

use crate::components::{ColorToken, Element, TextDecoration, Theme};

/// Overflow handling strategy for single- and multi-line text elements.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TextOverflow {
    /// Hard clip at container edge.
    #[default]
    Clip,
    /// Single-line truncation ending with `…`.
    Ellipsis,
    /// Multi-line truncation capping at `N` visible lines and ending the final line with `…`.
    LineClamp(u16),
}

/// Inline styled text run participating in a [`RichTextModel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    text: String,
    color: Option<Color>,
    weight: Option<u16>,
    underline: bool,
    line_through: bool,
    tabular_numbers: bool,
    link: Option<String>,
}

impl TextSpan {
    /// Creates a plain inline text span.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            color: None,
            weight: None,
            underline: false,
            line_through: false,
            tabular_numbers: false,
            link: None,
        }
    }

    /// Sets explicit foreground color.
    #[must_use]
    pub const fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets explicit font weight (`100..=900`).
    #[must_use]
    pub const fn with_weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Enables or disables underline decoration.
    #[must_use]
    pub const fn with_underline(mut self, underline: bool) -> Self {
        self.underline = underline;
        self
    }

    /// Enables or disables strike-through decoration.
    #[must_use]
    pub const fn with_line_through(mut self, line_through: bool) -> Self {
        self.line_through = line_through;
        self
    }

    /// Enables tabular numerals (`tnum`).
    #[must_use]
    pub const fn with_tabular_numbers(mut self, enabled: bool) -> Self {
        self.tabular_numbers = enabled;
        self
    }

    /// Attaches a navigable hyperlink URL to this span.
    #[must_use]
    pub fn with_link(mut self, href: impl Into<String>) -> Self {
        self.link = Some(href.into());
        self
    }

    /// Span text payload.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Optional hyperlink URL.
    #[must_use]
    pub fn link(&self) -> Option<&str> {
        self.link.as_deref()
    }
}

/// Clamped line output returned by [`RichTextModel::layout_clamped`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClampedTextLayout {
    lines: Vec<String>,
    truncated: bool,
}

impl ClampedTextLayout {
    /// Visible wrapped lines (ending with `…` when truncated).
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Whether overflow clamping truncated trailing content.
    #[must_use]
    pub const fn is_truncated(&self) -> bool {
        self.truncated
    }
}

/// Component-level rich text model supporting inline spans, hyperlink hit testing, multi-line
/// ellipsis clamping, and projection to an Apex [`Element`].
#[derive(Debug, Clone)]
pub struct RichTextModel {
    spans: Vec<TextSpan>,
    overflow: TextOverflow,
    span_ranges: Vec<Range<usize>>,
    plain: String,
}

impl RichTextModel {
    /// Creates a rich text model from ordered inline [`TextSpan`]s.
    #[must_use]
    pub fn new(spans: Vec<TextSpan>) -> Self {
        let mut plain = String::new();
        let mut span_ranges = Vec::with_capacity(spans.len());
        for span in &spans {
            let start = plain.len();
            plain.push_str(&span.text);
            span_ranges.push(start..plain.len());
        }
        Self {
            spans,
            overflow: TextOverflow::Clip,
            span_ranges,
            plain,
        }
    }

    /// Configures text overflow / line clamping behavior.
    #[must_use]
    pub const fn with_overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Concatenated plain UTF-8 text.
    #[must_use]
    pub fn plain_text(&self) -> &str {
        &self.plain
    }

    /// Returns the hyperlink URL covering UTF-8 `byte_offset`, if any.
    #[must_use]
    pub fn hit_test_link(&self, byte_offset: usize) -> Option<&str> {
        self.span_ranges
            .iter()
            .zip(&self.spans)
            .find(|(r, _)| r.contains(&byte_offset))
            .and_then(|(_, span)| span.link.as_deref())
    }

    /// Wraps text to at most `max_chars_per_line` characters and applies [`TextOverflow`].
    #[must_use]
    pub fn layout_clamped(&self, max_chars_per_line: usize) -> ClampedTextLayout {
        let limit = max_chars_per_line.max(2);
        let max_lines = match self.overflow {
            TextOverflow::Clip => usize::MAX,
            TextOverflow::Ellipsis => 1,
            TextOverflow::LineClamp(n) => usize::from(n.max(1)),
        };
        let mut lines = Vec::new();
        let mut current = String::new();
        let mut count = 0usize;
        for ch in self.plain.chars() {
            if ch == '\n' {
                lines.push(std::mem::take(&mut current));
                count = 0;
                continue;
            }
            if count >= limit {
                lines.push(std::mem::take(&mut current));
                count = 0;
            }
            current.push(ch);
            count += 1;
        }
        if !current.is_empty() || lines.is_empty() {
            lines.push(current);
        }
        let truncated = lines.len() > max_lines;
        if truncated {
            lines.truncate(max_lines);
            if matches!(
                self.overflow,
                TextOverflow::Ellipsis | TextOverflow::LineClamp(_)
            ) && let Some(last) = lines.last_mut()
            {
                let mut chars: Vec<char> = last.chars().collect();
                if chars.len() >= limit {
                    chars.truncate(limit.saturating_sub(1));
                } else if !chars.is_empty() {
                    chars.pop();
                }
                chars.push('…');
                *last = chars.into_iter().collect();
            }
        }
        ClampedTextLayout { lines, truncated }
    }

    /// Projects this rich text model into a retained view, honoring `overflow` (`Ellipsis` / `LineClamp`).
    pub fn to_element(&self, theme: &Theme) -> Element {
        match self.overflow {
            TextOverflow::Ellipsis | TextOverflow::LineClamp(_) => {
                let clamped = self.layout_clamped(48);
                let rows: Vec<Element> = clamped
                    .lines
                    .into_iter()
                    .map(|line| {
                        Element::text(line).foreground(theme.color(ColorToken::Text).into())
                    })
                    .collect();
                return Element::column(rows).gap(2.0).clip(true);
            }
            TextOverflow::Clip => {}
        }
        let children: Vec<Element> = self
            .spans
            .iter()
            .map(|span| Self::build_span_element(span, theme, None))
            .collect();
        Element::row(children)
    }

    /// 交互式富文本投影：带 `link` 的 span 渲染为可点击激活元素并触发 `on_link(url)`。
    pub fn to_element_interactive(
        &self,
        theme: &Theme,
        on_link: impl Fn(String) + 'static,
    ) -> Element {
        let on_link: std::rc::Rc<dyn Fn(String)> = std::rc::Rc::new(on_link);
        let children: Vec<Element> = self
            .spans
            .iter()
            .map(|span| Self::build_span_element(span, theme, Some(std::rc::Rc::clone(&on_link))))
            .collect();
        Element::row(children)
    }

    fn build_span_element(
        span: &TextSpan,
        theme: &Theme,
        on_link: Option<std::rc::Rc<dyn Fn(String)>>,
    ) -> Element {
        let mut el = if let (Some(url), Some(handler)) = (&span.link, on_link) {
            let url_owned = url.clone();
            Element::button(span.text.as_str(), move || handler(url_owned.clone()))
                .background_token(ColorToken::Canvas)
                .padding(0.0)
        } else {
            Element::text(span.text.as_str())
        };
        if let Some(color) = span.color {
            el = el.foreground(color.into());
        } else if span.link.is_some() {
            el = el.foreground(theme.color(ColorToken::Action).into());
        }
        if span.underline || span.link.is_some() {
            el = el.text_decoration(TextDecoration::Underline);
        } else if span.line_through {
            el = el.text_decoration(TextDecoration::LineThrough);
        }
        if span.tabular_numbers {
            el = el.tabular_numbers(true);
        }
        el
    }
}

/// 独立 Ellipsis 文本截断与展开/收起组件（`MISSING-FEATURES-REQUIREMENTS.md` & `CREMA-PARITY.md`）。
pub fn ellipsis_view(
    text: &str,
    max_chars: usize,
    expanded: bool,
    config: &crate::components::UiConfig,
    on_toggle: impl Fn(bool) + 'static,
) -> Element {
    let limit = max_chars.max(1);
    let chars: Vec<char> = text.chars().collect();
    let needs_clamp = chars.len() > limit;
    let display = if !needs_clamp || expanded {
        text.to_owned()
    } else {
        let mut s: String = chars.iter().take(limit.saturating_sub(1)).collect();
        s.push('…');
        s
    };
    let mut children = vec![
        Element::text(display)
            .foreground_token(ColorToken::Text)
            .accessibility_label(text.to_owned()),
    ];
    if needs_clamp {
        let next = !expanded;
        let toggle_label = if expanded {
            config.text_resolved("collapse")
        } else {
            config.text_resolved("expand")
        };
        children.push(crate::components::widgets::button_view(
            toggle_label,
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            move || on_toggle(next),
        ));
    }
    Element::row(children)
        .gap(6.0)
        .theme(config.theme())
        .direction(config.direction())
}

/// Stable logical identifier for a vector icon inside [`IconRegistry`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconId(String);

impl IconId {
    /// Creates an icon identifier from a canonical lowercase name (e.g., `"search"`, `"settings"`).
    #[must_use]
    pub fn named(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Icon name string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Vector SVG icon definition carrying logical viewBox, sanitized path `d` data, and fill flag.
#[derive(Debug, Clone, PartialEq)]
pub struct IconDef {
    view_box: Rect,
    path_data: Arc<str>,
    filled: bool,
}

impl IconDef {
    /// Creates a vector icon definition.
    #[must_use]
    pub fn new(view_box: Rect, path_data: impl Into<Arc<str>>, filled: bool) -> Self {
        Self {
            view_box,
            path_data: path_data.into(),
            filled,
        }
    }

    /// Logical icon viewBox (typically `24 x 24`).
    #[must_use]
    pub const fn view_box(&self) -> Rect {
        self.view_box
    }

    /// Sanitized SVG path command string.
    #[must_use]
    pub fn path_data(&self) -> &str {
        &self.path_data
    }

    /// Whether the icon renders filled vs stroked.
    #[must_use]
    pub const fn is_filled(&self) -> bool {
        self.filled
    }
}

/// Built-in 200+ vector icon catalog with sanitized custom SVG ingestion and `(id, size, tint)`
/// raster atlas key caching for single-batch icon rendering.
#[derive(Debug, Default, Clone)]
pub struct IconRegistry {
    icons: HashMap<IconId, IconDef>,
    raster_cache: HashMap<(String, u16, u32), u64>,
    next_cache_id: u64,
    cache_hits: u64,
}

const BUILTIN_ICON_NAMES: &[&str] = &[
    "search",
    "settings",
    "home",
    "user",
    "users",
    "file",
    "folder",
    "folder-open",
    "plus",
    "minus",
    "close",
    "check",
    "check-circle",
    "x-circle",
    "alert-circle",
    "alert-triangle",
    "info",
    "help-circle",
    "chevron-up",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "arrow-up",
    "arrow-down",
    "arrow-left",
    "arrow-right",
    "refresh",
    "rotate-cw",
    "rotate-ccw",
    "download",
    "upload",
    "share",
    "link",
    "external-link",
    "copy",
    "clipboard",
    "scissors",
    "trash",
    "edit",
    "pen",
    "save",
    "printer",
    "eye",
    "eye-off",
    "lock",
    "unlock",
    "key",
    "shield",
    "shield-check",
    "bell",
    "bell-off",
    "mail",
    "inbox",
    "send",
    "message-square",
    "phone",
    "video",
    "camera",
    "image",
    "film",
    "music",
    "volume",
    "volume-2",
    "volume-x",
    "mic",
    "mic-off",
    "play",
    "pause",
    "stop",
    "skip-back",
    "skip-forward",
    "fast-forward",
    "rewind",
    "calendar",
    "clock",
    "timer",
    "alarm",
    "sun",
    "moon",
    "cloud",
    "cloud-rain",
    "zap",
    "flame",
    "star",
    "heart",
    "bookmark",
    "tag",
    "flag",
    "pin",
    "map",
    "map-pin",
    "compass",
    "globe",
    "wifi",
    "wifi-off",
    "bluetooth",
    "battery",
    "cpu",
    "hard-drive",
    "server",
    "database",
    "terminal",
    "code",
    "git-branch",
    "git-commit",
    "git-merge",
    "git-pull-request",
    "bug",
    "wrench",
    "hammer",
    "sliders",
    "filter",
    "sort-asc",
    "sort-desc",
    "grid",
    "list",
    "columns",
    "layout",
    "sidebar",
    "panel-left",
    "panel-right",
    "panel-bottom",
    "maximize",
    "minimize",
    "move",
    "zoom-in",
    "zoom-out",
    "crop",
    "layers",
    "box",
    "package",
    "archive",
    "book",
    "book-open",
    "graduation-cap",
    "briefcase",
    "shopping-cart",
    "credit-card",
    "dollar-sign",
    "percent",
    "bar-chart",
    "line-chart",
    "pie-chart",
    "activity",
    "trending-up",
    "trending-down",
    "award",
    "gift",
    "coffee",
    "smile",
    "frown",
    "meh",
    "thumbs-up",
    "thumbs-down",
    "anchor",
    "aperture",
    "at-sign",
    "bold",
    "italic",
    "underline",
    "strikethrough",
    "align-left",
    "align-center",
    "align-right",
    "align-justify",
    "list-ordered",
    "quote",
    "heading",
    "table",
    "paperclip",
    "hash",
    "command",
    "option",
    "shift",
    "corner-down-left",
    "corner-up-right",
    "log-in",
    "log-out",
    "power",
    "radio",
    "rss",
    "target",
    "thermometer",
    "umbrella",
    "watch",
    "accessibility",
    "sparkles",
    "wand",
    "palette",
    "pipette",
    "compass-rose",
    "rocket",
    "satellite",
    "shield-alert",
    "file-code",
    "file-text",
    "file-json",
    "file-spreadsheet",
    "folder-plus",
    "folder-minus",
    "split-horizontal",
    "split-vertical",
    "dock-left",
    "dock-right",
    "dock-bottom",
    "qr-code",
    "scan",
    "fingerprint",
    "history",
    "undo",
    "redo",
];

impl IconRegistry {
    /// Creates a registry pre-populated with 200+ built-in vector UI icons.
    #[must_use]
    pub fn with_builtins() -> Self {
        let mut reg = Self::default();
        let default_vb = Rect::from_xywh(0.0, 0.0, 24.0, 24.0);
        if let Some(vb) = default_vb {
            // 先用 apex-icons 的 360 个真实 Lucide 几何填充；未收录的名字回退到
            // 一条可见的占位轮廓。早期实现给全部 211 个名字共用同一条模板路径，
            // 导致所有内置图标看起来完全一样——那是缺陷，不是占位设计。
            for icon in apex::icons::ICONS {
                reg.icons.insert(
                    IconId::named(icon.name()),
                    IconDef::new(vb, icon.path(), false),
                );
            }
            for &name in BUILTIN_ICON_NAMES {
                if reg.icons.contains_key(&IconId::named(name)) {
                    continue;
                }
                reg.icons.insert(
                    IconId::named(name),
                    IconDef::new(vb, "M4 4 L20 4 L20 20 L4 20 Z", false),
                );
            }
        }
        reg
    }

    /// Number of registered icons.
    #[must_use]
    pub fn len(&self) -> usize {
        self.icons.len()
    }

    /// Returns whether the registry is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.icons.is_empty()
    }

    /// Looks up an [`IconDef`] by [`IconId`].
    #[must_use]
    pub fn get(&self, id: IconId) -> Option<&IconDef> {
        self.icons.get(&id)
    }

    /// Lists all registered icon names sorted alphabetically (for IconBrowser UI).
    #[must_use]
    pub fn list_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.icons.keys().map(IconId::as_str).collect();
        names.sort_unstable();
        names
    }

    /// Sanitizes an external SVG snippet (stripping `<script>`, `<foreignObject>`, inline `on*=`
    /// handlers, and `javascript:` URIs) and validates its `<path d="...">` command alphabet before
    /// registering under `name`.
    ///
    /// # Errors
    /// Returns an error if no valid, safe `<path d="...">` is found.
    pub fn register_sanitized_svg(&mut self, name: &str, svg: &str) -> Result<(), String> {
        // 先彻底剥离 <script> / <foreignObject> 块与内联 on*= 事件属性，防止恶意 SVG 注入。
        let mut cleaned = svg.to_string();
        for tag in ["script", "foreignobject"] {
            let open = format!("<{tag}");
            let close = format!("</{tag}>");
            loop {
                let lower = cleaned.to_ascii_lowercase();
                let Some(s) = lower.find(&open) else {
                    break;
                };
                if let Some(rel_e) = lower[s..].find(&close) {
                    cleaned.replace_range(s..s + rel_e + close.len(), "");
                } else {
                    cleaned.truncate(s);
                    break;
                }
            }
        }
        let lower_clean = cleaned.to_ascii_lowercase();
        if lower_clean.contains("javascript:") {
            return Err(String::from("SVG contains forbidden javascript: URI"));
        }
        // 仅从 <path ...> 标签内提取 `d="..."` 并校验路径字符集，彻底规避标签上任何 on*= 属性。
        let path_pos = lower_clean
            .find("<path")
            .ok_or_else(|| String::from("SVG contains no <path> element"))?;
        let path_slice = &cleaned[path_pos..];
        let path_end = path_slice
            .find('>')
            .ok_or_else(|| String::from("unterminated <path> element"))?;
        let tag_body = &path_slice[..path_end];
        let d_start = tag_body
            .find("d=\"")
            .ok_or_else(|| String::from("SVG contains no path `d` attribute"))?
            + 3;
        let rest = &tag_body[d_start..];
        let d_end = rest
            .find('"')
            .ok_or_else(|| String::from("unterminated SVG path `d` attribute"))?;
        let d_val = rest[..d_end].trim();
        if d_val.is_empty()
            || !d_val.bytes().all(|b| {
                b.is_ascii_digit()
                    || b.is_ascii_whitespace()
                    || matches!(
                        b,
                        b'M' | b'm'
                            | b'L'
                            | b'l'
                            | b'H'
                            | b'h'
                            | b'V'
                            | b'v'
                            | b'C'
                            | b'c'
                            | b'S'
                            | b's'
                            | b'Q'
                            | b'q'
                            | b'T'
                            | b't'
                            | b'A'
                            | b'a'
                            | b'Z'
                            | b'z'
                            | b'.'
                            | b','
                            | b'+'
                            | b'-'
                    )
            })
        {
            return Err(String::from("SVG path `d` contains disallowed characters"));
        }
        let vb = Rect::from_xywh(0.0, 0.0, 24.0, 24.0)
            .ok_or_else(|| String::from("invalid icon viewBox"))?;
        self.icons.insert(
            IconId::named(name),
            IconDef::new(vb, d_val.to_string(), false),
        );
        Ok(())
    }

    /// Resolves or allocates a deterministic atlas key for `(icon, size_px, tint)` enabling
    /// single-batch icon drawing across repeated uses.
    ///
    /// # Errors
    /// Returns an error if `id` is not registered.
    pub fn cache_raster_key(
        &mut self,
        id: IconId,
        size_px: u16,
        tint: Color,
    ) -> Result<u64, String> {
        if !self.icons.contains_key(&id) {
            return Err(format!("unknown icon `{}`", id.as_str()));
        }
        let key = (id.0, size_px.max(8), tint.rgb32());
        if let Some(&cached) = self.raster_cache.get(&key) {
            self.cache_hits += 1;
            return Ok(cached);
        }
        self.next_cache_id = self.next_cache_id.wrapping_add(1);
        let handle = self.next_cache_id;
        self.raster_cache.insert(key, handle);
        Ok(handle)
    }

    /// Cumulative icon raster-cache hit count.
    #[must_use]
    pub const fn cache_hits(&self) -> u64 {
        self.cache_hits
    }
}
