use apex_macros::{AllArgsConstructor, Getter, Setter};

/// A window or framebuffer extent in physical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Getter, Setter, AllArgsConstructor)]
pub struct PhysicalSize {
    width: u32,
    height: u32,
}

impl PhysicalSize {
    /// Creates a physical pixel extent from `width` and `height`.
    #[must_use]
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Returns whether both axes have a nonzero extent.
    #[must_use]
    pub const fn is_drawable(self) -> bool {
        self.width != 0 && self.height != 0
    }
}

/// A point in logical window coordinates.
#[derive(Debug, Default, Clone, Copy, PartialEq, Getter, Setter, AllArgsConstructor)]
pub struct Point {
    x: f64,
    y: f64,
}

impl Point {
    /// Origin point `(0.0, 0.0)`.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Creates a logical coordinate point `(x, y)`.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Creates a logical point from exact Q24.8 coordinates. Every signed
    /// 32-bit Q24.8 value is represented exactly by this point's `f64` axes.
    #[must_use]
    pub fn from_fixed(x: crate::Fixed, y: crate::Fixed) -> Self {
        Self::new(f64::from(x.to_bits()) / 256.0, f64::from(y.to_bits()) / 256.0)
    }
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

    /// Returns the minimal axis-aligned bounding rectangle enclosing both `self` and `other`.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// Returns the area in square logical pixels.
    #[must_use]
    pub fn area(self) -> f32 {
        (self.right - self.left) * (self.bottom - self.top)
    }
}

/// Exact SDF hit shape for rounded, optionally rotated rectangular surfaces and non-rectangular
/// click-through regions.
#[derive(Debug, Clone, Copy, PartialEq, Getter, Setter)]
pub struct RoundedRectHit {
    bounds: Rect,
    radius: f32,
    rotation_radians: f32,
}

impl RoundedRectHit {
    /// Creates an axis-aligned rounded rectangle hit shape with `radius` clamped to half the shorter side.
    #[must_use]
    pub fn new(bounds: Rect, radius: f32) -> Self {
        let [w, h] = bounds.size();
        let clamped = if radius.is_finite() {
            radius.clamp(0.0, w.min(h) * 0.5)
        } else {
            0.0
        };
        Self {
            bounds,
            radius: clamped,
            rotation_radians: 0.0,
        }
    }

    /// Attaches a clockwise rotation in radians around the rectangle center.
    #[must_use]
    pub fn with_rotation_radians(mut self, radians: f32) -> Self {
        self.rotation_radians = if radians.is_finite() { radians } else { 0.0 };
        self
    }

    /// Evaluates the signed distance from `point` to the rounded (and rotated) shape boundary.
    /// Negative or zero values lie inside the shape; positive values lie outside.
    #[must_use]
    pub fn signed_distance(self, point: Point) -> f32 {
        if !point.x.is_finite() || !point.y.is_finite() {
            return f32::INFINITY;
        }
        let [l, t, r, b] = self.bounds.edges();
        let cx = (l + r) * 0.5;
        let cy = (t + b) * 0.5;
        let half_w = (r - l) * 0.5;
        let half_h = (b - t) * 0.5;
        let dx = point.x as f32 - cx;
        let dy = point.y as f32 - cy;
        // 先将查询点逆向旋转到矩形本地坐标系，再求精确圆角矩形 SDF。
        let (lx, ly) = if self.rotation_radians != 0.0 {
            let (s, c) = (-self.rotation_radians).sin_cos();
            (dx * c - dy * s, dx * s + dy * c)
        } else {
            (dx, dy)
        };
        let qx = lx.abs() - half_w + self.radius;
        let qy = ly.abs() - half_h + self.radius;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - self.radius
    }

    /// Returns whether `point` lies on or inside this rounded shape.
    #[must_use]
    pub fn contains(self, point: Point) -> bool {
        self.signed_distance(point) <= 0.0
    }
}
