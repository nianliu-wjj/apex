use std::collections::TryReserveError;

use apex_core::{Color, PhysicalSize};
use thiserror::Error;

/// Why a software framebuffer could not be resized.
#[derive(Debug, Error)]
pub enum FramebufferError {
    /// The requested extent exceeds the maximum supported number of pixels.
    #[error("Software framebuffer exceeds the 16,777,216-pixel limit: {0:?}.")]
    Extent(PhysicalSize),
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
        let count = u64::from(size.width) * u64::from(size.height);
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
