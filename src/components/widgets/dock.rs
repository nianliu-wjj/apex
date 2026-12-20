//! Edge-aware workspace projection using the existing panel model and routed pointer capture.

use std::rc::Rc;

use apex::core::{Point, Rect};
use apex::layout::style::Position;
use apex::layout::style_helpers::{auto, length, zero};
use apex::reactive::Signal;

use crate::components::{
    ColorToken, DockArea, DockLayoutError, DockPanel, DockPlacement, DockWorkspace, Element,
    PointerInput, Role, UiConfig, UiError, dock_drop_at, dock_preview, layout_dock,
};

/// Visual projection of a workspace. The existing `views_v2::DockView` path remains available.
/// Panel state stays in `DockWorkspace`; bounded drag state lives in the mounted component scope.
#[derive(Debug, Clone)]
pub struct DockView {
    workspace: DockWorkspace,
    min_content: [f32; 2],
    gap: f32,
    drop_zone: f32,
}

impl DockView {
    /// Creates a workspace view without guessing the parent viewport's size.
    #[must_use]
    pub const fn new(workspace: DockWorkspace) -> Self {
        Self {
            workspace,
            min_content: [200.0, 100.0],
            gap: 1.0,
            drop_zone: 40.0,
        }
    }

    /// Sets bounded central-content minimums, divider gap and pointer drop zone.
    /// Invalid or negative values become zero.
    #[must_use]
    pub fn with_layout(mut self, min_content: [f32; 2], gap: f32, drop_zone: f32) -> Self {
        let valid = |value: f32| {
            if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            }
        };
        self.min_content = min_content.map(valid);
        self.gap = valid(gap);
        self.drop_zone = valid(drop_zone);
        self
    }

    /// The authoritative panel placements retained by this view.
    #[must_use]
    pub const fn workspace(&self) -> &DockWorkspace {
        &self.workspace
    }

    /// Updates controlled panel placements before creating the next view description.
    pub fn workspace_mut(&mut self) -> &mut DockWorkspace {
        &mut self.workspace
    }

    /// Renders real left/right/top/bottom regions around an empty, growing center. This compatible
    /// intrinsic projection does not guess finite bounds; use `view_in` for rank fitting and drag.
    pub fn view(&self, config: &UiConfig) -> Element {
        self.view_with_content(config, || Element::column([]), |_| Element::column([]))
    }

    /// Adds application-owned center and panel content to the intrinsic edge projection.
    /// Floating panels retain a distinct surface above the workbench; native windows remain
    /// application-owned. Panel/body child keys survive normal reconciliation.
    pub fn view_with_content(
        &self,
        config: &UiConfig,
        center: impl FnOnce() -> Element,
        render_panel: impl Fn(&DockPanel) -> Element,
    ) -> Element {
        let band = |area| {
            let panels = self
                .workspace
                .panels()
                .iter()
                .filter(|panel| *panel.area() == area);
            Element::row(panels.map(|panel| {
                let mut surface = panel_surface(panel, render_panel(panel), None);
                surface.style.flex_grow = 1.0;
                surface.height(*panel.extent())
            }))
            .gap(self.gap)
        };
        let mut middle = Element::column([
            band(DockArea::Top),
            grow(center().key("dock-content")),
            band(DockArea::Bottom),
        ])
        .gap(self.gap);
        middle.style.flex_grow = 1.0;
        middle.style.min_size.width = length(self.min_content[0]);
        middle.style.min_size.height = length(self.min_content[1]);
        let left = self
            .workspace
            .panels()
            .iter()
            .filter(|panel| *panel.area() == DockArea::Left)
            .map(|panel| {
                panel_surface(panel, render_panel(panel), None)
                    .width(*panel.extent())
                    .flex_shrink(0.0)
            });
        let right = self
            .workspace
            .panels()
            .iter()
            .rev()
            .filter(|panel| *panel.area() == DockArea::Right)
            .map(|panel| {
                panel_surface(panel, render_panel(panel), None)
                    .width(*panel.extent())
                    .flex_shrink(0.0)
            });
        let mut children: Vec<_> = left.collect();
        children.push(middle);
        children.extend(right);
        let base = grow(Element::row(children).gap(self.gap));
        let floating = self
            .workspace
            .panels()
            .iter()
            .filter(|panel| *panel.area() == DockArea::Floating)
            .map(|panel| panel_surface(panel, render_panel(panel), None).width(*panel.extent()));
        relative(
            Element::stack(std::iter::once(base).chain(floating))
                .key("dock-workspace")
                .background_token(ColorToken::Canvas)
                .theme(config.theme()),
        )
    }

    /// Renders a bounded workbench with exact fitting geometry and a reactive drag preview.
    /// `bounds` must be this workbench's actual window-logical rectangle: its origin is used for
    /// pointer hit zones, while children are placed relative to that origin. Rebuild on resizing.
    /// Body factories may run again when preview changes; keep business state in retained keyed
    /// children. A primary header drag invokes `on_drop` once on release over a Viva edge. The
    /// caller applies that controlled change and supplies an updated workspace on the next render.
    /// Cancel, missing pointer coordinates and release outside bounds never commit a placement.
    /// Top remains an Apex layout extension; Viva's drag targets are left/right/bottom only.
    /// Undocked non-floating panels are omitted, allowing the caller to choose a separate fallback
    /// from `layout_dock`. Floating surfaces remain local overlays, not native window declarations.
    ///
    /// # Errors
    /// Returns a layout storage/capacity error before constructing a mounted component.
    pub fn view_in(
        &self,
        bounds: Rect,
        config: &UiConfig,
        center: impl Fn() -> Element + 'static,
        render_panel: impl Fn(&DockPanel) -> Element + 'static,
        on_drop: impl Fn(&str, DockArea) + 'static,
    ) -> Result<Element, DockLayoutError> {
        if self.workspace.panels().len() > 16 {
            return Err(DockLayoutError::TooManyPanels);
        }
        let mut placements = vec![DockPlacement::default(); self.workspace.panels().len()];
        let content = layout_dock(
            Some(bounds),
            self.min_content,
            self.gap,
            self.workspace.panels(),
            &mut placements,
        )?;
        let workspace = self.workspace.clone();
        let drop_zone = self.drop_zone;
        let config = config.clone();
        let on_drop = Rc::new(on_drop);
        let [width, height] = bounds.size();
        Ok(
            Element::component(move |mut cx| -> Result<Element, UiError> {
                let drag = cx.use_signal(None::<Drag>)?;
                let active = drag.get().filter(|active| {
                    workspace
                        .panels()
                        .iter()
                        .zip(&placements)
                        .any(|(panel, placement)| {
                            panel.id().as_str() == active.id.as_ref()
                                && (placement.panel().is_some()
                                    || *panel.area() == DockArea::Floating)
                        })
                });
                if active.is_none() {
                    drag.set(None);
                }
                let mut children = Vec::new();
                if let Some(content) = content {
                    children.push(place(center().key("dock-content"), content, bounds));
                }
                for (panel, placement) in workspace.panels().iter().zip(&placements) {
                    if let Some(area) = placement.panel() {
                        children.push(place(
                            panel_surface(panel, render_panel(panel), Some(drag.clone())),
                            area,
                            bounds,
                        ));
                    }
                    if let Some(divider) = placement.divider() {
                        children.push(place(
                            Element::column([])
                                .key(format!("dock-divider:{}", panel.id()))
                                .with_role(Role::Presentation)
                                .background_token(ColorToken::Layer),
                            divider,
                            bounds,
                        ));
                    }
                }
                for panel in workspace
                    .panels()
                    .iter()
                    .filter(|panel| *panel.area() == DockArea::Floating)
                {
                    let [left, top, ..] = bounds.edges();
                    if let Some(area) =
                        Rect::from_xywh(left, top, panel.extent().min(width), height.min(240.0))
                    {
                        children.push(place(
                            panel_surface(panel, render_panel(panel), Some(drag.clone())),
                            area,
                            bounds,
                        ));
                    }
                }
                if let Some(active) = active.filter(|drag| drag.active)
                    && let Some(area) = active
                        .edge
                        .and_then(|edge| dock_preview(bounds, edge, active.extent))
                {
                    children.push(place(
                        Element::column([])
                            .key("dock-drop-preview")
                            .with_role(Role::Presentation)
                            .ring_token(ColorToken::Selected, 2.0),
                        area,
                        bounds,
                    ));
                }
                let drop = Rc::clone(&on_drop);
                Ok(relative(
                    Element::column(children)
                        .key("dock-workspace")
                        .width(width)
                        .height(height)
                        .clip(true)
                        .theme(config.theme())
                        .background_token(ColorToken::Canvas)
                        .on_bubble(move |event| {
                            let Some(mut current) = drag.get() else {
                                return;
                            };
                            match event.input() {
                                PointerInput::Move => {
                                    if let Some(pointer) = event.position() {
                                        let dx = *pointer.x() - *current.origin.x();
                                        let dy = *pointer.y() - *current.origin.y();
                                        current.active |= dx * dx + dy * dy >= 16.0;
                                        current.edge = current
                                            .active
                                            .then(|| dock_drop_at(bounds, pointer, drop_zone))
                                            .flatten();
                                    } else {
                                        current.edge = None;
                                    }
                                    if current.active {
                                        event.prevent_default();
                                    }
                                    drag.set(Some(current));
                                }
                                PointerInput::Up => {
                                    drag.set(None);
                                    if current.active {
                                        event.prevent_default();
                                        if let Some(edge) = event.position().and_then(|pointer| {
                                            dock_drop_at(bounds, pointer, drop_zone)
                                        }) {
                                            drop(&current.id, edge);
                                        }
                                    }
                                }
                                PointerInput::Cancel => {
                                    drag.set(None);
                                }
                                _ => {}
                            }
                        }),
                ))
            })
            .width(width)
            .height(height)
            .flex_shrink(0.0)
            .subpixel_layout(true),
        )
    }
}

fn relative(mut element: Element) -> Element {
    element.style.position = Position::Relative;
    element
}

#[derive(Clone, PartialEq)]
struct Drag {
    id: Rc<str>,
    extent: f32,
    origin: Point,
    active: bool,
    edge: Option<DockArea>,
}

fn panel_surface(panel: &DockPanel, body: Element, drag: Option<Signal<Option<Drag>>>) -> Element {
    let mut header = Element::text(panel.title().clone())
        .key(format!("dock-header:{}", panel.id()))
        .with_role(Role::Tab)
        .padding(6.0)
        .background_token(ColorToken::Layer);
    if let Some(drag) = drag {
        let id: Rc<str> = Rc::from(panel.id().as_str());
        let extent = *panel.extent();
        header = header.on_pointer(move |event| {
            if matches!(event.input(), PointerInput::Down { .. })
                && let Some(origin) = event.position()
            {
                drag.set(Some(Drag {
                    id: Rc::clone(&id),
                    extent,
                    origin,
                    active: false,
                    edge: None,
                }));
            }
        });
    }
    Element::column([header, grow(body)])
        .key(format!("dock-panel:{}", panel.id()))
        .with_role(Role::TabPanel)
        .accessibility_label(panel.title().clone())
        .background_token(ColorToken::Surface)
        .clip(true)
}

fn place(mut element: Element, area: Rect, bounds: Rect) -> Element {
    let [left, top, ..] = area.edges();
    let [origin_x, origin_y, ..] = bounds.edges();
    let [width, height] = area.size();
    element.style.position = Position::Absolute;
    element.style.inset.left = length(left - origin_x);
    element.style.inset.top = length(top - origin_y);
    element.style.inset.right = auto();
    element.style.inset.bottom = auto();
    element.style.margin = zero();
    element.width(width).height(height)
}

fn grow(mut element: Element) -> Element {
    element.style.flex_grow = 1.0;
    element.style.min_size.width = length(0.0);
    element.style.min_size.height = length(0.0);
    element
}
