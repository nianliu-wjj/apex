//! Extended desktop window styling, multi-monitor notch geometry, and backdrop material contracts.

use std::time::Duration;

use apex_base::core::{Point, Rect};

/// Z-order window stacking tier independent of OS window manager constants.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WindowLevel {
    /// Standard application window.
    #[default]
    Normal,
    /// Utility panel floating above normal windows.
    Floating,
    /// Menu bar / status-item overlay tier (maps to `NSStatusWindowLevel` on macOS).
    Status,
    /// Application modal tier.
    Modal,
}

/// Comprehensive declarative window style configuration covering transparent, frameless,
/// non-activating, and multi-space panel windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowStyle {
    decorations: bool,
    transparent: bool,
    has_shadow: bool,
    resizable: bool,
    movable: bool,
    level: WindowLevel,
    join_all_spaces: bool,
    full_screen_auxiliary: bool,
    hidden_in_mission_control: bool,
    activates_on_click: bool,
}

impl Default for WindowStyle {
    fn default() -> Self {
        Self::standard()
    }
}

impl WindowStyle {
    /// Standard decorated opaque resizable desktop window.
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            decorations: true,
            transparent: false,
            has_shadow: true,
            resizable: true,
            movable: true,
            level: WindowLevel::Normal,
            join_all_spaces: false,
            full_screen_auxiliary: false,
            hidden_in_mission_control: false,
            activates_on_click: true,
        }
    }

    /// Preset for a macOS/desktop top notch or floating HUD panel (frameless, transparent,
    /// status level, non-activating, visible across all workspaces/full-screen spaces).
    #[must_use]
    pub const fn notch_panel() -> Self {
        Self {
            decorations: false,
            transparent: true,
            has_shadow: false,
            resizable: false,
            movable: false,
            level: WindowLevel::Status,
            join_all_spaces: true,
            full_screen_auxiliary: true,
            hidden_in_mission_control: true,
            activates_on_click: false,
        }
    }

    /// Sets system window decorations (title bar and borders).
    #[must_use]
    pub const fn with_decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    /// Enables or disables per-pixel transparent window background.
    #[must_use]
    pub const fn with_transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    /// Enables or disables OS window drop shadow.
    #[must_use]
    pub const fn with_shadow(mut self, has_shadow: bool) -> Self {
        self.has_shadow = has_shadow;
        self
    }

    /// Enables or disables user resizing.
    #[must_use]
    pub const fn with_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Enables or disables user dragging of the window.
    #[must_use]
    pub const fn with_movable(mut self, movable: bool) -> Self {
        self.movable = movable;
        self
    }

    /// Sets the window stacking level.
    #[must_use]
    pub const fn with_level(mut self, level: WindowLevel) -> Self {
        self.level = level;
        self
    }

    /// Sets whether the window joins all virtual desktops / macOS Spaces.
    #[must_use]
    pub const fn with_join_all_spaces(mut self, enabled: bool) -> Self {
        self.join_all_spaces = enabled;
        self
    }

    /// Sets whether the window can appear alongside full-screen spaces.
    #[must_use]
    pub const fn with_full_screen_auxiliary(mut self, enabled: bool) -> Self {
        self.full_screen_auxiliary = enabled;
        self
    }

    /// Sets whether the window hides from Mission Control / overview exposés.
    #[must_use]
    pub const fn with_hidden_in_mission_control(mut self, enabled: bool) -> Self {
        self.hidden_in_mission_control = enabled;
        self
    }

    /// Sets whether clicking the window activates the owning application.
    #[must_use]
    pub const fn with_activates_on_click(mut self, enabled: bool) -> Self {
        self.activates_on_click = enabled;
        self
    }

    /// Returns whether decorations are enabled.
    #[must_use]
    pub const fn decorations(self) -> bool {
        self.decorations
    }

    /// Returns whether transparency is requested.
    #[must_use]
    pub const fn transparent(self) -> bool {
        self.transparent
    }

    /// Returns whether system window shadows are requested.
    #[must_use]
    pub const fn has_shadow(self) -> bool {
        self.has_shadow
    }

    /// Returns whether resizing is allowed.
    #[must_use]
    pub const fn resizable(self) -> bool {
        self.resizable
    }

    /// Returns whether moving is allowed.
    #[must_use]
    pub const fn movable(self) -> bool {
        self.movable
    }

    /// Returns the requested stacking level.
    #[must_use]
    pub const fn level(self) -> WindowLevel {
        self.level
    }

    /// Returns whether the window joins all virtual spaces.
    #[must_use]
    pub const fn join_all_spaces(self) -> bool {
        self.join_all_spaces
    }

    /// Returns whether full-screen auxiliary space visibility is requested.
    #[must_use]
    pub const fn full_screen_auxiliary(self) -> bool {
        self.full_screen_auxiliary
    }

    /// Returns whether hidden in Mission Control.
    #[must_use]
    pub const fn hidden_in_mission_control(self) -> bool {
        self.hidden_in_mission_control
    }

    /// Returns whether clicking activates the owning application.
    #[must_use]
    pub const fn activates_on_click(self) -> bool {
        self.activates_on_click
    }
}

/// Platform-normalized screen metrics including top camera notch / auxiliary safe areas.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    id: u32,
    name: String,
    frame: Rect,
    work_area: Rect,
    scale: f64,
    safe_area_top: f64,
    auxiliary_top_left: Option<Rect>,
    auxiliary_top_right: Option<Rect>,
}

impl ScreenInfo {
    /// Creates a [`ScreenInfo`] descriptor with normalized top-down logical coordinates.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        id: u32,
        name: impl Into<String>,
        frame: Rect,
        work_area: Rect,
        scale: f64,
        safe_area_top: f64,
        auxiliary_top_left: Option<Rect>,
        auxiliary_top_right: Option<Rect>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            frame,
            work_area,
            scale: if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            },
            safe_area_top: if safe_area_top.is_finite() {
                safe_area_top.max(0.0)
            } else {
                0.0
            },
            auxiliary_top_left,
            auxiliary_top_right,
        }
    }

    /// Stable screen identifier.
    #[must_use]
    pub const fn id(&self) -> u32 {
        self.id
    }

    /// Display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Full monitor rectangle in top-down logical coordinates.
    #[must_use]
    pub const fn frame(&self) -> Rect {
        self.frame
    }

    /// Usable desktop work area excluding docks/taskbars.
    #[must_use]
    pub const fn work_area(&self) -> Rect {
        self.work_area
    }

    /// Display HiDPI scale factor.
    #[must_use]
    pub const fn scale(&self) -> f64 {
        self.scale
    }

    /// Top safe area inset (`0.0` on non-notched displays).
    #[must_use]
    pub const fn safe_area_top(&self) -> f64 {
        self.safe_area_top
    }

    /// Menu-bar safe region left of the hardware camera housing, if present.
    #[must_use]
    pub const fn auxiliary_top_left(&self) -> Option<Rect> {
        self.auxiliary_top_left
    }

    /// Menu-bar safe region right of the hardware camera housing, if present.
    #[must_use]
    pub const fn auxiliary_top_right(&self) -> Option<Rect> {
        self.auxiliary_top_right
    }

    /// Detects the physical camera notch gap rectangle using the Token Monitor / AppKit validation rules:
    /// - `0 < safe_area_top < frame_height / 4`
    /// - left & right auxiliary regions share top alignment and height within 1pt
    /// - gap width > 0 and lies strictly within `frame`
    #[must_use]
    pub fn detect_notch_gap(&self) -> Option<Rect> {
        let [fl, ft, fr, fb] = self.frame.edges();
        let fh = f64::from(fb - ft);
        if self.safe_area_top <= 0.0 || self.safe_area_top >= fh * 0.25 {
            return None;
        }
        let left = self.auxiliary_top_left?;
        let right = self.auxiliary_top_right?;
        let [_, lt, lr, lb] = left.edges();
        let [rl, rt, _, rb] = right.edges();
        let lh = lb - lt;
        let rh = rb - rt;
        if (lt - rt).abs() > 1.0 || (lh - rh).abs() > 1.0 {
            return None;
        }
        let gap_width = rl - lr;
        if gap_width <= 0.0 || lr < fl || rl > fr {
            return None;
        }
        Rect::from_xywh(lr, ft, gap_width, self.safe_area_top as f32)
    }
}

/// Requested OS backdrop material behind a transparent window surface.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    /// Solid or renderer-painted surface without OS backdrop blur.
    #[default]
    None,
    /// Native vibrancy / translucent material (`NSVisualEffectView` on macOS, Acrylic/Mica on Windows).
    Vibrancy {
        /// Whether to request dark appearance tint.
        dark: bool,
    },
    /// macOS 26+ Liquid Glass material (`NSGlassEffectView`), automatically degrading to `Vibrancy` when unavailable.
    LiquidGlass {
        /// Whether to prefer clear glass optics.
        clear: bool,
    },
}

/// Arbitrary closed logical-coordinate contour used to mask native backdrop materials.
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropMask {
    path: Vec<Point>,
    width: f64,
    height: f64,
    scale: f64,
}

impl BackdropMask {
    /// Creates a new backdrop mask polygon descriptor.
    #[must_use]
    pub fn new(path: Vec<Point>, width: f64, height: f64, scale: f64) -> Self {
        Self {
            path,
            width: width.max(1.0),
            height: height.max(1.0),
            scale: if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            },
        }
    }

    /// Polygon vertices in logical coordinates.
    #[must_use]
    pub fn path(&self) -> &[Point] {
        &self.path
    }

    /// Logical mask width.
    #[must_use]
    pub const fn width(&self) -> f64 {
        self.width
    }

    /// Logical mask height.
    #[must_use]
    pub const fn height(&self) -> f64 {
        self.height
    }

    /// Target backing scale factor.
    #[must_use]
    pub const fn scale(&self) -> f64 {
        self.scale
    }
}

/// Adaptive polling cadence for low-power floating overlay surfaces (matching `docs/notch.md` §3.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollCadence {
    /// Cursor within top 120pt hotzone or spring animating (`16 ms`).
    Active,
    /// Expanded or approaching interaction (`40 ms`).
    Warm,
    /// Idle background standby (`90 ms`).
    Idle,
}

impl PollCadence {
    /// Returns the recommended wake interval duration.
    #[must_use]
    pub const fn interval(self) -> Duration {
        match self {
            Self::Active => Duration::from_millis(16),
            Self::Warm => Duration::from_millis(40),
            Self::Idle => Duration::from_millis(90),
        }
    }
}
