use apex_core::{Rect, Rgba};

/// Solid or gradient paint; colors are premultiplied in the selected interpolation space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// The same color across the whole rectangle.
    Solid(Rgba),
    /// Interpolates in linear light from the top edge to the bottom.
    Vertical {
        /// Color at the top edge.
        top: Rgba,
        /// Color at the bottom edge.
        bottom: Rgba,
    },
    /// Interpolates in encoded sRGB, as in a CSS gradient with legacy hex color stops.
    VerticalSrgb {
        /// Color at the top edge.
        top: Rgba,
        /// Color at the bottom edge.
        bottom: Rgba,
    },
}

/// A signed-distance rounded rectangle, optionally feathered for a shadow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    bounds: Rect,
    fill: Fill,
    radius: f32,
    feather: f32,
    stroke: f32,
}

impl Quad {
    /// Creates an unrounded, unfeathered rectangle.
    #[must_use]
    pub const fn new(bounds: Rect, fill: Fill) -> Self {
        Self {
            bounds,
            fill,
            radius: 0.0,
            feather: 0.0,
            stroke: 0.0,
        }
    }

    /// Sets the logical corner radius, clamped to half the shorter side.
    /// A negative or non-finite input is treated as zero.
    #[must_use]
    pub fn rounded(mut self, radius: f32) -> Self {
        let [width, height] = self.bounds.size();
        self.radius = if radius.is_finite() {
            radius.clamp(0.0, width.min(height) * 0.5)
        } else {
            0.0
        };
        self
    }

    /// Extends the coverage falloff beyond the edges, for example for a shadow.
    /// A negative or non-finite input is treated as zero.
    #[must_use]
    pub fn feathered(mut self, feather: f32) -> Self {
        self.feather = if feather.is_finite() {
            feather.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Paints a stroke inside the bounds instead of filling the rectangle.
    /// A zero or invalid width restores the fill; the width is capped at half the shorter side.
    #[must_use]
    pub fn stroked(mut self, width: f32) -> Self {
        let [w, h] = self.bounds.size();
        self.stroke = if width.is_finite() {
            width.clamp(0.0, 0.5 * w.min(h))
        } else {
            0.0
        };
        self
    }

    /// Inset stroke width in logical pixels, or zero for a filled rectangle.
    #[must_use]
    pub const fn stroke(self) -> f32 {
        self.stroke
    }

    /// Rectangle before feathering.
    #[must_use]
    pub const fn bounds(self) -> Rect {
        self.bounds
    }

    /// Solid or gradient paint.
    #[must_use]
    pub const fn fill(self) -> Fill {
        self.fill
    }

    /// Corner radius in logical pixels.
    #[must_use]
    pub const fn radius(self) -> f32 {
        self.radius
    }

    /// Outward falloff in logical pixels, excluding pixel antialiasing.
    #[must_use]
    pub const fn feather(self) -> f32 {
        self.feather
    }
}
