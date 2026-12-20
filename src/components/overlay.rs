//! Unified overlay stack (`OverlayRoot`), z-index service, collision-aware placement, and modal primitives.

use apex::core::{Point, Rect};

use crate::components::tw::TailwindStyle as _;
use crate::components::{ColorToken, Element};

/// Stable handle referencing a mounted overlay entry inside an [`OverlayRoot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OverlayId(u64);

impl OverlayId {
    /// Returns the underlying monotonic overlay identifier.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Visual and behavioral category of an overlay surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    /// Anchored transient panel.
    Popover,
    /// Centered modal dialog.
    Dialog,
    /// Bottom/top sliding modal sheet.
    Sheet,
    /// Side-anchored sliding drawer.
    Drawer,
    /// Confirmation modal requiring explicit user response.
    AlertDialog,
    /// Trigger-anchored dropdown menu.
    DropdownMenu,
    /// Pointer-anchored context menu.
    ContextMenu,
    /// Top-level menu bar dropdown.
    MenuBar,
    /// Non-modal transient notification toast.
    Toast,
    /// Non-interactive hover/focus hint tooltip.
    Tooltip,
}

/// Preferred anchor placement before collision flipping and viewport clamping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Placement {
    /// Above the anchor, horizontally centered.
    Top,
    /// Above the anchor, aligned with its start edge.
    TopStart,
    /// Above the anchor, aligned with its end edge.
    TopEnd,
    /// Below the anchor, horizontally centered.
    #[default]
    Bottom,
    /// Below the anchor, aligned with its start edge.
    BottomStart,
    /// Below the anchor, aligned with its end edge.
    BottomEnd,
    /// To the left of the anchor, vertically centered.
    Left,
    /// To the right of the anchor, vertically centered.
    Right,
}

/// One active overlay layer tracked by [`OverlayRoot`].
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayEntry {
    id: OverlayId,
    kind: OverlayKind,
    z: u32,
    anchor: Option<Rect>,
    placement: Placement,
    size: (f32, f32),
    margin: f32,
    rect: Rect,
    focus_trap: bool,
    dismiss_on_outside: bool,
    dismiss_on_escape: bool,
    scroll_lock: bool,
    title: String,
}

impl OverlayEntry {
    /// Returns the unique handle of this overlay.
    #[must_use]
    pub const fn id(&self) -> OverlayId {
        self.id
    }

    /// Returns the overlay kind.
    #[must_use]
    pub const fn kind(&self) -> OverlayKind {
        self.kind
    }

    /// Returns the assigned stacking z-index.
    #[must_use]
    pub const fn z(&self) -> u32 {
        self.z
    }

    /// Returns the optional anchor rectangle in logical viewport coordinates.
    #[must_use]
    pub const fn anchor(&self) -> Option<Rect> {
        self.anchor
    }

    /// Returns the preferred placement strategy.
    #[must_use]
    pub const fn placement(&self) -> Placement {
        self.placement
    }

    /// Returns the resolved logical rectangle after collision flipping and clamping.
    #[must_use]
    pub const fn rect(&self) -> Rect {
        self.rect
    }

    /// Returns whether this overlay traps keyboard focus.
    #[must_use]
    pub const fn focus_trap(&self) -> bool {
        self.focus_trap
    }

    /// Returns whether clicking outside dismisses this overlay.
    #[must_use]
    pub const fn dismiss_on_outside(&self) -> bool {
        self.dismiss_on_outside
    }

    /// Returns whether pressing Escape dismisses this overlay.
    #[must_use]
    pub const fn dismiss_on_escape(&self) -> bool {
        self.dismiss_on_escape
    }

    /// Returns whether this overlay locks background scroll containers.
    #[must_use]
    pub const fn scroll_lock(&self) -> bool {
        self.scroll_lock
    }

    /// Returns the accessible title of this overlay.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Tests whether logical point `p` falls inside this overlay's resolved rectangle.
    #[must_use]
    pub fn contains(&self, p: Point) -> bool {
        let [left, top, right, bottom] = self.rect.edges();
        *p.x() >= f64::from(left)
            && *p.x() <= f64::from(right)
            && *p.y() >= f64::from(top)
            && *p.y() <= f64::from(bottom)
    }
}

/// Request descriptor submitted to [`OverlayRoot::push`].
#[derive(Debug, Clone)]
pub struct OverlayRequest {
    kind: OverlayKind,
    title: String,
    anchor: Option<Rect>,
    size: (f32, f32),
    placement: Placement,
    focus_trap: bool,
    dismiss_on_outside: bool,
    dismiss_on_escape: bool,
    scroll_lock: bool,
    margin: f32,
}

impl OverlayRequest {
    /// Creates an overlay request with sensible defaults per [`OverlayKind`].
    #[must_use]
    pub fn new(kind: OverlayKind, title: impl Into<String>, size: (f32, f32)) -> Self {
        let modal = matches!(
            kind,
            OverlayKind::Dialog
                | OverlayKind::Sheet
                | OverlayKind::Drawer
                | OverlayKind::AlertDialog
        );
        let dismiss_outside = !matches!(kind, OverlayKind::AlertDialog | OverlayKind::Toast);
        let dismiss_escape = !matches!(kind, OverlayKind::AlertDialog | OverlayKind::Toast);
        Self {
            kind,
            title: title.into(),
            anchor: None,
            size,
            placement: Placement::BottomStart,
            focus_trap: modal,
            dismiss_on_outside: dismiss_outside,
            dismiss_on_escape: dismiss_escape,
            scroll_lock: modal,
            margin: 6.0,
        }
    }

    /// Sets the anchor rectangle for positioned overlays (Popover, Tooltip, Menus).
    #[must_use]
    pub const fn anchor(mut self, anchor: Rect) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// Sets the preferred placement relative to the anchor.
    #[must_use]
    pub const fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// Explicitly toggles focus trapping.
    #[must_use]
    pub const fn focus_trap(mut self, enabled: bool) -> Self {
        self.focus_trap = enabled;
        self
    }

    /// Explicitly toggles outside-click dismissal.
    #[must_use]
    pub const fn dismiss_on_outside(mut self, enabled: bool) -> Self {
        self.dismiss_on_outside = enabled;
        self
    }

    /// Explicitly toggles Escape dismissal.
    #[must_use]
    pub const fn dismiss_on_escape(mut self, enabled: bool) -> Self {
        self.dismiss_on_escape = enabled;
        self
    }

    /// Explicitly toggles background scroll locking.
    #[must_use]
    pub const fn scroll_lock(mut self, enabled: bool) -> Self {
        self.scroll_lock = enabled;
        self
    }

    /// Sets the gap between anchor and overlay in logical pixels.
    #[must_use]
    pub const fn margin(mut self, margin: f32) -> Self {
        self.margin = margin;
        self
    }
}

/// Framework-managed overlay portal stack providing z-index allocation, collision placement,
/// hit testing, focus-trap queries, and scroll locking.
#[derive(Debug, Clone)]
pub struct OverlayRoot {
    entries: Vec<OverlayEntry>,
    next_id: u64,
    next_z: u32,
}

impl Default for OverlayRoot {
    fn default() -> Self {
        Self::with_z_base(1000)
    }
}

impl OverlayRoot {
    /// Creates an empty overlay stack starting z-index allocation from `z_base`.
    #[must_use]
    pub const fn with_z_base(z_base: u32) -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
            next_z: z_base,
        }
    }

    /// Pushes a new overlay onto the portal stack and resolves its viewport-safe rectangle.
    pub fn push(&mut self, request: OverlayRequest, viewport: Rect) -> OverlayId {
        let id = OverlayId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        let z = self.next_z;
        self.next_z = self.next_z.saturating_add(1);

        let rect = compute_overlay_rect(
            request.kind,
            request.anchor,
            request.size,
            viewport,
            request.placement,
            request.margin,
        );

        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.components.overlay",
            overlay_id = id.raw(),
            kind = ?request.kind,
            z = z,
            "overlay pushed"
        );

        self.entries.push(OverlayEntry {
            id,
            kind: request.kind,
            z,
            anchor: request.anchor,
            placement: request.placement,
            size: request.size,
            margin: request.margin,
            rect,
            focus_trap: request.focus_trap,
            dismiss_on_outside: request.dismiss_on_outside,
            dismiss_on_escape: request.dismiss_on_escape,
            scroll_lock: request.scroll_lock,
            title: request.title,
        });
        id
    }

    /// Dismisses the overlay matching `id`, returning true if it was present.
    pub fn dismiss(&mut self, id: OverlayId) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        let removed = self.entries.len() != before;
        #[cfg(feature = "logging")]
        if removed {
            apex::log::debug!(
                target: "apex.components.overlay",
                overlay_id = id.raw(),
                "overlay dismissed"
            );
        }
        removed
    }

    /// Handles an Escape press by dismissing the topmost escape-dismissible overlay.
    pub fn handle_escape(&mut self) -> Option<OverlayId> {
        let top = self.entries.last()?;
        if top.dismiss_on_escape {
            let id = top.id;
            self.entries.pop();
            return Some(id);
        }
        None
    }

    /// Handles a pointer down at `point`, dismissing the topmost overlay if it lies outside
    /// and permits outside dismissal.
    pub fn handle_outside_click(&mut self, point: Point) -> Option<OverlayId> {
        let top = self.entries.last()?;
        if !top.contains(point) && top.dismiss_on_outside {
            let id = top.id;
            self.entries.pop();
            return Some(id);
        }
        None
    }

    /// Returns the topmost overlay whose resolved rectangle contains `point`.
    #[must_use]
    pub fn top_at(&self, point: Point) -> Option<OverlayId> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.contains(point))
            .map(|entry| entry.id)
    }

    /// Returns true if any active overlay locks background scrolling.
    #[must_use]
    pub fn is_scroll_locked(&self) -> bool {
        self.entries.iter().any(|entry| entry.scroll_lock)
    }

    /// Returns the topmost overlay that traps keyboard focus, if any.
    #[must_use]
    pub fn active_focus_trap(&self) -> Option<&OverlayEntry> {
        self.entries.iter().rev().find(|entry| entry.focus_trap)
    }

    /// Returns all active overlays ordered from lowest z-index to highest z-index.
    #[must_use]
    pub fn entries(&self) -> &[OverlayEntry] {
        &self.entries
    }

    /// Finds an active overlay entry by `id`.
    #[must_use]
    pub fn get(&self, id: OverlayId) -> Option<&OverlayEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// Recomputes all overlay positions after a viewport resize.
    pub fn relayout(&mut self, viewport: Rect) {
        for entry in &mut self.entries {
            entry.rect = compute_overlay_rect(
                entry.kind,
                entry.anchor,
                entry.size,
                viewport,
                entry.placement,
                entry.margin,
            );
        }
    }
}

/// Computes a collision-flipped, viewport-clamped logical rectangle for an overlay surface.
#[must_use]
pub fn compute_overlay_rect(
    kind: OverlayKind,
    anchor: Option<Rect>,
    size: (f32, f32),
    viewport: Rect,
    placement: Placement,
    margin: f32,
) -> Rect {
    let [vl, vt, vr, vb] = viewport.edges();
    let vw = (vr - vl).max(1.0);
    let vh = (vb - vt).max(1.0);
    let w = size.0.clamp(1.0, vw);
    let h = size.1.clamp(1.0, vh);
    let gap = margin.max(0.0);

    let (mut x, mut y) = match (kind, anchor) {
        (OverlayKind::Dialog | OverlayKind::AlertDialog, _) => {
            (vl + (vw - w) * 0.5, vt + (vh - h) * 0.5)
        }
        (OverlayKind::Drawer, _) => (vr - w, vt),
        (OverlayKind::Sheet, _) => (vl + (vw - w) * 0.5, vb - h),
        (OverlayKind::Toast, _) => (vr - w - gap, vb - h - gap),
        (_, Some(anchor_rect)) => {
            let [al, at, ar, ab] = anchor_rect.edges();
            let aw = ar - al;
            let ah = ab - at;
            match placement {
                Placement::Bottom | Placement::BottomStart | Placement::BottomEnd => {
                    let cand_y = ab + gap;
                    let flipped_y = at - gap - h;
                    let y = if cand_y + h <= vb || flipped_y < vt {
                        cand_y
                    } else {
                        flipped_y
                    };
                    let x = align_horizontal(al, aw, ar, w, placement);
                    (x, y)
                }
                Placement::Top | Placement::TopStart | Placement::TopEnd => {
                    let cand_y = at - gap - h;
                    let flipped_y = ab + gap;
                    let y = if cand_y >= vt || flipped_y + h > vb {
                        cand_y
                    } else {
                        flipped_y
                    };
                    let x = align_horizontal(al, aw, ar, w, placement);
                    (x, y)
                }
                Placement::Right => {
                    let cand_x = ar + gap;
                    let flipped_x = al - gap - w;
                    let x = if cand_x + w <= vr || flipped_x < vl {
                        cand_x
                    } else {
                        flipped_x
                    };
                    (x, at + (ah - h) * 0.5)
                }
                Placement::Left => {
                    let cand_x = al - gap - w;
                    let flipped_x = ar + gap;
                    let x = if cand_x >= vl || flipped_x + w > vr {
                        cand_x
                    } else {
                        flipped_x
                    };
                    (x, at + (ah - h) * 0.5)
                }
            }
        }
        (_, None) => (vl + (vw - w) * 0.5, vt + (vh - h) * 0.5),
    };

    // Final viewport clamp guarantees the overlay never clips out of bounds.
    x = x.clamp(vl, (vr - w).max(vl));
    y = y.clamp(vt, (vb - h).max(vt));
    Rect::from_xywh(x, y, w, h).unwrap_or(viewport)
}

fn align_horizontal(al: f32, aw: f32, ar: f32, w: f32, placement: Placement) -> f32 {
    match placement {
        Placement::TopStart | Placement::BottomStart => al,
        Placement::TopEnd | Placement::BottomEnd => ar - w,
        _ => al + (aw - w) * 0.5,
    }
}

/// Renders an overlay container surface (Dialog, Popover, Drawer, Sheet, Toast, Tooltip, Menu)
/// with title header and body slot, ready to mount inside a portal [`Element::stack`].
pub fn overlay_surface(
    entry: &OverlayEntry,
    body: Element,
    on_close: Option<impl Fn() + 'static>,
) -> Element {
    let [l, t, r, b] = entry.rect.edges();
    let width = (r - l).max(80.0);
    let height = (b - t).max(32.0);
    let (surface, title_ink) = match entry.kind {
        OverlayKind::Popover => (ColorToken::Overlay, ColorToken::PopoverForeground),
        _ => (ColorToken::Surface, ColorToken::Text),
    };
    let mut header_children = vec![Element::text(entry.title.clone()).foreground_token(title_ink)];
    if let Some(close_cb) = on_close {
        header_children.push(Element::button("Close", close_cb).key("overlay-close"));
    }
    let header = Element::row(header_children).gap(8.0);
    let children = if matches!(entry.kind, OverlayKind::Tooltip | OverlayKind::Toast) {
        vec![body]
    } else {
        vec![header, body]
    };
    Element::column(children)
        .key(format!("overlay-{}", entry.id.raw()))
        .width(width)
        .height(height)
        .padding(10.0)
        .gap(8.0)
        .radius(8.0)
        .background_token(surface)
        .clip(true)
}

/// 渲染按 `entry.rect` 绝对定位（`.absolute().inset_xy(left, top)`）的门户浮层容器，适用于 [`Element::stack`] 根浮层。
pub fn overlay_surface_positioned(
    entry: &OverlayEntry,
    body: Element,
    on_close: Option<impl Fn() + 'static>,
) -> Element {
    let [l, t, ..] = entry.rect.edges();
    overlay_surface(entry, body, on_close)
        .absolute()
        .inset_xy(l, t)
}
