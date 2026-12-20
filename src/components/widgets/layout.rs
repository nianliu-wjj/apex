//! Layout, container, resizable split, custom extension, and overlay convenience widgets.

use apex::layout::style::{Display, FlexWrap};
use apex::layout::style_helpers::{fr, length};

use crate::components::overlay::{OverlayEntry, OverlayKind, overlay_surface};
use crate::components::widgets::{BaseState, Variant, WidgetSize, button_view, collapsible_view};
use crate::components::{ColorToken, Element, Event, Role, UiConfig};

/// Renders a wrapping horizontal flow container (`Flow`).
pub fn flow(children: impl IntoIterator<Item = Element>, gap: f32) -> Element {
    let mut el = Element::row(children).gap(gap);
    el.style.flex_wrap = FlexWrap::Wrap;
    el
}

/// Renders an equal-column CSS Grid container (`Grid`).
pub fn grid(columns: u16, children: impl IntoIterator<Item = Element>, gap: f32) -> Element {
    let cols = columns.max(1) as usize;
    let mut el = Element::column(children).gap(gap);
    el.style.display = Display::Grid;
    el.style.grid_template_columns = vec![fr(1.0); cols];
    el
}

/// Renders a container that stretches to fill available horizontal space (`AvailableWidth`).
pub fn available_width(child: Element) -> Element {
    let mut el = Element::column([child]);
    el.style.flex_grow = 1.0;
    el.style.flex_basis = length(0.0);
    el
}

/// Renders a width-constrained content container (`Container`).
pub fn container(max_width: f32, child: Element, config: &UiConfig) -> Element {
    Element::column([child])
        .width(max_width.max(120.0))
        .padding(config.tokens().spacing(1.5, config.density()))
}

/// Renders a structured `Card` with a [`ColorToken::CardForeground`] title on
/// [`ColorToken::Layer`]. The caller supplies the body and optional footer styles.
pub fn card(
    title: impl Into<String>,
    body: Element,
    footer: Option<Element>,
    config: &UiConfig,
) -> Element {
    let mut children = vec![
        Element::text(title.into())
            .font_size(config.tokens().font_size_lg())
            .foreground_token(ColorToken::CardForeground),
        body,
    ];
    if let Some(foot) = footer {
        children.push(foot);
    }
    card_surface(children, config).background_token(ColorToken::Layer)
}

/// How a titled panel shows its content.
#[derive(Clone, Default)]
pub enum PanelModel {
    /// Display the heading and body without a disclosure control.
    #[default]
    Static,
    /// The parent controls the visibility of the body.
    Collapsible {
        /// `true` mounts the body; `false` removes it from layout and navigation.
        expanded: bool,
        /// Requests the next expanded state; the parent can accept or ignore it.
        on_toggle: Event<bool>,
    },
}

/// Composes a titled panel with the card surface and existing disclosure control.
/// Keep any body state that must survive a collapse in the parent.
pub fn panel_view(title: &str, body: Element, model: PanelModel, config: &UiConfig) -> Element {
    match model {
        PanelModel::Static => card_surface(
            [
                Element::text(title)
                    .with_role(Role::Heading)
                    .font_size(config.tokens().font_size_lg())
                    .foreground_token(ColorToken::Text),
                body,
            ],
            config,
        ),
        PanelModel::Collapsible {
            expanded,
            on_toggle,
        } => card_surface(
            [collapsible_view(title, expanded, body, config, move || {
                on_toggle.emit(!expanded);
            })],
            config,
        ),
    }
}

fn card_surface(children: impl IntoIterator<Item = Element>, config: &UiConfig) -> Element {
    Element::column(children)
        .padding(config.tokens().spacing(1.5, config.density()))
        .gap(config.tokens().spacing(1.0, config.density()))
        .radius(config.tokens().radius_lg())
        .background_token(ColorToken::Surface)
}

/// Base state for a two-pane `Resizable` split view with min/max ratio clamping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResizableModel {
    ratio: f32,
    min_ratio: f32,
    max_ratio: f32,
}

impl ResizableModel {
    /// Creates a split pane model clamped to `[min_ratio, max_ratio]`.
    #[must_use]
    pub fn new(ratio: f32, min_ratio: f32, max_ratio: f32) -> Self {
        let min_r = min_ratio.clamp(0.05, 0.9);
        let max_r = max_ratio.clamp(min_r, 0.95);
        Self {
            ratio: ratio.clamp(min_r, max_r),
            min_ratio: min_r,
            max_ratio: max_r,
        }
    }

    /// Adjusts the split ratio by dragging `delta_px` across `total_extent`.
    pub fn drag_by(&mut self, delta_px: f32, total_extent: f32) {
        if total_extent.is_finite() && total_extent > 1.0 && delta_px.is_finite() {
            self.ratio =
                (self.ratio + delta_px / total_extent).clamp(self.min_ratio, self.max_ratio);
        }
    }

    /// Returns the leading pane ratio.
    #[must_use]
    pub const fn ratio(self) -> f32 {
        self.ratio
    }

    /// Computes `(leading_px, trailing_px)` after subtracting divider thickness.
    #[must_use]
    pub fn split_extents(self, total_extent: f32, divider: f32) -> (f32, f32) {
        let usable = (total_extent - divider.max(0.0)).max(0.0);
        let leading = usable * self.ratio;
        (leading, (usable - leading).max(0.0))
    }
}

/// Renders a horizontal `Resizable` two-pane split layout.
pub fn resizable_view(
    model: ResizableModel,
    total_width: f32,
    leading: Element,
    trailing: Element,
    config: &UiConfig,
) -> Element {
    let divider_w = 4.0;
    let (left_w, right_w) = model.split_extents(total_width, divider_w);
    Element::row([
        Element::column([leading]).width(left_w).clip(true),
        separator(false, divider_w, config),
        Element::column([trailing]).width(right_w).clip(true),
    ])
    .width(total_width)
}

/// Renders a horizontal or vertical divider rule (`Separator`).
pub fn separator(horizontal: bool, extent: f32, config: &UiConfig) -> Element {
    let thickness = 1.0;
    let el = Element::column([])
        .background_token(ColorToken::Disabled)
        .theme(config.theme());
    if horizontal {
        el.width(extent.max(8.0)).height(thickness)
    } else {
        el.width(thickness).height(extent.max(8.0))
    }
}

/// Renders a flexible empty spacer (`Spacer`).
pub fn spacer(min_size: f32) -> Element {
    let mut el = Element::column([])
        .width(min_size.max(0.0))
        .height(min_size.max(0.0));
    el.style.flex_grow = 1.0;
    el
}

/// Renders a simple non-virtualized vertical `List` container.
pub fn list_view(items: impl IntoIterator<Item = Element>, config: &UiConfig) -> Element {
    Element::column(items)
        .gap(config.tokens().spacing(0.5, config.density()))
        .padding(config.tokens().spacing(0.5, config.density()))
}

/// Wraps a custom user-defined widget subtree (`Custom`) with a stable identity key.
pub fn custom_view(key: impl Into<String>, content: Element) -> Element {
    Element::column([content]).key(key.into())
}

/// Renders a `Popover` overlay surface with a [`ColorToken::PopoverForeground`] title.
/// The caller supplies the body styles.
pub fn popover_view(entry: &OverlayEntry, body: Element, on_close: impl Fn() + 'static) -> Element {
    overlay_surface(entry, body, Some(on_close))
}

/// Renders a modal `Dialog` overlay surface.
pub fn dialog_view(entry: &OverlayEntry, body: Element, on_close: impl Fn() + 'static) -> Element {
    overlay_surface(entry, body, Some(on_close))
}

/// Renders a bottom `Sheet` overlay surface.
pub fn sheet_view(entry: &OverlayEntry, body: Element, on_close: impl Fn() + 'static) -> Element {
    overlay_surface(entry, body, Some(on_close))
}

/// Renders a side `Drawer` overlay surface.
pub fn drawer_view(entry: &OverlayEntry, body: Element, on_close: impl Fn() + 'static) -> Element {
    overlay_surface(entry, body, Some(on_close))
}

/// Renders an `AlertDialog` confirmation modal with cancel and confirm actions.
pub fn alert_dialog_view(
    entry: &OverlayEntry,
    message: &str,
    config: &UiConfig,
    on_cancel: impl Fn() + 'static,
    on_confirm: impl Fn() + 'static,
) -> Element {
    let body = Element::column([
        Element::text(message.to_owned()).foreground_token(ColorToken::Text),
        Element::row([
            button_view(
                config.text_resolved("cancel"),
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_cancel,
            ),
            button_view(
                config.text_resolved("confirm"),
                Variant::Danger,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_confirm,
            ),
        ])
        .gap(8.0),
    ])
    .gap(10.0);
    overlay_surface(entry, body, Option::<fn()>::None)
}

/// Renders a `DropdownMenu` list inside an overlay surface.
pub fn dropdown_menu_view(
    entry: &OverlayEntry,
    items: &[(&str, bool)],
    config: &UiConfig,
    on_pick: impl Fn(usize) + 'static,
) -> Element {
    let cb = std::rc::Rc::new(on_pick);
    let body = Element::column(items.iter().enumerate().map(|(idx, &(label, disabled))| {
        let cb = std::rc::Rc::clone(&cb);
        button_view(
            label,
            Variant::Ghost,
            WidgetSize::Sm,
            BaseState::new().with_disabled(disabled),
            config,
            move || cb(idx),
        )
        .key(format!("menu-item-{idx}"))
    }))
    .gap(2.0);
    overlay_surface(entry, body, Option::<fn()>::None)
}

/// Renders a pointer-anchored `ContextMenu` overlay surface.
pub fn context_menu_view(
    entry: &OverlayEntry,
    items: &[(&str, bool)],
    config: &UiConfig,
    on_pick: impl Fn(usize) + 'static,
) -> Element {
    dropdown_menu_view(entry, items, config, on_pick)
}

/// Renders a horizontal desktop `MenuBar` strip.
pub fn menu_bar_view(
    menus: &[&str],
    active: Option<usize>,
    config: &UiConfig,
    on_open: impl Fn(usize) + 'static,
) -> Element {
    let cb = std::rc::Rc::new(on_open);
    Element::row(menus.iter().enumerate().map(|(idx, &title)| {
        let cb = std::rc::Rc::clone(&cb);
        let selected = active == Some(idx);
        button_view(
            title,
            if selected {
                Variant::Primary
            } else {
                Variant::Ghost
            },
            WidgetSize::Sm,
            BaseState::new().with_selected(selected),
            config,
            move || cb(idx),
        )
        .key(format!("menubar-{idx}"))
    }))
    .gap(4.0)
    .padding(4.0)
    .background_token(ColorToken::Surface)
}

/// Renders a transient `Toast` notification banner.
pub fn toast_view(
    entry: &OverlayEntry,
    message: &str,
    variant: Variant,
    config: &UiConfig,
) -> Element {
    debug_assert_eq!(entry.kind(), OverlayKind::Toast);
    overlay_surface(
        entry,
        crate::components::widgets::display::badge(message, variant, config),
        Option::<fn()>::None,
    )
}

/// Renders a compact `Tooltip` hint surface.
pub fn tooltip_view(entry: &OverlayEntry, hint: &str) -> Element {
    overlay_surface(
        entry,
        Element::text(hint.to_owned()).foreground_token(ColorToken::Text),
        Option::<fn()>::None,
    )
}

/// Renders a horizontal divider line (`Divider`) spanning `width` logical pixels.
pub fn divider(width: f32, config: &UiConfig) -> Element {
    separator(true, width, config)
}

/// Renders a horizontal action toolbar (`Toolbar`) grouping tool controls on a surface strip.
pub fn toolbar(children: impl IntoIterator<Item = Element>, config: &UiConfig) -> Element {
    Element::row(children)
        .gap(config.tokens().spacing(0.75, config.density()))
        .padding(config.tokens().spacing(0.75, config.density()))
        .radius(config.tokens().radius_md())
        .background_token(ColorToken::Surface)
}

/// Renders a clickable breadcrumb navigation trail (`Breadcrumb`).
pub fn breadcrumb(
    segments: &[&str],
    config: &UiConfig,
    on_select: impl Fn(usize) + 'static,
) -> Element {
    let cb = std::rc::Rc::new(on_select);
    let mut children = Vec::with_capacity(segments.len() * 2);
    for (idx, &segment) in segments.iter().enumerate() {
        if idx > 0 {
            children.push(
                Element::text("/")
                    .font_size(config.tokens().font_size_sm())
                    .foreground_token(ColorToken::OnDisabled),
            );
        }
        let cb = std::rc::Rc::clone(&cb);
        let is_last = idx + 1 == segments.len();
        children.push(
            button_view(
                segment,
                if is_last {
                    Variant::Secondary
                } else {
                    Variant::Ghost
                },
                WidgetSize::Sm,
                BaseState::new().with_selected(is_last),
                config,
                move || cb(idx),
            )
            .key(format!("crumb-{idx}")),
        );
    }
    Element::row(children).gap(4.0)
}

/// Renders a pagination bar (`Pagination`) with Prev, page indicators, and Next controls.
pub fn pagination(
    current_page: usize,
    total_pages: usize,
    config: &UiConfig,
    on_page: impl Fn(usize) + 'static,
) -> Element {
    let total = total_pages.max(1);
    let current = current_page.clamp(1, total);
    let cb = std::rc::Rc::new(on_page);
    let mut children = Vec::new();

    let prev_cb = std::rc::Rc::clone(&cb);
    children.push(
        button_view(
            config.text_resolved("previous_page"),
            Variant::Ghost,
            WidgetSize::Sm,
            BaseState::new().with_disabled(current <= 1),
            config,
            move || prev_cb(current.saturating_sub(1).max(1)),
        )
        .key("page-prev"),
    );

    let window_start = current.saturating_sub(2).max(1);
    let window_end = (window_start + 4).min(total);
    for page in window_start..=window_end {
        let page_cb = std::rc::Rc::clone(&cb);
        let selected = page == current;
        children.push(
            button_view(
                page.to_string(),
                if selected {
                    Variant::Primary
                } else {
                    Variant::Ghost
                },
                WidgetSize::Sm,
                BaseState::new().with_selected(selected),
                config,
                move || page_cb(page),
            )
            .key(format!("page-{page}")),
        );
    }

    let next_cb = std::rc::Rc::clone(&cb);
    children.push(
        button_view(
            config.text_resolved("next_page"),
            Variant::Ghost,
            WidgetSize::Sm,
            BaseState::new().with_disabled(current >= total),
            config,
            move || next_cb((current + 1).min(total)),
        )
        .key("page-next"),
    );

    Element::row(children).gap(4.0)
}

/// Renders a translucent modal scrim (`Backdrop`) sized to cover the target viewport.
pub fn backdrop(scrim: apex::core::Rgba, width: f32, height: f32) -> Element {
    Element::column([])
        .width(width.max(1.0))
        .height(height.max(1.0))
        .background(scrim)
}

/// Single queued toast notification managed by [`ToastState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    id: u64,
    message: String,
    description: Option<String>,
    action_label: Option<String>,
    loading: bool,
    variant: Variant,
    remaining_ms: u64,
}

impl ToastItem {
    /// Unique monotonic toast identifier.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Display text for this toast.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Optional secondary description for rich toasts.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Optional action button label for rich toasts.
    #[must_use]
    pub fn action_label(&self) -> Option<&str> {
        self.action_label.as_deref()
    }

    /// Whether this toast is an in-flight promise loading notification.
    #[must_use]
    pub const fn is_loading(&self) -> bool {
        self.loading
    }

    /// Semantic emphasis variant.
    #[must_use]
    pub const fn variant(&self) -> Variant {
        self.variant
    }

    /// Remaining lifetime in milliseconds before automatic dismissal.
    #[must_use]
    pub const fn remaining_ms(&self) -> u64 {
        self.remaining_ms
    }
}

/// Bounded queue controller managing transient toast notifications (`docs/IMPLEMENTATION.md` §6.8 & Sonner parity).
#[derive(Debug, Clone)]
pub struct ToastState {
    max_visible: usize,
    next_id: u64,
    items: Vec<ToastItem>,
}

impl ToastState {
    /// Creates an empty toast queue retaining at most `max_visible` active notifications.
    #[must_use]
    pub fn new(max_visible: usize) -> Self {
        Self {
            max_visible: max_visible.max(1),
            next_id: 1,
            items: Vec::new(),
        }
    }

    /// Enqueues a toast with `ttl_ms` lifetime, evicting the oldest if capacity is reached.
    pub fn push(&mut self, message: impl Into<String>, variant: Variant, ttl_ms: u64) -> u64 {
        self.push_rich(message, None, variant, None, ttl_ms)
    }

    /// 推送带描述与可选动作标签的富内容 Toast（Sonner `push_rich` 对标）。
    pub fn push_rich(
        &mut self,
        title: impl Into<String>,
        description: Option<String>,
        variant: Variant,
        action_label: Option<String>,
        ttl_ms: u64,
    ) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        if self.items.len() >= self.max_visible {
            self.items.remove(0);
        }
        self.items.push(ToastItem {
            id,
            message: title.into(),
            description,
            action_label,
            loading: false,
            variant,
            remaining_ms: ttl_ms.max(1),
        });
        id
    }

    /// 启动一条异步加载态 Toast（Sonner `promise` 对标），返回可用于 [`Self::resolve`] / [`Self::reject`] 的 ID。
    pub fn promise(&mut self, loading_message: impl Into<String>) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        if self.items.len() >= self.max_visible {
            self.items.remove(0);
        }
        self.items.push(ToastItem {
            id,
            message: loading_message.into(),
            description: None,
            action_label: None,
            loading: true,
            variant: Variant::Secondary,
            remaining_ms: u64::MAX,
        });
        id
    }

    /// 将指定 `promise` Toast 原地转为成功态并重新计入自动消失倒计时。
    pub fn resolve(&mut self, id: u64, success_message: impl Into<String>, ttl_ms: u64) -> bool {
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        item.message = success_message.into();
        item.loading = false;
        item.variant = Variant::Primary;
        item.remaining_ms = ttl_ms.max(1);
        true
    }

    /// 将指定 `promise` Toast 原地转为失败态（`Variant::Danger`，Sonner `reject` 对标）。
    pub fn reject(&mut self, id: u64, error_message: impl Into<String>, ttl_ms: u64) -> bool {
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        item.message = error_message.into();
        item.loading = false;
        item.variant = Variant::Danger;
        item.remaining_ms = ttl_ms.max(1);
        true
    }

    /// Dismisses a toast by `id`, returning `true` if removed.
    pub fn dismiss(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        self.items.len() < before
    }

    /// Advances toast lifetimes by `elapsed_ms` and removes expired notifications (in-flight promises do not expire).
    pub fn tick(&mut self, elapsed_ms: u64) {
        for item in &mut self.items {
            if !item.loading {
                item.remaining_ms = item.remaining_ms.saturating_sub(elapsed_ms);
            }
        }
        self.items
            .retain(|item| item.loading || item.remaining_ms > 0);
    }

    /// Currently active toast items from oldest to newest.
    #[must_use]
    pub fn items(&self) -> &[ToastItem] {
        &self.items
    }

    /// Number of active toasts.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when no toasts are active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Renders all active toasts in `state` as a vertical notification host stack (`docs/IMPLEMENTATION.md` §6.8).
pub fn toast_host(state: &ToastState, config: &UiConfig) -> Element {
    let children: Vec<Element> = state
        .items()
        .iter()
        .map(|item| {
            crate::components::widgets::display::badge(item.message(), item.variant(), config)
                .key(format!("toast-{}", item.id()))
        })
        .collect();
    Element::column(children)
        .gap(config.tokens().spacing(0.5, config.density()))
        .padding(config.tokens().spacing(0.5, config.density()))
}
