use std::fmt::Display;
use std::rc::Rc;

use crate::runtime::{Element, NodeId, Reactive, Rect, Signal, Ui, ViewObserver, Window};

/// Capability of a mounted [`NativeView`] slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeViewStatus {
    /// Apex content is shown: no adapter is installed or the slot is not fully visible.
    Fallback,
    /// An operating system child is covering the slot.
    Native,
    /// Creating or updating the native child failed; Apex content is shown instead.
    Unavailable,
}

/// Window-local placement of a native child after Apex layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NativePlacement {
    bounds: Rect,
    scale_factor: f64,
}

impl NativePlacement {
    /// Logical client-area rectangle of the slot.
    #[must_use]
    pub const fn bounds(self) -> Rect {
        self.bounds
    }

    /// Physical pixels per logical pixel on the host display.
    #[must_use]
    pub const fn scale_factor(self) -> f64 {
        self.scale_factor
    }
}

/// A UI-thread adapter for a child of the provided native window, not a separate top-level window.
/// The adapter must destroy its child when dropped. Factory-created children start hidden.
pub trait NativeChild {
    /// Diagnostic from the backing platform.
    type Error: Display;

    /// Positions and shows the child, or hides it without discarding state on `None`.
    /// A placement update must not grab keyboard focus from another control.
    ///
    /// # Errors
    /// Returns the native adapter failure. The host drops the child and shows fallback on error.
    fn place(&mut self, placement: Option<NativePlacement>) -> Result<(), Self::Error>;
}

/// A named, keyed slot for a native child, with a live Apex view when no native child is visible.
/// Use a single host per slot, with the same graph as the containing [`crate::runtime::ViewHost`].
#[derive(Clone)]
pub struct NativeView {
    key: Rc<str>,
    name: Rc<str>,
    size: [f32; 2],
    status: Signal<NativeViewStatus>,
}

impl NativeView {
    /// Creates a stable slot at the given logical size. The key must be unique within the window.
    /// Invalid extents result in an empty slot rather than a native mount.
    pub fn new(
        graph: &Reactive,
        key: impl Into<Rc<str>>,
        name: impl Into<Rc<str>>,
        size: [f32; 2],
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            size: Rect::from_xywh(0.0, 0.0, size[0], size[1]).map_or([0.0; 2], Rect::size),
            status: graph.signal(NativeViewStatus::Fallback),
        }
    }

    /// Reads the adapter state, tracking it in reactive views.
    #[must_use]
    pub fn status(&self) -> NativeViewStatus {
        self.status.get()
    }

    /// Builds the semantic group. The fallback remains interactive until the native child is shown.
    /// It is not mounted alongside the native child.
    pub fn view(&self, fallback: impl FnOnce() -> Element) -> Element {
        let [width, height] = self.size;
        Element::column((self.status() != NativeViewStatus::Native).then(fallback))
            .key(Rc::clone(&self.key))
            .width(width)
            .height(height)
            .clip(true)
            .flex_shrink(0.0)
            .accessibility_label(Rc::clone(&self.name))
    }

    /// Creates a desktop layout observer owning the native child. Use it with
    /// [`crate::runtime::run_view_with_observer`] or forward [`ViewObserver::on_view_layout`] from an
    /// application observer. The factory is only called for a slot whose visible area reaches
    /// `DEFAULT_MIN_VISIBLE_RATIO` after subtracting active modal regions, and is not
    /// retried after failure until the slot is removed and mounted again.
    ///
    /// A child is not an Apex-composited surface: it is a rectangular OS window, so a partially
    /// occluded slot either keeps the whole child (when enough area remains) or the child is
    /// hidden. Use [`crate::runtime::EmbeddedViewPlan`] directly when per-region input routing is needed.
    pub fn host<C: NativeChild, F: FnMut(&Window) -> Result<C, C::Error>>(
        &self,
        create: F,
    ) -> impl ViewObserver + use<C, F> {
        Host {
            view: self.clone(),
            create,
            node: None,
            child: None,
            placed: None,
            failed: false,
        }
    }
}

struct Host<C, F> {
    view: NativeView,
    create: F,
    node: Option<NodeId>,
    child: Option<(C, Window)>,
    placed: Option<NativePlacement>,
    failed: bool,
}

impl<C, F> Drop for Host<C, F> {
    fn drop(&mut self) {
        // The adapter must release native resources before the retained parent is released.
        self.child = None;
        self.view.status.set(NativeViewStatus::Fallback);
    }
}

impl<C: NativeChild, F: FnMut(&Window) -> Result<C, C::Error>> ViewObserver for Host<C, F> {
    fn on_view_layout(&mut self, window: &Window, ui: &Ui) {
        let node = ui.find_by_key(&self.view.key);
        if self.node != node {
            self.node = node;
            self.child = None;
            self.placed = None;
            self.failed = false;
            self.view.status.set(NativeViewStatus::Fallback);
        }
        if self.failed {
            return;
        }
        let placement = node.and_then(|node| visible_placement(ui, node, window.scale_factor()));
        if placement == self.placed {
            return;
        }
        if let Err(error) = self.place_child(window, placement) {
            #[cfg(feature = "logging")]
            apex::log::warn!(target: "apex.native_view", "native child unavailable: {error}");
            #[cfg(not(feature = "logging"))]
            let _ = error;
            self.child = None;
            self.placed = None;
            self.failed = true;
            self.view.status.set(NativeViewStatus::Unavailable);
            return;
        }
        self.placed = placement;
        self.view.status.set(if placement.is_some() {
            NativeViewStatus::Native
        } else {
            NativeViewStatus::Fallback
        });
    }
}

impl<C: NativeChild, F: FnMut(&Window) -> Result<C, C::Error>> Host<C, F> {
    fn place_child(
        &mut self,
        window: &Window,
        placement: Option<NativePlacement>,
    ) -> Result<(), C::Error> {
        if placement.is_some() && self.child.is_none() {
            self.child = Some(((self.create)(window)?, window.clone()));
        }
        if let Some((child, _window)) = self.child.as_mut() {
            child.place(placement)?;
        }
        Ok(())
    }
}

fn visible_placement(ui: &Ui, node: NodeId, scale_factor: f64) -> Option<NativePlacement> {
    let bounds = ui.bounds(node)?;
    if !scale_factor.is_finite() || scale_factor <= 0.0 {
        return None;
    }
    let visible = ui.visible_bounds(node)?;
    // 祖先裁剪会缩小 `visible_bounds`。原生子视图是矩形 OS 窗口，只能按完整 `bounds` 放置，
    // 若已被裁剪就必须退回 Apex 内容，否则原生窗口会溢出裁剪区盖住其它控件。
    if visible != bounds {
        return None;
    }
    // 遮挡来源是当前所有模态层。与原实现「存在任意模态即整体隐藏」不同，这里按面积判定：
    // 只有当模态层盖住的面积超过 75% 时才退回，避免一个角落 tooltip 清空整个 WebView。
    let occluders = ui.modal_regions();
    let plan = crate::runtime::EmbeddedViewPlan::resolve(visible, &occluders);
    plan.keeps_native_child_default()
        .then_some(NativePlacement {
            bounds,
            scale_factor,
        })
}

/// A WebView2 child for Windows. Requires the `native-webview` feature and an installed runtime.
#[cfg(all(windows, feature = "native-webview"))]
pub struct WindowsWebView {
    view: wry::WebView,
    visible: bool,
}

#[cfg(all(windows, feature = "native-webview"))]
impl WindowsWebView {
    /// Creates a hidden child from application-owned HTML. Use only trusted markup and resources;
    /// this adapter does not provide an isolated environment for untrusted documents.
    ///
    /// # Errors
    /// Returns a WebView2 availability, window handle or creation error.
    pub fn new(window: &Window, html: impl Into<String>) -> wry::Result<Self> {
        wry::webview_version()?;
        wry::WebViewBuilder::new()
            .with_html(html)
            .with_visible(false)
            .with_focused(false)
            .with_incognito(true)
            .with_navigation_handler(|url| url == "about:blank")
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .build_as_child(window)
            .map(|view| Self {
                view,
                visible: false,
            })
    }
}

#[cfg(all(windows, feature = "native-webview"))]
impl NativeChild for WindowsWebView {
    type Error = wry::Error;

    fn place(&mut self, placement: Option<NativePlacement>) -> wry::Result<()> {
        if let Some(placement) = placement {
            let [left, top, right, bottom] = placement
                .bounds()
                .edges()
                .map(|edge| (f64::from(edge) * placement.scale_factor()).round() as i32);
            self.view.set_bounds(wry::Rect {
                position: wry::dpi::PhysicalPosition::new(left, top).into(),
                size: wry::dpi::PhysicalSize::new(
                    right.saturating_sub(left),
                    bottom.saturating_sub(top),
                )
                .into(),
            })?;
        }
        let visible = placement.is_some();
        if self.visible != visible {
            self.view.set_visible(visible)?;
            self.visible = visible;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{Accessibility, PhysicalSize, Scene, ViewHost, accesskit::Role};
    use anyhow::Context as _;
    use apex::components::{UiConfig, widgets::SplashScreen};

    #[test]
    fn native_view_keeps_named_interactive_fallback_until_child_is_shown() -> anyhow::Result<()> {
        let graph = Reactive::default();
        let slot = NativeView::new(&graph, "embed", "Embedded preview", [120.0, 60.0]);
        let mut host = ViewHost::new(graph, {
            let slot = slot.clone();
            move || slot.view(|| Element::button("Fallback", || {}).key("fallback"))
        });
        let mut scene = Scene::default();
        let size = PhysicalSize::new(400, 200);
        for status in [
            NativeViewStatus::Fallback,
            NativeViewStatus::Native,
            NativeViewStatus::Unavailable,
        ] {
            slot.status.set(status);
            host.sync(&mut scene, size, 1.5)?;
            let ui = host.ui().context("mounted view")?;
            let node = ui.find_by_key("embed").context("slot")?;
            assert_eq!(
                visible_placement(ui, node, 1.5).map(|position| position.scale_factor),
                Some(1.5)
            );
            let tree = Accessibility::default()
                .update(ui, "Apex", 1.5)
                .context("semantic tree")?;
            assert!(tree.nodes.iter().any(|(_, node)| {
                node.role() == Role::Group && node.label() == Some("Embedded preview")
            }));
            let fallback = ui.find_by_key("fallback");
            assert_eq!(fallback.is_some(), status != NativeViewStatus::Native);
            if let Some(fallback) = fallback {
                assert!(ui.can_activate(fallback));
            }
            assert!(!host.has_pending_work());
        }
        host.sync(&mut scene, PhysicalSize::new(100, 200), 1.5)?;
        let ui = host.ui().context("clipped view")?;
        let node = ui.find_by_key("embed").context("clipped slot")?;
        assert!(ui.visible_bounds(node).is_some());
        assert!(visible_placement(ui, node, 1.5).is_none());
        Ok(())
    }

    #[test]
    fn native_view_does_not_cover_modal_or_accept_invalid_scale() -> anyhow::Result<()> {
        let graph = Reactive::default();
        let slot = NativeView::new(&graph, "embed", "Embedded preview", [120.0, 60.0]);
        let splash = SplashScreen::new(&graph, "Loading", "Please wait", true, |_| {});
        let mut host = ViewHost::new(graph, {
            let splash = splash.clone();
            move || {
                splash.view(
                    slot.view(|| Element::text("Fallback")),
                    &UiConfig::default(),
                )
            }
        });
        let mut scene = Scene::default();
        let size = PhysicalSize::new(400, 200);
        host.sync(&mut scene, size, 1.0)?;
        let ui = host.ui().context("mounted view")?;
        let node = ui.find_by_key("embed").context("slot behind modal")?;
        assert!(ui.visible_bounds(node).is_some());
        assert!(ui.modal_active());
        assert!(visible_placement(ui, node, 1.0).is_none());
        assert!(splash.finish());
        host.sync(&mut scene, size, 1.0)?;
        let ui = host.ui().context("revealed view")?;
        assert_eq!(ui.find_by_key("embed"), Some(node));
        assert!(!ui.modal_active());
        assert!(visible_placement(ui, node, 1.0).is_some());
        assert!(visible_placement(ui, node, f64::NAN).is_none());
        assert!(visible_placement(ui, node, 0.0).is_none());
        Ok(())
    }
}
