/// A window or framebuffer extent in physical pixels.
///
/// Zero-invariant POD exemption: zero dimensions represent a non-drawable surface.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalSize {
    /// Horizontal extent in pixels.
    pub width: u32,
    /// Vertical extent in pixels.
    pub height: u32,
}

impl PhysicalSize {
    /// Returns whether both axes have a nonzero extent.
    #[must_use]
    pub const fn is_drawable(self) -> bool {
        self.width != 0 && self.height != 0
    }
}

/// A point in logical window coordinates.
///
/// Zero-invariant POD exemption: components are independent geometry values.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Point {
    /// Horizontal coordinate, increasing to the right.
    pub x: f64,
    /// Vertical coordinate, increasing downwards.
    pub y: f64,
}
/// A finite axis-aligned rectangle in logical pixels with strictly positive area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Rect {
    /// Builds a rectangle from its origin and size, rejecting non-finite or empty endpoints.
    #[must_use]
    pub fn from_xywh(x: f32, y: f32, width: f32, height: f32) -> Option<Self> {
        Self::from_edges(x, y, x + width, y + height)
    }

    /// Builds a rectangle from its edges. Returns `None` for non-finite or empty bounds.
    #[must_use]
    pub fn from_edges(left: f32, top: f32, right: f32, bottom: f32) -> Option<Self> {
        let width = right - left;
        let height = bottom - top;
        (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0).then_some(Self {
            left,
            top,
            right,
            bottom,
        })
    }

    /// Returns `[left, top, right, bottom]` in logical pixels.
    #[must_use]
    pub const fn edges(self) -> [f32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }

    /// Returns `[width, height]` in logical pixels.
    #[must_use]
    pub fn size(self) -> [f32; 2] {
        [self.right - self.left, self.bottom - self.top]
    }

    /// Tests membership, including the top and left edges but excluding bottom and right.
    #[must_use]
    pub fn contains(self, point: Point) -> bool {
        point.x >= f64::from(self.left)
            && point.x < f64::from(self.right)
            && point.y >= f64::from(self.top)
            && point.y < f64::from(self.bottom)
    }

    /// Returns the visible intersection, if it has positive area.
    #[must_use]
    pub fn intersect(self, other: Self) -> Option<Self> {
        Self::from_edges(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        )
    }
}
