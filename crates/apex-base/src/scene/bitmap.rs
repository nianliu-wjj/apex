use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::core::{Color, PhysicalSize, Rect, Rgba};
use thiserror::Error;

use crate::scene::Quad;
use crate::scene::callback::CallbackPrimitive;
use crate::scene::path::PathPrim;
use crate::scene::shadow::ShadowQuad;

/// Pixel encoding of an immutable texture asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitmapFormat {
    /// Four bytes per pixel: sRGB color and straight linear alpha.
    Rgba8Srgb,
    /// One byte per pixel: coverage of the image tint.
    Mask8,
}

impl BitmapFormat {
    /// Number of bytes in one pixel.
    #[must_use]
    pub const fn bytes_per_pixel(self) -> u32 {
        match self {
            Self::Rgba8Srgb => 4,
            Self::Mask8 => 1,
        }
    }
}

/// A bitmap or image region violates the texture storage contract.
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum BitmapError {
    /// Both axes must be nonzero and at most 4096 pixels.
    #[error("Bitmap extent must fit within 1 to 4096 pixels per axis: {0:?}.")]
    Extent(PhysicalSize),
    /// The pixel slice is not densely packed to the declared extent and format.
    #[error("Expected {expected} bitmap bytes, received {actual}.")]
    Length {
        /// Required number of bytes.
        expected: usize,
        /// Supplied number of bytes.
        actual: usize,
    },
    /// A source rectangle is empty or extends outside the bitmap.
    #[error("Bitmap source rectangle is empty or outside the image: {0:?}.")]
    Source([u32; 4]),
}

/// Shared immutable texture pixels. Equality and hashing use allocation identity, not bytes.
#[derive(Clone)]
pub struct Bitmap(Arc<Pixels>);

struct Pixels {
    size: PhysicalSize,
    format: BitmapFormat,
    bytes: Vec<u8>,
}

impl Bitmap {
    /// Creates an immutable asset from densely packed, row-major pixel bytes.
    /// # Errors
    /// Returns an error when the extent is out of bounds or the byte length does not match.
    pub fn new(
        size: PhysicalSize,
        format: BitmapFormat,
        bytes: Vec<u8>,
    ) -> Result<Self, BitmapError> {
        if !size.is_drawable() || *size.width() > 4096 || *size.height() > 4096 {
            return Err(BitmapError::Extent(size));
        }
        let expected = (*size.width() * *size.height() * format.bytes_per_pixel()) as usize;
        if bytes.len() != expected {
            return Err(BitmapError::Length {
                expected,
                actual: bytes.len(),
            });
        }
        Ok(Self(Arc::new(Pixels {
            size,
            format,
            bytes,
        })))
    }

    /// Returns the extent of this asset, in pixels.
    #[must_use]
    pub fn size(&self) -> PhysicalSize {
        self.0.size
    }

    /// Returns the pixel encoding.
    #[must_use]
    pub fn format(&self) -> BitmapFormat {
        self.0.format
    }

    /// Returns the dense, row-major pixel data with no row padding.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0.bytes
    }
}

impl fmt::Debug for Bitmap {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Bitmap")
            .field("size", &self.size())
            .field("format", &self.format())
            .finish_non_exhaustive()
    }
}

impl PartialEq for Bitmap {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Bitmap {}

impl Hash for Bitmap {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}

/// A bitmap or atlas region drawn into a logical rectangle with a straight-alpha tint.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageQuad {
    bitmap: Bitmap,
    source: [u32; 4],
    bounds: Rect,
    tint: Rgba,
}

impl ImageQuad {
    /// Draws the entire asset without altering its color or opacity.
    #[must_use]
    pub fn new(bitmap: Bitmap, bounds: Rect) -> Self {
        let size = bitmap.size();
        Self {
            bitmap,
            source: [0, 0, *size.width(), *size.height()],
            bounds,
            tint: Color::rgb(255, 255, 255).into(),
        }
    }

    /// Selects `[left, top, right, bottom]` texel edges within the asset.
    /// # Errors
    /// Returns an error if the requested region is empty or outside the bitmap.
    pub fn with_source(
        mut self,
        [left, top, right, bottom]: [u32; 4],
    ) -> Result<Self, BitmapError> {
        let size = self.bitmap.size();
        if left >= right || top >= bottom || right > *size.width() || bottom > *size.height() {
            return Err(BitmapError::Source([left, top, right, bottom]));
        }
        self.source = [left, top, right, bottom];
        Ok(self)
    }

    /// Replaces the destination rectangle while keeping the bitmap, source region and tint.
    #[must_use]
    pub const fn with_bounds(mut self, bounds: Rect) -> Self {
        self.bounds = bounds;
        self
    }

    /// Multiplies color and opacity by `tint`. For a mask, the tint is the foreground color.
    #[must_use]
    pub const fn tinted(mut self, tint: Rgba) -> Self {
        self.tint = tint;
        self
    }

    /// The shared asset referenced by this draw.
    #[must_use]
    pub const fn bitmap(&self) -> &Bitmap {
        &self.bitmap
    }

    /// Exclusive source edges in texels.
    #[must_use]
    pub const fn source(&self) -> [u32; 4] {
        self.source
    }

    /// Destination rectangle in logical pixels.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Multiplicative tint, or the foreground color of an alpha mask.
    #[must_use]
    pub const fn tint(&self) -> Rgba {
        self.tint
    }
}

/// One renderable display primitive.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// An analytic rectangle with optional gradient, corner radius and feather.
    Quad(Quad),
    /// An analytic drop shadow carrying offset, spread, blur, and 3-sigma damage bounds.
    Shadow(ShadowQuad),
    /// A sampled subregion of a reusable color image or glyph mask.
    Image(ImageQuad),
    /// An arbitrary closed polygon vector path triangulated for GPU rendering or CPU rasterization.
    Path(PathPrim),
    /// A custom GPU or software render callback executed in exact painter's order.
    Callback(CallbackPrimitive),
}

impl From<Quad> for Primitive {
    fn from(quad: Quad) -> Self {
        Self::Quad(quad)
    }
}

impl From<ShadowQuad> for Primitive {
    fn from(shadow: ShadowQuad) -> Self {
        Self::Shadow(shadow)
    }
}

impl From<ImageQuad> for Primitive {
    fn from(image: ImageQuad) -> Self {
        Self::Image(image)
    }
}

impl From<PathPrim> for Primitive {
    fn from(path: PathPrim) -> Self {
        Self::Path(path)
    }
}

impl From<CallbackPrimitive> for Primitive {
    fn from(callback: CallbackPrimitive) -> Self {
        Self::Callback(callback)
    }
}
