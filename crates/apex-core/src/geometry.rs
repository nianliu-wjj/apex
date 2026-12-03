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
