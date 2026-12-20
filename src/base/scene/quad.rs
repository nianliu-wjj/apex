use std::sync::Arc;

use crate::core::{Rect, Rgba};

/// Solid or gradient paint; colors are premultiplied in the selected interpolation space.
#[derive(Debug, Clone, PartialEq)]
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
    /// Interpolates any number of ordered stops in encoded sRGB along a CSS angle.
    LinearSrgb(LinearGradient),
}

type EncodedStop = (f32, [f32; 4]);

/// A linear gradient with immutable shared stop data and CSS angle semantics.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    direction: [f32; 2],
    stops: Arc<[EncodedStop]>,
}

impl LinearGradient {
    /// Builds a gradient from an angle in degrees (0 points up, 90 to the right)
    /// and ordered stop fractions, where 0 and 1 are the ends of the gradient line.
    /// Returns `None` for fewer than two stops, descending offsets or non-finite data.
    /// Equal offsets are allowed for hard edges; the last stop owns the exact offset.
    #[must_use]
    pub fn new(angle: f32, stops: impl IntoIterator<Item = (f32, Rgba)>) -> Option<Self> {
        if !angle.is_finite() {
            return None;
        }
        let mut encoded: Vec<EncodedStop> = Vec::new();
        for (offset, color) in stops {
            if !offset.is_finite()
                || encoded.last().is_some_and(|&(previous, _)| {
                    previous > offset || !(offset - previous).is_finite()
                })
            {
                return None;
            }
            encoded.push((offset, color.srgb_premultiplied()));
        }
        if encoded.len() < 2 {
            return None;
        }
        let direction = match angle % 360.0 {
            0.0 => [0.0, -1.0],
            90.0 | -270.0 => [1.0, 0.0],
            180.0 | -180.0 => [0.0, 1.0],
            270.0 | -90.0 => [-1.0, 0.0],
            degrees => {
                let (sin, cos) = degrees.to_radians().sin_cos();
                [sin, -cos]
            }
        };
        Some(Self {
            direction,
            stops: encoded.into(),
        })
    }

    /// Returns ordered `(fraction, encoded sRGB premultiplied RGBA)` pairs.
    #[must_use]
    pub fn stops(&self) -> &[(f32, [f32; 4])] {
        &self.stops
    }

    /// Projection axis for this rectangle: `0.5 + dot(point - center, axis)` is
    /// the gradient fraction. Project the rectangle's extreme corners, not just its diagonal.
    #[must_use]
    pub fn axis(&self, [width, height]: [f32; 2]) -> [f32; 2] {
        let [x, y] = self.direction;
        let length = x.abs() * width + y.abs() * height;
        if length > 0.0 && length.is_finite() {
            [x / length, y / length]
        } else {
            [0.0, 0.0]
        }
    }

    /// Samples in encoded, premultiplied sRGB, extending the first and last stop.
    #[must_use]
    pub fn srgb_at(&self, fraction: f32) -> [f32; 4] {
        let stops = self.stops();
        let next = stops.partition_point(|(offset, _)| *offset <= fraction);
        if next == 0 {
            return stops[0].1;
        }
        let (offset, color) = stops[next - 1];
        let Some(&(after, end)) = stops.get(next) else {
            return color;
        };
        let t = (fraction - offset) / (after - offset);
        std::array::from_fn(|i| color[i] + t * (end[i] - color[i]))
    }
}

/// A signed-distance rounded rectangle, optionally feathered for a shadow.
#[derive(Debug, Clone, PartialEq)]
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
    pub const fn stroke(&self) -> f32 {
        self.stroke
    }

    /// Rectangle before feathering.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Solid or gradient paint.
    #[must_use]
    pub const fn fill(&self) -> &Fill {
        &self.fill
    }

    /// Corner radius in logical pixels.
    #[must_use]
    pub const fn radius(&self) -> f32 {
        self.radius
    }

    /// Outward falloff in logical pixels, excluding pixel antialiasing.
    #[must_use]
    pub const fn feather(&self) -> f32 {
        self.feather
    }
}
