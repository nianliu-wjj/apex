//! Layout, container, resizable split, custom extension, and overlay convenience widgets.

use apex_layout::style::{Display, FlexWrap};
use apex_layout::style_helpers::{fr, length};

use crate::overlay::{OverlayEntry, OverlayKind, overlay_surface};
use crate::widgets::{BaseState, Variant, WidgetSize, button_view};
use crate::{ColorToken, Element, UiConfig};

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

/// Renders a structured `Card` with header title, body, and optional footer.
pub fn card(
    title: impl Into<String>,
    body: Element,
    footer: Option<Element>,
    config: &UiConfig,
) -> Element {
    let mut children = vec![
        Element::text(title.into())
            .font_size(config.tokens().font_size_lg())
            .foreground_token(ColorToken::Text),
        body,
    ];
    if let Some(foot) = footer {
        children.push(foot);
    }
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

/// Renders a `Popover` overlay surface.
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
                "Cancel",
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_cancel,
            ),
            button_view(
                "Confirm",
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
        crate::widgets::display::badge(message, variant, config),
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
