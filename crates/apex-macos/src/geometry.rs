//! Pure-function Notch surface geometry and single-topology cubic Bezier contour interpolation.

use apex_canvas::{FillRule, Path, PathPoint, PathVerb, contains_point, flatten_path};
use apex_core::{Point, Rect};
use apex_platform::ScreenInfo;

/// Visual shell mode determined by whether the display has a physical camera cutout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotchMode {
    /// Physical camera notch detected: top concave wings blend seamlessly into the camera housing.
    HardwareNotch,
    /// Non-notched display: degrades cleanly to a floating top capsule without a fake camera hole.
    FloatingCapsule,
}

/// Authored dimension parameters controlling closed, hovered, and open notch states.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchMetrics {
    ear_width: f32,
    open_width: f32,
    open_height: f32,
    hover_extra_width: f32,
    hover_extra_height: f32,
    zoom: f32,
}

impl Default for NotchMetrics {
    fn default() -> Self {
        Self::new(64.0, 520.0, 220.0)
    }
}

impl NotchMetrics {
    /// Creates metrics for closed ear width and expanded panel dimensions in logical points.
    #[must_use]
    pub fn new(ear_width: f32, open_width: f32, open_height: f32) -> Self {
        Self {
            ear_width: ear_width.clamp(0.0, 240.0),
            open_width: open_width.clamp(220.0, 1200.0),
            open_height: open_height.clamp(80.0, 640.0),
            hover_extra_width: 24.0,
            hover_extra_height: 8.0,
            zoom: 1.0,
        }
    }

    /// Sets the UI zoom factor (for example `1.0` or `1.25`).
    #[must_use]
    pub fn with_zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom.clamp(0.5, 2.5);
        self
    }

    /// Ear extension on each side of the camera cutout.
    #[must_use]
    pub const fn ear_width(self) -> f32 {
        self.ear_width
    }

    /// Expanded panel width.
    #[must_use]
    pub const fn open_width(self) -> f32 {
        self.open_width
    }

    /// Expanded panel height.
    #[must_use]
    pub const fn open_height(self) -> f32 {
        self.open_height
    }

    /// Current zoom multiplier.
    #[must_use]
    pub const fn zoom(self) -> f32 {
        self.zoom
    }
}

/// Resolved window and shell rectangles for all three states plus the static anti-resize `canvas`.
#[derive(Debug, Clone, PartialEq)]
pub struct NotchGeometry {
    mode: NotchMode,
    camera_gap: Option<Rect>,
    closed: Rect,
    hovered: Rect,
    open: Rect,
    /// Fixed transparent window canvas = union(open, 12% spring overshoot, 3-sigma shadow reach).
    /// Keeping the native window pinned to `canvas` avoids OS window resize flicker during animation.
    canvas: Rect,
    corner_radius_closed: f32,
    corner_radius_open: f32,
}

impl NotchGeometry {
    /// Shell mode (`HardwareNotch` vs `FloatingCapsule`).
    #[must_use]
    pub const fn mode(&self) -> NotchMode {
        self.mode
    }

    /// Detected physical camera housing rectangle, if present.
    #[must_use]
    pub const fn camera_gap(&self) -> Option<Rect> {
        self.camera_gap
    }

    /// Closed idle shell bounds in screen coordinates.
    #[must_use]
    pub const fn closed(&self) -> Rect {
        self.closed
    }

    /// Hovered preview shell bounds in screen coordinates.
    #[must_use]
    pub const fn hovered(&self) -> Rect {
        self.hovered
    }

    /// Fully expanded panel bounds in screen coordinates.
    #[must_use]
    pub const fn open(&self) -> Rect {
        self.open
    }

    /// Fixed transparent window bounds encompassing spring overshoot and drop-shadow margin.
    #[must_use]
    pub const fn canvas(&self) -> Rect {
        self.canvas
    }

    /// Builds a single-topology Bezier contour for normalized progress `(hover_t, open_t)` in `0.0..=1.0`
    /// (allowing spring overshoot beyond `1.0`), expressed in **canvas-local** logical coordinates.
    #[must_use]
    pub fn contour_at(&self, hover_t: f32, open_t: f32) -> NotchContour {
        let base_rect = lerp_rect(self.closed, self.hovered, hover_t);
        let active_rect = lerp_rect(base_rect, self.open, open_t);
        let [cl, ct, ..] = self.canvas.edges();
        let [l, t, r, b] = active_rect.edges();
        let local_l = l - cl;
        let local_t = t - ct;
        let local_r = r - cl;
        let local_b = b - ct;
        let radius = (self.corner_radius_closed
            + (self.corner_radius_open - self.corner_radius_closed) * open_t)
            .clamp(6.0, 28.0);
        let flare = match self.mode {
            NotchMode::HardwareNotch => (10.0 + 4.0 * open_t).clamp(6.0, 18.0),
            NotchMode::FloatingCapsule => 0.0,
        };
        let fallback_bounds = self.canvas;
        NotchContour::from_shell(
            local_l,
            local_t,
            local_r,
            local_b,
            radius,
            flare,
            fallback_bounds,
        )
    }
}

/// Computes complete [`NotchGeometry`] for `screen` matching `docs/notch.md` §2.3 & §3.6.
#[must_use]
pub fn compute_notch_geometry(screen: &ScreenInfo, metrics: NotchMetrics) -> Option<NotchGeometry> {
    let [fl, ft, fr, _fb] = screen.frame().edges();
    let fw = fr - fl;
    let center_x = fl + fw * 0.5;
    let gap = screen.detect_notch_gap();

    let (mode, closed_w, closed_h, top_y) = if let Some(gap_rect) = gap {
        let [gl, gt, gr, gb] = gap_rect.edges();
        let gw = gr - gl;
        let gh = gb - gt;
        let cw = (gw + metrics.ear_width * 2.0 * metrics.zoom).min(fw - 16.0);
        (NotchMode::HardwareNotch, cw, gh.max(28.0), gt)
    } else {
        let cw = (180.0 + metrics.ear_width * metrics.zoom).min(fw - 16.0);
        (
            NotchMode::FloatingCapsule,
            cw,
            30.0 * metrics.zoom,
            ft + 6.0,
        )
    };

    let hovered_w = (closed_w + metrics.hover_extra_width * metrics.zoom).min(fw - 16.0);
    let hovered_h = closed_h + metrics.hover_extra_height * metrics.zoom;
    let open_w = (metrics.open_width * metrics.zoom)
        .max(hovered_w)
        .min(fw - 16.0);
    let open_h = (metrics.open_height * metrics.zoom).max(hovered_h);

    let closed = Rect::from_xywh(center_x - closed_w * 0.5, top_y, closed_w, closed_h)?;
    let hovered = Rect::from_xywh(center_x - hovered_w * 0.5, top_y, hovered_w, hovered_h)?;
    let open = Rect::from_xywh(center_x - open_w * 0.5, top_y, open_w, open_h)?;

    // Exact shadow + 12% spring overshoot margin formula from Token Monitor `geometry.js:112-118`.
    let reach = 19.5 * 3.0 * metrics.zoom;
    let x_margin = (((open_w - closed_w) * 0.5 * 0.12).max(reach)).ceil() + 2.0;
    let y_margin = (((open_h - closed_h) * 0.12).max(reach + 6.5 * metrics.zoom)).ceil() + 2.0;
    let [ol, oy, or, _] = open.edges();
    let canvas_x = ol - x_margin;
    let canvas_w = (or + x_margin) - canvas_x;
    let canvas_h = open_h + y_margin;
    let canvas = Rect::from_xywh(canvas_x, oy, canvas_w, canvas_h)?;

    Some(NotchGeometry {
        mode,
        camera_gap: gap,
        closed,
        hovered,
        open,
        canvas,
        corner_radius_closed: 10.0 * metrics.zoom,
        corner_radius_open: 22.0 * metrics.zoom,
    })
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let [al, at, ar, ab] = a.edges();
    let [bl, bt, br, bb] = b.edges();
    let l = al + (bl - al) * t;
    let top = at + (bt - at) * t;
    let r = ar + (br - ar) * t;
    let bot = ab + (bb - ab) * t;
    Rect::from_xywh(l, top, (r - l).max(1.0), (bot - top).max(1.0)).unwrap_or(a)
}

/// Single-topology cubic Bezier shell contour shared across Closed, Hovered, and Open states.
#[derive(Debug, Clone, PartialEq)]
pub struct NotchContour {
    verbs: Vec<PathVerb>,
    bounds: Rect,
}

impl NotchContour {
    fn from_shell(
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        radius: f32,
        flare: f32,
        fallback_bounds: Rect,
    ) -> Self {
        let w = (right - left).max(4.0);
        let h = (bottom - top).max(4.0);
        let r = radius.min(w * 0.45).min(h * 0.45);
        let k = 0.552_284_8_f32;
        let rk = r * k;
        let f = flare.min(w * 0.25);

        // Fixed 7-verb single topology so every animation state shares identical command count.
        let mut path = Path::new();
        path.move_to(left - f, top)
            .cubic_to(left - f * 0.3, top, left, top + f * 0.4, left, top + f)
            .line_to(left, bottom - r)
            .cubic_to(
                left,
                bottom - r + rk,
                left + r - rk,
                bottom,
                left + r,
                bottom,
            )
            .line_to(right - r, bottom)
            .cubic_to(
                right - r + rk,
                bottom,
                right,
                bottom - r + rk,
                right,
                bottom - r,
            )
            .line_to(right, top + f)
            .cubic_to(right, top + f * 0.4, right + f * 0.3, top, right + f, top)
            .close();

        let bounds = Rect::from_xywh(left - f, top, w + f * 2.0, h).unwrap_or(fallback_bounds);
        Self {
            verbs: path.verbs().to_vec(),
            bounds,
        }
    }

    /// Underlying fixed-topology [`PathVerb`] list.
    #[must_use]
    pub fn verbs(&self) -> &[PathVerb] {
        &self.verbs
    }

    /// Axis-aligned bounding rectangle of the contour in canvas-local coordinates.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Flattens the contour into polygon vertices for rendering or [`apex_platform::BackdropMask`].
    #[must_use]
    pub fn flatten(&self, tolerance: f32) -> Vec<Point> {
        flatten_path(&self.verbs, tolerance)
            .into_iter()
            .map(|p| Point {
                x: f64::from(p.x),
                y: f64::from(p.y),
            })
            .collect()
    }

    /// Accurate point-in-contour hit test used to toggle window mouse passthrough dynamically.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        let poly = flatten_path(&self.verbs, 0.5);
        contains_point(
            &poly,
            PathPoint::new(point.x as f32, point.y as f32),
            FillRule::NonZero,
        )
    }
}
