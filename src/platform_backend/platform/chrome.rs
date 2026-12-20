//! 7-tuple surface material contracts, Win11 Snap Layouts titlebar hit regions, cutout
//! click-through masks, OS appearance/IME surrounding text, and extended desktop service specs.

use std::ops::Range;

use apex_base::core::{Point, Rect, RoundedRectHit};
use apex_macros::Getter;

use crate::platform::Backdrop;

/// Rendering/compositing backend chosen for a window surface backdrop.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceBackend {
    /// Deterministic CPU/GPU opaque fallback paint without native compositor blur.
    #[default]
    SoftwareFallback,
    /// Windows DWM Mica/Acrylic/Tabbed backdrop backend.
    WindowsDwm,
    /// macOS NSVisualEffectView / Liquid Glass compositor backend.
    MacOsVisualEffect,
    /// Linux Wayland / KDE / X11 compositor blur backend.
    LinuxCompositor,
}

/// Visual fidelity achieved by the resolved backdrop contract.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceFidelity {
    /// Opaque painted fallback with no live translucent backdrop.
    #[default]
    Fallback,
    /// Approximate shader/software frosted simulation.
    Simulated,
    /// Native OS compositor material successfully applied.
    Native,
}

/// Hard pixel-clearing contract separating opaque and composited-transparent surfaces.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceMode {
    /// Standard solid opaque surface; pixel clear uses opaque window clear color.
    #[default]
    SolidOpaque,
    /// Material fallback painted inside the client buffer; transparent clear is strictly forbidden.
    PaintedOpaque,
    /// OS compositor confirmed translucent surface; transparent pixel clear is allowed.
    CompositedTransparent,
}

/// Complete 7-tuple window surface material contract explicitly separating capability probing
/// from platform apply success so failed applies fall back to `PaintedOpaque` in the same frame.
#[derive(Debug, Clone, PartialEq, Eq, Getter)]
pub struct SurfaceContract {
    requested_effect: Backdrop,
    effective_effect: Backdrop,
    backend: SurfaceBackend,
    fidelity: SurfaceFidelity,
    surface_mode: SurfaceMode,
    platform_applied: bool,
    reason: String,
}

impl SurfaceContract {
    /// Hard rule: clearing transparent pixels is permitted ONLY when the surface mode is
    /// [`SurfaceMode::CompositedTransparent`] and native platform application succeeded.
    #[must_use]
    pub const fn allows_clear_pixels(&self) -> bool {
        matches!(self.surface_mode, SurfaceMode::CompositedTransparent) && self.platform_applied
    }
}

/// Evaluates an ordered list of preferred [`Backdrop`] candidates, strictly separating capability
/// probing (`probe`) from native application (`apply`). Any apply failure falls back immediately to
/// [`SurfaceMode::PaintedOpaque`] with the recorded failure reason.
pub fn resolve_surface_contract(
    candidates: &[Backdrop],
    mut probe: impl FnMut(Backdrop) -> Option<(SurfaceBackend, SurfaceFidelity)>,
    mut apply: impl FnMut(Backdrop) -> Result<(), String>,
) -> SurfaceContract {
    let requested_effect = candidates.first().copied().unwrap_or(Backdrop::None);
    let mut last_reason = String::from("no native backdrop candidate supported");

    for &candidate in candidates {
        if candidate == Backdrop::None {
            return SurfaceContract {
                requested_effect,
                effective_effect: Backdrop::None,
                backend: SurfaceBackend::SoftwareFallback,
                fidelity: SurfaceFidelity::Fallback,
                surface_mode: SurfaceMode::SolidOpaque,
                platform_applied: true,
                reason: String::from("solid opaque requested"),
            };
        }
        let Some((backend, fidelity)) = probe(candidate) else {
            continue;
        };
        match apply(candidate) {
            Ok(()) => {
                #[cfg(feature = "logging")]
                apex_base::log::info!(
                    target: "apex.platform",
                    backend = ?backend,
                    fidelity = ?fidelity,
                    "native surface backdrop applied"
                );
                return SurfaceContract {
                    requested_effect,
                    effective_effect: candidate,
                    backend,
                    fidelity,
                    surface_mode: SurfaceMode::CompositedTransparent,
                    platform_applied: true,
                    reason: String::from("applied"),
                };
            }
            Err(err) => {
                #[cfg(feature = "logging")]
                apex_base::log::warn!(
                    target: "apex.platform",
                    backend = ?backend,
                    error = %err,
                    "surface backdrop apply failed; falling back to PaintedOpaque"
                );
                last_reason = err;
            }
        }
    }

    SurfaceContract {
        requested_effect,
        effective_effect: Backdrop::None,
        backend: SurfaceBackend::SoftwareFallback,
        fidelity: SurfaceFidelity::Fallback,
        surface_mode: SurfaceMode::PaintedOpaque,
        platform_applied: false,
        reason: last_reason,
    }
}

/// Hit-test classification for custom frameless title bars (including Win11 Snap Layouts `HTMAXBUTTON`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeHitResult {
    /// Normal interactive client area (not dragged by window chrome).
    Client,
    /// Draggable window titlebar caption region.
    Caption,
    /// Minimize window caption button.
    MinimizeButton,
    /// Maximize/Restore button mapped to `HTMAXBUTTON` on Win11 for native Snap Layouts.
    MaximizeButton,
    /// Close window caption button.
    CloseButton,
    /// Window resize border outside caption controls.
    ResizeBorder,
}

/// Declarative custom titlebar hit-test geometry supporting HiDPI physical-to-logical conversion,
/// excluded interactive controls, and Win11 Snap Layouts maximize button forwarding.
#[derive(Debug, Clone)]
pub struct TitleBarHitRegion {
    bar_rect: Rect,
    minimize_button: Option<Rect>,
    maximize_button: Option<Rect>,
    close_button: Option<Rect>,
    excluded_rects: Vec<Rect>,
}

impl TitleBarHitRegion {
    /// Creates a titlebar hit region covering `bar_rect` in logical window coordinates.
    #[must_use]
    pub const fn new(bar_rect: Rect) -> Self {
        Self {
            bar_rect,
            minimize_button: None,
            maximize_button: None,
            close_button: None,
            excluded_rects: Vec::new(),
        }
    }

    /// Registers the logical bounds of the minimize button.
    #[must_use]
    pub const fn with_minimize_button(mut self, rect: Rect) -> Self {
        self.minimize_button = Some(rect);
        self
    }

    /// Registers the logical bounds of the maximize/restore button (Win11 `HTMAXBUTTON`).
    #[must_use]
    pub const fn with_maximize_button(mut self, rect: Rect) -> Self {
        self.maximize_button = Some(rect);
        self
    }

    /// Registers the logical bounds of the close button.
    #[must_use]
    pub const fn with_close_button(mut self, rect: Rect) -> Self {
        self.close_button = Some(rect);
        self
    }

    /// Excludes an interactive child control (e.g. search input or tab strip) from caption dragging.
    #[must_use]
    pub fn with_excluded_rect(mut self, rect: Rect) -> Self {
        self.excluded_rects.push(rect);
        self
    }

    /// Classifies a point in logical window coordinates.
    #[must_use]
    pub fn hit_test_logical(&self, point: Point) -> ChromeHitResult {
        if !self.bar_rect.contains(point) {
            return ChromeHitResult::Client;
        }
        if self.close_button.is_some_and(|r| r.contains(point)) {
            return ChromeHitResult::CloseButton;
        }
        if self.maximize_button.is_some_and(|r| r.contains(point)) {
            return ChromeHitResult::MaximizeButton;
        }
        if self.minimize_button.is_some_and(|r| r.contains(point)) {
            return ChromeHitResult::MinimizeButton;
        }
        if self.excluded_rects.iter().any(|r| r.contains(point)) {
            return ChromeHitResult::Client;
        }
        ChromeHitResult::Caption
    }

    /// Classifies a point in physical OS coordinates (e.g., Win32 `WM_NCHITTEST` `lParam`) at `scale`.
    #[must_use]
    pub fn hit_test_physical(&self, physical: Point, scale: f64) -> ChromeHitResult {
        let s = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let logical = Point::new(*physical.x() / s, *physical.y() / s);
        self.hit_test_logical(logical)
    }
}

/// Non-rectangular click-through mask for floating/notch/cutout windows.
#[derive(Debug, Default, Clone)]
pub struct CutoutWindowMask {
    regions: Vec<RoundedRectHit>,
    dragging: bool,
}

impl CutoutWindowMask {
    /// Creates an empty cutout mask (all pixels pass through until opaque regions are added).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a visible interactive rounded/rotated region that intercepts pointer events.
    pub fn add_region(&mut self, shape: RoundedRectHit) {
        self.regions.push(shape);
    }

    /// Clears all interactive regions.
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    /// Sets whether an active drag operation is holding pointer capture across transparent pixels.
    pub fn set_dragging(&mut self, dragging: bool) {
        self.dragging = dragging;
    }

    /// Returns `true` if `point` should be captured by the window rather than passed through to
    /// underlying desktop windows.
    #[must_use]
    pub fn captures_pointer(&self, point: Point) -> bool {
        self.dragging || self.regions.iter().any(|shape| shape.contains(point))
    }
}

/// Operating system color scheme preference.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum OsColorScheme {
    /// Standard light appearance.
    #[default]
    Light,
    /// Standard dark appearance.
    Dark,
    /// High-contrast accessibility appearance.
    HighContrast,
}

/// Snapshot of host OS theme and accessibility visual preferences.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Getter)]
pub struct SystemAppearance {
    color_scheme: OsColorScheme,
    reduced_motion: bool,
    reduced_transparency: bool,
}

impl SystemAppearance {
    /// Creates an OS appearance snapshot.
    #[must_use]
    pub const fn new(
        color_scheme: OsColorScheme,
        reduced_motion: bool,
        reduced_transparency: bool,
    ) -> Self {
        Self {
            color_scheme,
            reduced_motion,
            reduced_transparency,
        }
    }
}

/// Maximum number of Unicode scalar values returned around the caret for IME surrounding text.
pub const MAX_SURROUNDING_RUNES: usize = 512;

/// IME surrounding-text window supplied to native input methods for reconversion and dead keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurroundingTextReply {
    text: String,
    caret_offset_in_window: usize,
    marked_range: Option<Range<usize>>,
}

impl SurroundingTextReply {
    /// Extracts up to 512 Unicode scalars centered around `caret_byte` inside `document`.
    #[must_use]
    pub fn from_document(
        document: &str,
        caret_byte: usize,
        marked_range: Option<Range<usize>>,
    ) -> Self {
        let clamped_caret = caret_byte.min(document.len());
        let chars: Vec<(usize, char)> = document.char_indices().collect();
        let caret_char_idx = chars
            .iter()
            .position(|(b, _)| *b >= clamped_caret)
            .unwrap_or(chars.len());
        let half = MAX_SURROUNDING_RUNES / 2;
        let start_char = caret_char_idx.saturating_sub(half);
        let end_char = (start_char + MAX_SURROUNDING_RUNES).min(chars.len());
        let byte_start = chars.get(start_char).map_or(0, |(b, _)| *b);
        let byte_end = chars.get(end_char).map_or(document.len(), |(b, _)| *b);
        let window_text = document[byte_start..byte_end].to_string();
        let local_marked = marked_range.and_then(|r| {
            let s = r.start.max(byte_start).min(byte_end);
            let e = r.end.max(byte_start).min(byte_end);
            (s <= e).then_some((s - byte_start)..(e - byte_start))
        });
        Self {
            text: window_text,
            caret_offset_in_window: clamped_caret.saturating_sub(byte_start),
            marked_range: local_marked,
        }
    }

    /// UTF-8 text snippet surrounding the caret (at most 512 runes).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Byte offset of the caret within [`Self::text`].
    #[must_use]
    pub const fn caret_offset(&self) -> usize {
        self.caret_offset_in_window
    }

    /// Optional active IME marked range relative to [`Self::text`].
    #[must_use]
    pub fn marked_range(&self) -> Option<Range<usize>> {
        self.marked_range.clone()
    }
}

/// Platform IME request to replace a specific byte span in the focused text client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImeReplaceRequest {
    range: Range<usize>,
    replacement: String,
}

impl ImeReplaceRequest {
    /// Creates an IME range replacement command.
    #[must_use]
    pub fn new(range: Range<usize>, replacement: impl Into<String>) -> Self {
        Self {
            range,
            replacement: replacement.into(),
        }
    }

    /// Byte span to replace.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// Replacement UTF-8 string.
    #[must_use]
    pub fn replacement(&self) -> &str {
        &self.replacement
    }
}

/// Standard OS menu reserved roles mapped natively across macOS AppMenu, Windows, and Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuReservedRole {
    /// Application "About" panel item.
    About,
    /// Quit application item.
    Quit,
    /// Standard undo action.
    Undo,
    /// Standard redo action.
    Redo,
    /// Standard clipboard cut.
    Cut,
    /// Standard clipboard copy.
    Copy,
    /// Standard clipboard paste.
    Paste,
    /// Select all text/items.
    SelectAll,
    /// Hide application window.
    Hide,
    /// Minimize window.
    Minimize,
    /// Toggle native fullscreen.
    Fullscreen,
}

/// Actionable desktop notification category metadata.
#[derive(Debug, Clone, PartialEq, Eq, Getter)]
pub struct NotificationCategory {
    identifier: String,
    action_ids: Vec<String>,
}

impl NotificationCategory {
    /// Creates a notification category with interactive action button identifiers.
    #[must_use]
    pub fn new(identifier: impl Into<String>, action_ids: Vec<String>) -> Self {
        Self {
            identifier: identifier.into(),
            action_ids,
        }
    }
}

/// Dock/taskbar badge descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Getter)]
pub struct DockBadgeSpec {
    label: String,
}

impl DockBadgeSpec {
    /// Creates a dock/taskbar badge with short counter/status text.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

/// OS login auto-launch registration descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Getter)]
pub struct AutoLaunchPolicy {
    app_name: String,
    enabled: bool,
}

impl AutoLaunchPolicy {
    /// Creates an auto-launch policy entry.
    #[must_use]
    pub fn new(app_name: impl Into<String>, enabled: bool) -> Self {
        Self {
            app_name: app_name.into(),
            enabled,
        }
    }
}

/// File extension association metadata for OS shell registration.
#[derive(Debug, Clone, PartialEq, Eq, Getter)]
pub struct FileAssociationSpec {
    extension: String,
    description: String,
}

impl FileAssociationSpec {
    /// Creates a file extension association descriptor.
    #[must_use]
    pub fn new(extension: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            extension: extension.into(),
            description: description.into(),
        }
    }
}

/// Custom OS URL scheme registration metadata (e.g., `apex://`).
#[derive(Debug, Clone, PartialEq, Eq, Getter)]
pub struct UrlSchemeSpec {
    scheme: String,
    description: String,
}

impl UrlSchemeSpec {
    /// Creates a custom URL scheme descriptor.
    #[must_use]
    pub fn new(scheme: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            scheme: scheme.into(),
            description: description.into(),
        }
    }
}

/// Coalesces redraw requests while a window is hidden, runs low-frequency background logic ticks,
/// and triggers a catch-up full redraw upon becoming visible again.
#[derive(Debug, Clone)]
pub struct HiddenWindowHeartbeat {
    visible: bool,
    pending_full_redraw: bool,
    logic_interval_ms: u64,
    elapsed_ms: u64,
}

impl HiddenWindowHeartbeat {
    /// Creates a heartbeat scheduler with `logic_interval_ms` background cadence while hidden.
    #[must_use]
    pub fn new(logic_interval_ms: u64) -> Self {
        Self {
            visible: true,
            pending_full_redraw: false,
            logic_interval_ms: logic_interval_ms.max(16),
            elapsed_ms: 0,
        }
    }

    /// Updates surface visibility; returns `true` when transitioning hidden -> visible with pending
    /// dirty updates requiring a full catch-up redraw.
    pub fn set_visible(&mut self, visible: bool) -> bool {
        let was_visible = self.visible;
        self.visible = visible;
        if !was_visible && visible && self.pending_full_redraw {
            self.pending_full_redraw = false;
            self.elapsed_ms = 0;
            return true;
        }
        false
    }

    /// Records a state mutation; while hidden, mutations coalesce into a single catch-up flag.
    pub fn mark_dirty(&mut self) {
        if !self.visible {
            self.pending_full_redraw = true;
        }
    }

    /// Returns whether a deferred catch-up full redraw is pending.
    #[must_use]
    pub const fn has_pending_full_redraw(&self) -> bool {
        self.pending_full_redraw
    }

    /// Advances hidden-window logical clock by `delta_ms` and reports whether a background logic
    /// tick should execute (never triggers UI painting while hidden).
    pub fn should_run_logic_tick(&mut self, delta_ms: u64) -> bool {
        if self.visible {
            return false;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(delta_ms);
        if self.elapsed_ms >= self.logic_interval_ms {
            self.elapsed_ms %= self.logic_interval_ms;
            true
        } else {
            false
        }
    }
}
