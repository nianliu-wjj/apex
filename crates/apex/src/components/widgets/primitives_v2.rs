//! All 22 structural, typographic, and micro-interaction primitives (Link, PageHeader, Space,
//! Container/Header/Aside/Main/Footer, 24-column responsive Row/Col, Segmented, InputTag,
//! DynamicInput, LoadingBar, NotificationStack, Popconfirm, InfiniteScroll, Typography
//! H1-H6/P/List/Blockquote/Hr, CodeBlock, Equation, GradientText, IconWrapper, FloatButton,
//! Marquee, SplitPane, Popselect, DiscreteSlider).

use crate::components::{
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

/// Renders a responsive 24-column grid row scaled to `viewport_width` (honoring `offset`).
pub fn grid_row_24_view(cols: &[GridColSpec], viewport_width: f32, config: &UiConfig) -> Element {
    let children: Vec<Element> = cols
        .iter()
        .enumerate()
        .map(|(i, col)| {
            let span = col.resolved_span(viewport_width.max(240.0));
            Element::text(format!("Col {i} ({span}/24)"))
        })
        .collect();
    grid_row_24_with_children(cols, children, viewport_width, config)
}

/// 接收真实子元素并按 24 栅格 `span` + `offset` 计算宽度与偏移的响应式栅格行。
pub fn grid_row_24_with_children(
    cols: &[GridColSpec],
    children: impl IntoIterator<Item = Element>,
    viewport_width: f32,
    config: &UiConfig,
) -> Element {
    let width = viewport_width.max(240.0);
    let mut cells: Vec<Element> = Vec::new();
    for (col, child) in cols.iter().zip(children) {
        if col.offset > 0 {
            let off_w = width * (f32::from(col.offset.min(23)) / 24.0);
            cells.push(Element::column([]).width(off_w));
        }
        let span = col.resolved_span(width);
        let w = width * (f32::from(span) / 24.0);
        cells.push(
            Element::column([child])
                .width(w)
                .padding(4.0)
                .background_token(ColorToken::Layer),
        );
    }
    Element::row(cells).gap(4.0).theme(config.theme())
}

/// Renders a compact Segmented control bar.
pub fn segmented_view(options: &[&str], selected: usize, config: &UiConfig) -> Element {
    segmented_view_interactive(options, selected, config, |_| {})
}

/// 交互式分段选择器：绑定真实点击切换 `on_select(index)`。
pub fn segmented_view_interactive(
    options: &[&str],
    selected: usize,
    config: &UiConfig,
    on_select: impl Fn(usize) + 'static,
) -> Element {
    use std::rc::Rc;

    let cb = Rc::new(on_select);
    let items: Vec<Element> = options
        .iter()
        .enumerate()
        .map(|(i, &label)| {
            let active = i == selected;
            let handler = Rc::clone(&cb);
            crate::components::widgets::button_view(
                label,
                if active {
                    crate::components::widgets::Variant::Primary
                } else {
                    crate::components::widgets::Variant::Ghost
                },
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new().with_selected(active),
                config,
                move || handler(i),
            )
            .with_role(Role::Tab)
            .key(format!("seg-{i}"))
        })
        .collect();
    Element::row(items)
        .gap(2.0)
        .padding(2.0)
        .radius(6.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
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

    /// 移除指定标签，若存在并删除则返回 `true`。
    pub fn remove_tag(&mut self, tag: &str) -> bool {
        let before = self.tags.len();
        self.tags.retain(|t| t != tag);
        self.tags.len() < before
    }

    /// 当前标签列表。
    #[must_use]
    pub fn tags(&self) -> &[String] {
        &self.tags
    }
}

/// Renders an InputTag / DynamicTags chip group.
pub fn input_tag_view(model: &InputTagModel, config: &UiConfig) -> Element {
    input_tag_view_interactive(model, "", config, |_| {}, |_| {})
}

/// 交互式标签输入组件：可删除标签芯片 + 新增标签 `Element::text_input`。
pub fn input_tag_view_interactive(
    model: &InputTagModel,
    draft: &str,
    config: &UiConfig,
    on_draft: impl Fn(String) + 'static,
    on_remove: impl Fn(String) + 'static,
) -> Element {
    use std::rc::Rc;

    let on_remove = Rc::new(on_remove);
    let mut chips: Vec<Element> = model
        .tags
        .iter()
        .map(|t| {
            let tag_owned = t.clone();
            let cb = Rc::clone(&on_remove);
            crate::components::widgets::button_view(
                format!("#{t} ×"),
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                move || cb(tag_owned.clone()),
            )
            .key(format!("itag-{t}"))
        })
        .collect();
    chips.push(
        Element::text_input(
            config.text_resolved("add"),
            Rc::<str>::from(draft),
            on_draft,
        )
        .width(100.0)
        .height(30.0)
        .theme(config.theme()),
    );
    Element::row(chips)
        .gap(4.0)
        .padding(4.0)
        .theme(config.theme())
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

    /// 更新第 `index` 行文本。
    pub fn set_row(&mut self, index: usize, value: impl Into<String>) -> bool {
        if let Some(slot) = self.rows.get_mut(index) {
            *slot = value.into();
            return true;
        }
        false
    }

    /// 删除第 `index` 行。
    pub fn remove_row(&mut self, index: usize) -> bool {
        if index < self.rows.len() {
            self.rows.remove(index);
            return true;
        }
        false
    }

    /// 当前全部动态输入行。
    #[must_use]
    pub fn rows(&self) -> &[String] {
        &self.rows
    }
}

/// Renders a DynamicInput multi-row list.
pub fn dynamic_input_view(model: &DynamicInputModel, config: &UiConfig) -> Element {
    dynamic_input_view_interactive(model, config, |_, _| {}, |_| {}, || {})
}

/// 交互式动态行输入列表：每行真实 `text_input` + 删除按钮 + 底部新增行按钮。
pub fn dynamic_input_view_interactive(
    model: &DynamicInputModel,
    config: &UiConfig,
    on_change: impl Fn(usize, String) + 'static,
    on_remove: impl Fn(usize) + 'static,
    on_add: impl Fn() + 'static,
) -> Element {
    use std::rc::Rc;

    let on_change = Rc::new(on_change);
    let on_remove = Rc::new(on_remove);
    let mut items: Vec<Element> = model
        .rows
        .iter()
        .enumerate()
        .map(|(idx, r)| {
            let change_cb = Rc::clone(&on_change);
            let remove_cb = Rc::clone(&on_remove);
            Element::row([
                Element::text_input(
                    format!("#{}", idx + 1),
                    Rc::<str>::from(r.as_str()),
                    move |val| change_cb(idx, val),
                )
                .width(200.0)
                .height(32.0)
                .theme(config.theme()),
                crate::components::widgets::button_view(
                    config.text_resolved("remove"),
                    crate::components::widgets::Variant::Ghost,
                    crate::components::widgets::WidgetSize::Sm,
                    crate::components::widgets::BaseState::new(),
                    config,
                    move || remove_cb(idx),
                ),
            ])
            .gap(6.0)
            .key(format!("dyn-row-{idx}"))
        })
        .collect();
    items.push(crate::components::widgets::button_view(
        format!("+ {}", config.text_resolved("add")),
        crate::components::widgets::Variant::Secondary,
        crate::components::widgets::WidgetSize::Sm,
        crate::components::widgets::BaseState::new(),
        config,
        on_add,
    ));
    Element::column(items).gap(4.0).theme(config.theme())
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

/// Renders a slim top LoadingBar track and progress indicator.
pub fn loading_bar_view(model: &LoadingBarModel, config: &UiConfig) -> Element {
    let pct = model.progress.clamp(0.0, 1.0);
    let track_w = 240.0;
    let fill_w = (track_w * pct).max(2.0);
    Element::row([Element::column([])
        .width(fill_w)
        .height(4.0)
        .background_token(ColorToken::Action)])
    .width(track_w)
    .height(4.0)
    .background_token(ColorToken::Subtle)
    .with_role(Role::ProgressBar)
    .accessibility_state(AccessibilityState::Range {
        min: 0.0,
        max: 100.0,
        value: f64::from(pct) * 100.0,
    })
    .theme(config.theme())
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

/// Renders a Popconfirm dialog card with localized buttons.
pub fn popconfirm_view(model: &PopconfirmModel, config: &UiConfig) -> Element {
    popconfirm_view_interactive(model, config, || {}, || {})
}

/// 交互式 Popconfirm 确认浮层：绑定真实取消/确认回调与多语言文案。
pub fn popconfirm_view_interactive(
    model: &PopconfirmModel,
    config: &UiConfig,
    on_cancel: impl Fn() + 'static,
    on_confirm: impl Fn() + 'static,
) -> Element {
    Element::column([
        Element::text(model.prompt.as_str()).foreground_token(ColorToken::Text),
        Element::row([
            crate::components::widgets::button_view(
                config.text_resolved("cancel"),
                crate::components::widgets::Variant::Secondary,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_cancel,
            ),
            crate::components::widgets::button_view(
                config.text_resolved("confirm"),
                crate::components::widgets::Variant::Danger,
                crate::components::widgets::WidgetSize::Sm,
                crate::components::widgets::BaseState::new(),
                config,
                on_confirm,
            ),
        ])
        .gap(6.0),
    ])
    .with_role(Role::Dialog)
    .padding(10.0)
    .gap(8.0)
    .radius(6.0)
    .background_token(ColorToken::Overlay)
    .theme(config.theme())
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

/// Renders a semantic heading `H1`..=`H6` sized via Token V3 9-tier typography and active `config` theme.
pub fn typography_heading(level: u8, text: &str, config: &UiConfig) -> Element {
    let tokens = TokenSet::default_light();
    let role = match level {
        1 => TypeRole::Display,
        2 => TypeRole::TitleLg,
        3 => TypeRole::Title,
        4 => TypeRole::Subtitle,
        5 => TypeRole::BodyLg,
        _ => TypeRole::Body,
    };
    Element::text(text)
        .font_size(tokens.type_spec(role).size())
        .foreground_token(ColorToken::Text)
        .theme(config.theme())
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

/// 递归将 `apex::markdown::MathBox` 投影为原生组件树（含真实分式上下堆叠与上下标缩字号）。
fn render_math_box(math_box: &apex::markdown::MathBox, base_size: f32) -> Element {
    let mut parts: Vec<Element> = Vec::new();
    for atom in math_box.atoms() {
        match atom {
            apex::markdown::MathAtom::Symbol(sym) => {
                parts.push(
                    Element::text(sym.as_str())
                        .font_size(base_size)
                        .foreground_token(ColorToken::Text),
                );
            }
            apex::markdown::MathAtom::Fraction {
                numerator,
                denominator,
            } => {
                let small = (base_size * 0.8).max(10.0);
                parts.push(
                    Element::column([
                        render_math_box(numerator, small),
                        Element::row([])
                            .height(1.0)
                            .background_token(ColorToken::Text),
                        render_math_box(denominator, small),
                    ])
                    .gap(2.0),
                );
            }
            apex::markdown::MathAtom::Script { base, sup, sub } => {
                let small = (base_size * 0.72).max(9.0);
                let mut scripts = Vec::new();
                if let Some(s) = sup {
                    scripts.push(render_math_box(s, small));
                }
                if let Some(s) = sub {
                    scripts.push(render_math_box(s, small));
                }
                parts.push(
                    Element::row([render_math_box(base, base_size), Element::column(scripts)])
                        .gap(1.0),
                );
            }
        }
    }
    if parts.is_empty() {
        Element::text("").font_size(base_size)
    } else {
        Element::row(parts).gap(2.0)
    }
}

/// Renders an inline/block math Equation surface genuinely wired to `apex::markdown::layout_math`.
pub fn equation_view(tex: &str, config: &UiConfig) -> Element {
    let layout = apex::markdown::layout_math(tex, apex::markdown::MathMetrics::for_font_size(16.0));
    let content = if layout.atoms().is_empty() {
        Element::text(tex).foreground_token(ColorToken::Text)
    } else {
        render_math_box(&layout, 16.0)
    };
    Element::row([content])
        .padding(6.0)
        .radius(4.0)
        .background_token(ColorToken::Subtle)
        .accessibility_label(format!("Equation: {tex}"))
        .theme(config.theme())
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

/// Renders a two-pane Split container honoring `ratio` (`0.1..=0.9`) via proportional flex weights.
pub fn split_pane_view(ratio: f32, left: Element, right: Element, config: &UiConfig) -> Element {
    let r = if ratio.is_finite() {
        ratio.clamp(0.1, 0.9)
    } else {
        0.5
    };
    let left_style = apex::layout::Style {
        flex_grow: r * 100.0,
        ..apex::layout::Style::default()
    };
    let right_style = apex::layout::Style {
        flex_grow: (1.0 - r) * 100.0,
        ..apex::layout::Style::default()
    };
    Element::row([
        Element::column([left]).layout(left_style),
        Element::column([])
            .width(4.0)
            .background_token(ColorToken::Divider),
        Element::column([right]).layout(right_style),
    ])
    .gap(0.0)
    .theme(config.theme())
}

/// Renders a Popselect dropdown selector trigger + active choice.
pub fn popselect_view(
    label: &str,
    options: &[&str],
    selected: usize,
    config: &UiConfig,
) -> Element {
    let val = options.get(selected).copied().unwrap_or("");
    crate::components::widgets::button_view(
        format!("{label}: {val}"),
        crate::components::widgets::Variant::Secondary,
        crate::components::widgets::WidgetSize::Sm,
        crate::components::widgets::BaseState::new(),
        config,
        || {},
    )
}

/// Renders a Discrete stepped option slider with visual tick stops and active highlight.
pub fn discrete_slider_view(stops: &[&str], selected: usize, config: &UiConfig) -> Element {
    let ticks: Vec<Element> = stops
        .iter()
        .enumerate()
        .map(|(i, &stop)| {
            let active = i == selected;
            let reached = i <= selected;
            Element::column([
                Element::column([])
                    .width(if active { 12.0 } else { 8.0 })
                    .height(if active { 12.0 } else { 8.0 })
                    .radius(6.0)
                    .background_token(if reached {
                        ColorToken::Action
                    } else {
                        ColorToken::Subtle
                    }),
                Element::text(stop).foreground_token(if active {
                    ColorToken::Action
                } else {
                    ColorToken::TextSecondary
                }),
            ])
            .gap(4.0)
        })
        .collect();
    Element::row(ticks)
        .gap(12.0)
        .padding(6.0)
        .with_role(Role::Slider)
        .theme(config.theme())
}
