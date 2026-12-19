//! Progressive blur backdrop halo geometry behind the expanded Notch panel.

use apex_base::core::Rect;

/// Geometry and feathered alpha stops for the click-through progressive blur window.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressiveBlurGeometry {
    window_rect: Rect,
    blur_radius: f32,
    feather_stops: [(f32, f32); 4],
}

impl ProgressiveBlurGeometry {
    /// Window bounds for the secondary click-through blur surface.
    #[must_use]
    pub const fn window_rect(&self) -> Rect {
        self.window_rect
    }

    /// Active blur radius in logical points.
    #[must_use]
    pub const fn blur_radius(&self) -> f32 {
        self.blur_radius
    }

    /// Four `(position, alpha)` feather stops matching the camera-cover progressive fade.
    #[must_use]
    pub const fn feather_stops(&self) -> [(f32, f32); 4] {
        self.feather_stops
    }
}

/// Computes progressive blur bounds and alpha stops for expansion progress `open_t` (`0.0..=1.0`).
#[must_use]
pub fn compute_progressive_blur(
    open_rect: Rect,
    open_t: f32,
    zoom: f32,
) -> Option<ProgressiveBlurGeometry> {
    let t = open_t.clamp(0.0, 1.0);
    let [l, top, r, b] = open_rect.edges();
    let halo = (36.0 * zoom).max(16.0);
    let window_rect = Rect::from_xywh(l - halo, top, (r - l) + halo * 2.0, (b - top) + halo)?;
    let feather_stops = [
        (0.0, 1.0 * t),
        (0.35, 0.85 * t),
        (0.75, 0.35 * t),
        (1.0, 0.0),
    ];
    Some(ProgressiveBlurGeometry {
        window_rect,
        blur_radius: 24.0 * t * zoom,
        feather_stops,
    })
}
