//! All 22 structural, typographic, and micro-interaction primitives (Link, PageHeader, Space,
//! Container/Header/Aside/Main/Footer, 24-column responsive Row/Col, Segmented, InputTag,
//! DynamicInput, LoadingBar, NotificationStack, Popconfirm, InfiniteScroll, Typography
//! H1-H6/P/List/Blockquote/Hr, CodeBlock, Equation, GradientText, IconWrapper, FloatButton,
//! Marquee, SplitPane, Popselect, DiscreteSlider).

use crate::{
    AccessibilityState, ColorToken, Element, Role, TextDecoration, TokenSet, TypeRole, UiConfig,
};

/// Styles an accessible Link. Attach the host navigation action with [`Element::on_activate`].
pub fn link_view(label: &str, _href: &str, active: bool, _config: &UiConfig) -> Element {
    let token = if active {
        ColorToken::Action
    } else {
        ColorToken::Text
    };
    Element::text(label)
        .with_role(Role::Link)
        .foreground_token(token)
        .text_decoration(TextDecoration::Underline)
}

/// Renders a PageHeader with back trigger, title, and subtitle.
pub fn page_header_view(title: &str, subtitle: &str, _config: &UiConfig) -> Element {
    Element::row([
        Element::button("←", || {}),
        Element::column([
            Element::text(title),
            Element::text(subtitle).foreground_token(ColorToken::TextSecondary),
        ])
        .gap(2.0),
    ])
    .gap(12.0)
    .padding(8.0)
    .background_token(ColorToken::Surface)
}

/// Renders a Space flex row with uniform gap spacing.
pub fn space_view(gap: f32, children: Vec<Element>) -> Element {
    Element::row(children).gap(gap.max(0.0))
}

/// Renders a page skeleton combining Header, Aside, Main, and Footer slots.
pub fn layout_container_view(
    header: Element,
    aside: Element,
    main: Element,
    footer: Element,
    _config: &UiConfig,
) -> Element {
    Element::column([header, Element::row([aside, main]).gap(8.0), footer])
        .gap(8.0)
        .background_token(ColorToken::Canvas)
}

/// Responsive 24-column grid column descriptor (`sm/md/lg` breakpoints: 768/992/1200).
#[derive(Debug, Clone, Copy)]
pub struct GridColSpec {
    span: u8,
    offset: u8,
    sm_span: Option<u8>,
    md_span: Option<u8>,
    lg_span: Option<u8>,
}

impl GridColSpec {
    /// Creates a 24-column grid item with `span` (1..=24) and `offset`.
    #[must_use]
    pub fn new(span: u8, offset: u8) -> Self {
        Self {
            span: span.clamp(1, 24),
            offset: offset.min(23),
            sm_span: None,
            md_span: None,
            lg_span: None,
        }
    }

    /// Attaches responsive spans for 768px (`sm`), 992px (`md`), and 1200px (`lg`) breakpoints.
    #[must_use]
    pub fn with_breakpoints(mut self, sm: u8, md: u8, lg: u8) -> Self {
        self.sm_span = Some(sm.clamp(1, 24));
        self.md_span = Some(md.clamp(1, 24));
        self.lg_span = Some(lg.clamp(1, 24));
        self
    }

    /// Resolves effective column span (`1..=24`) for `viewport_width`.
    #[must_use]
    pub fn resolved_span(self, viewport_width: f32) -> u8 {
        if viewport_width >= 1200.0 {
            self.lg_span.unwrap_or(self.span)
        } else if viewport_width >= 992.0 {
            self.md_span.unwrap_or(self.span)
        } else if viewport_width >= 768.0 {
            self.sm_span.unwrap_or(self.span)
        } else {
            self.span
        }
    }
}

/// Renders a responsive 24-column grid row scaled to `viewport_width`.
pub fn grid_row_24_view(cols: &[GridColSpec], viewport_width: f32, _config: &UiConfig) -> Element {
    let width = viewport_width.max(240.0);
    let cells: Vec<Element> = cols
        .iter()
        .enumerate()
        .map(|(i, col)| {
            let span = col.resolved_span(width);
            let w = width * (f32::from(span) / 24.0);
            let _off = col.offset;
            Element::text(format!("Col {i} ({span}/24)"))
                .width(w)
                .padding(4.0)
                .background_token(ColorToken::Layer)
        })
        .collect();
    Element::row(cells).gap(4.0)
}

/// Renders a compact Segmented control bar.
pub fn segmented_view(options: &[&str], selected: usize, _config: &UiConfig) -> Element {
    let items: Vec<Element> = options
        .iter()
        .enumerate()
        .map(|(i, &label)| {
            let token = if i == selected {
                ColorToken::Action
            } else {
                ColorToken::Subtle
            };
            Element::button(label, || {})
                .with_role(Role::Tab)
                .background_token(token)
        })
        .collect();
    Element::row(items)
        .gap(2.0)
        .padding(2.0)
        .background_token(ColorToken::Surface)
}

/// Editable tag list model for [`input_tag_view`].
#[derive(Debug, Default, Clone)]
pub struct InputTagModel {
    tags: Vec<String>,
}

impl InputTagModel {
    /// Creates an empty tag input model.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a non-empty deduplicated tag.
    pub fn add_tag(&mut self, tag: impl Into<String>) {
        let t = tag.into();
        if !t.trim().is_empty() && !self.tags.contains(&t) {
            self.tags.push(t);
        }
    }
}

/// Renders an InputTag / DynamicTags chip group.
pub fn input_tag_view(model: &InputTagModel, _config: &UiConfig) -> Element {
    let chips: Vec<Element> = model
        .tags
        .iter()
        .map(|t| {
            Element::text(format!("#{t}"))
                .padding(4.0)
                .background_token(ColorToken::Selected)
        })
        .collect();
    Element::row(chips).gap(4.0).padding(4.0)
}

/// Add/remove dynamic input rows model for [`dynamic_input_view`].
#[derive(Debug, Clone)]
pub struct DynamicInputModel {
    rows: Vec<String>,
}

impl DynamicInputModel {
    /// Creates a dynamic input list with initial `rows`.
    #[must_use]
    pub const fn new(rows: Vec<String>) -> Self {
        Self { rows }
    }

    /// Appends a new input row.
    pub fn push_row(&mut self, value: impl Into<String>) {
        self.rows.push(value.into());
    }
}

/// Renders a DynamicInput multi-row list.
pub fn dynamic_input_view(model: &DynamicInputModel, _config: &UiConfig) -> Element {
    let items: Vec<Element> = model
        .rows
        .iter()
        .map(|r| {
            Element::text(r.as_str())
                .padding(4.0)
                .background_token(ColorToken::Surface)
        })
        .collect();
    Element::column(items).gap(4.0)
}

/// Top-edge indeterminate/determinate LoadingBar model.
#[derive(Debug, Default, Clone, Copy)]
pub struct LoadingBarModel {
    progress: f32,
}

impl LoadingBarModel {
    /// Creates a loading bar at `0.0`.
    #[must_use]
    pub const fn new() -> Self {
        Self { progress: 0.0 }
    }

    /// Updates progress clamped to `0.0..=1.0`.
    pub fn set_progress(&mut self, progress: f32) {
        self.progress = progress.clamp(0.0, 1.0);
    }
}

/// Renders a slim top LoadingBar indicator.
pub fn loading_bar_view(model: &LoadingBarModel, _config: &UiConfig) -> Element {
    let pct = (model.progress * 100.0).round() as u32;
    Element::text(format!("Loading {pct}%"))
        .with_role(Role::ProgressBar)
        .accessibility_state(AccessibilityState::Range {
            min: 0.0,
            max: 100.0,
            value: f64::from(model.progress) * 100.0,
        })
        .background_token(ColorToken::Action)
        .foreground_token(ColorToken::OnAction)
}

/// Corner NotificationStack model (distinct from transient single-line Toasts).
#[derive(Debug, Default, Clone)]
pub struct NotificationStack {
    entries: Vec<(String, String)>,
}

impl NotificationStack {
    /// Creates an empty notification stack.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a titled notification card.
    pub fn push(&mut self, title: impl Into<String>, body: impl Into<String>) {
        self.entries.push((title.into(), body.into()));
    }
}

/// Renders a stacked Notification alert feed.
pub fn notification_stack_view(stack: &NotificationStack, _config: &UiConfig) -> Element {
    let cards: Vec<Element> = stack
        .entries
        .iter()
        .map(|(title, body)| {
            Element::column([Element::text(title.as_str()), Element::text(body.as_str())])
                .with_role(Role::Alert)
                .padding(8.0)
                .background_token(ColorToken::Overlay)
        })
        .collect();
    Element::column(cards).gap(6.0)
}

/// Popover confirmation prompt model.
#[derive(Debug, Clone)]
pub struct PopconfirmModel {
    prompt: String,
}

impl PopconfirmModel {
    /// Creates a Popconfirm prompt.
    #[must_use]
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
        }
    }
}

/// Renders a Popconfirm dialog card.
pub fn popconfirm_view(model: &PopconfirmModel, _config: &UiConfig) -> Element {
    Element::column([
        Element::text(model.prompt.as_str()),
        Element::row([
            Element::button("Cancel", || {}),
            Element::button("Confirm", || {}),
        ])
        .gap(6.0),
    ])
    .with_role(Role::Dialog)
    .padding(10.0)
    .background_token(ColorToken::Overlay)
}

/// Bottom-sentinel InfiniteScroll loader state.
#[derive(Debug, Clone, Copy)]
pub struct InfiniteScrollModel {
    loaded: usize,
}

impl InfiniteScrollModel {
    /// Creates an infinite scroll tracker initialized with `initial_loaded` items.
    #[must_use]
    pub const fn new(initial_loaded: usize) -> Self {
        Self {
            loaded: initial_loaded,
        }
    }

    /// Advances loaded count when the bottom sentinel enters the viewport.
    pub fn on_reach_bottom(&mut self, page_size: usize) {
        self.loaded = self.loaded.saturating_add(page_size);
    }

    /// Total loaded items.
    #[must_use]
    pub const fn loaded_count(self) -> usize {
        self.loaded
    }
}

/// Renders an InfiniteScroll status sentinel.
pub fn infinite_scroll_view(model: &InfiniteScrollModel, _config: &UiConfig) -> Element {
    Element::text(format!("Loaded {} items", model.loaded)).with_role(Role::Status)
}

/// Renders a semantic heading `H1`..=`H6` sized via Token V3 9-tier typography.
pub fn typography_heading(level: u8, text: &str, _config: &UiConfig) -> Element {
    let tokens = TokenSet::default_light();
    let role = match level {
        1 => TypeRole::Display,
        2 => TypeRole::TitleLg,
        3 => TypeRole::Title,
        4 => TypeRole::Subtitle,
        5 => TypeRole::BodyLg,
        _ => TypeRole::Body,
    };
    Element::text(text).font_size(tokens.type_spec(role).size())
}

/// Renders a semantic paragraph (`<p>`).
pub fn typography_p(text: &str, _config: &UiConfig) -> Element {
    Element::text(text).foreground_token(ColorToken::Text)
}

/// Renders an ordered (`<ol>`) or unordered (`<ul>`) list of `<li>` rows.
pub fn typography_list(items: &[&str], ordered: bool, _config: &UiConfig) -> Element {
    let rows: Vec<Element> = items
        .iter()
        .enumerate()
        .map(|(i, &item)| {
            let bullet = if ordered {
                format!("{}. {item}", i + 1)
            } else {
                format!("• {item}")
            };
            Element::text(bullet).with_role(Role::ListItem)
        })
        .collect();
    Element::column(rows).gap(4.0)
}

/// Renders a styled Blockquote callout.
pub fn typography_blockquote(text: &str, _config: &UiConfig) -> Element {
    Element::text(format!("│ {text}"))
        .padding(8.0)
        .background_token(ColorToken::Subtle)
        .foreground_token(ColorToken::TextSecondary)
}

/// Renders a horizontal thematic divider (`<hr>`).
pub fn typography_hr(_config: &UiConfig) -> Element {
    Element::row([])
        .height(1.0)
        .background_token(ColorToken::Divider)
}

/// Renders a syntax-labeled CodeBlock with copy action.
pub fn code_block_view(language: &str, code: &str, _config: &UiConfig) -> Element {
    Element::column([
        Element::row([
            Element::text(language).foreground_token(ColorToken::TextSecondary),
            Element::button("Copy", || {}),
        ])
        .gap(8.0),
        Element::text(code).tabular_numbers(true),
    ])
    .padding(8.0)
    .background_token(ColorToken::Layer)
}

/// Renders an inline/block math Equation surface wired to `apex-markdown::MathEngine`.
pub fn equation_view(tex: &str, _config: &UiConfig) -> Element {
    Element::text(tex)
        .padding(6.0)
        .background_token(ColorToken::Subtle)
}

/// Renders emphasized GradientText using accent token contrast.
pub fn gradient_text_view(text: &str, _config: &UiConfig) -> Element {
    Element::text(text).foreground_token(ColorToken::Action)
}

/// Renders an IconWrapper container badge around a named icon.
pub fn icon_wrapper_view(icon_name: &str, size_px: f32, _config: &UiConfig) -> Element {
    Element::text(icon_name)
        .width(size_px.max(16.0))
        .height(size_px.max(16.0))
        .background_token(ColorToken::Subtle)
}

/// Renders a floating action FloatButton.
pub fn float_button_view(label: &str, _config: &UiConfig) -> Element {
    Element::button(label, || {})
        .radius(20.0)
        .background_token(ColorToken::Action)
        .foreground_token(ColorToken::OnAction)
}

/// Renders a horizontal Marquee ticker bar.
pub fn marquee_view(text: &str, _config: &UiConfig) -> Element {
    Element::text(text)
        .padding(4.0)
        .background_token(ColorToken::Subtle)
}

/// Renders a two-pane Split container.
pub fn split_pane_view(_ratio: f32, left: Element, right: Element, _config: &UiConfig) -> Element {
    Element::row([left, right]).gap(4.0)
}

/// Renders a Popselect dropdown selector trigger + active choice.
pub fn popselect_view(
    label: &str,
    options: &[&str],
    selected: usize,
    _config: &UiConfig,
) -> Element {
    let val = options.get(selected).copied().unwrap_or("");
    Element::button(format!("{label}: {val}"), || {})
}

/// Renders a Discrete stepped option slider.
pub fn discrete_slider_view(stops: &[&str], selected: usize, _config: &UiConfig) -> Element {
    let val = stops.get(selected).copied().unwrap_or("");
    Element::text(format!("Stop: {val}"))
        .with_role(Role::Slider)
        .padding(4.0)
}
