use std::collections::TryReserveError;

use apex_core::{Color, PhysicalSize};
use apex_scene::PaintItem;
use thiserror::Error;

use crate::raster;

/// Why a software framebuffer could not be resized.
#[derive(Debug, Error)]
pub enum FramebufferError {
    /// The requested extent exceeds the maximum supported number of pixels.
    #[error("Software framebuffer exceeds the 16,777,216-pixel limit: {0:?}.")]
    Extent(PhysicalSize),
    /// The logical-to-physical scale cannot be used for rasterization.
    #[error("Invalid software raster scale: {0}.")]
    Scale(f32),
    /// The allocation failed; the previous framebuffer remains intact.
    #[error("Could not allocate a software framebuffer.")]
    Allocation(#[from] TryReserveError),
}

/// A reusable opaque software framebuffer, stored as row-major `0x00RRGGBB` pixels.
#[derive(Debug, Default)]
pub struct Framebuffer {
    size: PhysicalSize,
    pixels: Vec<u32>,
}

impl Framebuffer {
    /// Clears to `color` at `size`, reallocating only when necessary.
    ///
    /// # Errors
    /// Returns an error if the resize exceeds the pixel budget or allocation fails.
    pub fn clear(&mut self, size: PhysicalSize, color: Color) -> Result<(), FramebufferError> {
        const MAX_PIXELS: u64 = 16_777_216;
        let count = u64::from(*size.width()) * u64::from(*size.height());
        if count > MAX_PIXELS {
            return Err(FramebufferError::Extent(size));
        }
        let count = usize::try_from(count).map_err(|_| FramebufferError::Extent(size))?;
        if count > self.pixels.len() {
            self.pixels.try_reserve(count - self.pixels.len())?;
        }
        self.pixels.resize(count, 0);
        self.pixels.fill(color.rgb32());
        self.size = size;
        Ok(())
    }

    /// Clears and draws retained primitives in painter's order.
    ///
    /// # Errors
    /// Returns an error if the scale is invalid or the framebuffer cannot be resized.
    pub fn draw(
        &mut self,
        size: PhysicalSize,
        background: Color,
        scale: f32,
        items: &[PaintItem],
    ) -> Result<(), FramebufferError> {
        if scale <= 0.0 || !scale.is_finite() || !scale.recip().is_finite() {
            return Err(FramebufferError::Scale(scale));
        }
        self.clear(size, background)?;
        if size.is_drawable() {
            raster::draw(&mut self.pixels, size, scale, items);
        }
        Ok(())
    }

    /// Clears to transparent (`rgba(0, 0, 0, 0)`) and draws retained primitives into premultiplied
    /// RGBA8 bytes (`width * height * 4`), suitable for transparent/notch surfaces and offscreen PNG export.
    ///
    /// # Errors
    /// Returns an error if `scale` is invalid or `size` exceeds the 16,777,216-pixel limit.
    pub fn draw_transparent(
        &mut self,
        size: PhysicalSize,
        scale: f32,
        items: &[PaintItem],
    ) -> Result<Vec<u8>, FramebufferError> {
        if scale <= 0.0 || !scale.is_finite() || !scale.recip().is_finite() {
            return Err(FramebufferError::Scale(scale));
        }
        const MAX_PIXELS: u64 = 16_777_216;
        let count = u64::from(*size.width()) * u64::from(*size.height());
        if count > MAX_PIXELS {
            return Err(FramebufferError::Extent(size));
        }
        let count = usize::try_from(count).map_err(|_| FramebufferError::Extent(size))?;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(count * 4)?;
        rgba.resize(count * 4, 0);
        if size.is_drawable() {
            raster::draw_rgba(&mut rgba, size, scale, items);
        }
        Ok(rgba)
    }

    /// Current physical extent.
    #[must_use]
    pub const fn size(&self) -> PhysicalSize {
        self.size
    }

    /// Current pixels in top-to-bottom row order.
    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
}
