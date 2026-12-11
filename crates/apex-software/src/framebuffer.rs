use std::collections::TryReserveError;

use apex_core::{Color, PhysicalSize};
use apex_scene::{DamageTracker, PaintItem, Primitive};
use thiserror::Error;

use crate::raster;

/// Why a software framebuffer could not be prepared or drawn.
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
    /// The caller's pixel buffer does not match the requested extent.
    #[error("Software framebuffer has {actual} pixels, expected {expected}.")]
    BufferLength {
        /// Length of the caller's pixel buffer.
        actual: usize,
        /// Pixel count required by the extent.
        expected: usize,
    },
}

/// A reusable opaque software framebuffer, stored as row-major `0x00RRGGBB` pixels.
#[derive(Debug, Default)]
pub struct Framebuffer {
    size: PhysicalSize,
    pixels: Vec<u32>,
    raster_state: Option<(Color, f32)>,
}

impl Framebuffer {
    /// Clears to `color` at `size`, reallocating only when necessary.
    ///
    /// # Errors
    /// Returns an error if the resize exceeds the pixel budget or allocation fails.
    pub fn clear(&mut self, size: PhysicalSize, color: Color) -> Result<(), FramebufferError> {
        self.resize(size)?;
        self.pixels.fill(color.rgb32());
        self.raster_state = None;
        Ok(())
    }

    /// Returns the number of pixels in a supported extent, before allocating a buffer.
    ///
    /// # Errors
    /// Returns an error if the extent exceeds the 16,777,216-pixel limit.
    pub fn pixel_count(size: PhysicalSize) -> Result<usize, FramebufferError> {
        const MAX_PIXELS: u64 = 16_777_216;
        let count = u64::from(*size.width()) * u64::from(*size.height());
        if count > MAX_PIXELS {
            return Err(FramebufferError::Extent(size));
        }
        usize::try_from(count).map_err(|_| FramebufferError::Extent(size))
    }

    fn resize(&mut self, size: PhysicalSize) -> Result<(), FramebufferError> {
        let count = Self::pixel_count(size)?;
        if count > self.pixels.len() {
            self.pixels.try_reserve(count - self.pixels.len())?;
        }
        self.pixels.resize(count, 0);
        self.size = size;
        Ok(())
    }

    /// Fills the framebuffer with a deterministic transparency checkerboard (`cpui.render.checker`).
    ///
    /// # Errors
    /// Propagates [`FramebufferError`] if resizing exceeds pixel limits or allocation fails.
    pub fn fill_checkerboard(
        &mut self,
        size: PhysicalSize,
        tile_px: u32,
        light: Color,
        dark: Color,
    ) -> Result<(), FramebufferError> {
        self.clear(size, light)?;
        let tile = tile_px.max(1) as usize;
        let w = *size.width() as usize;
        let h = *size.height() as usize;
        let a = light.rgb32();
        let b = dark.rgb32();
        for y in 0..h {
            let row = y * w;
            let ty = y / tile;
            for x in 0..w {
                self.pixels[row + x] = if (x / tile + ty).is_multiple_of(2) {
                    a
                } else {
                    b
                };
            }
        }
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
        validate_scale(scale)?;
        self.resize(size)?;
        draw_opaque(&mut self.pixels, size, background, scale, items, None);
        self.raster_state = Some((background, scale));
        Ok(())
    }

    /// Clears and draws retained primitives across `threads` horizontal pixel stripes using
    /// scoped OS threads, yielding bit-for-bit identical pixels to [`Self::draw`].
    ///
    /// # Errors
    /// Returns an error if the scale is invalid or the framebuffer cannot be resized.
    pub fn draw_parallel(
        &mut self,
        size: PhysicalSize,
        background: Color,
        scale: f32,
        items: &[PaintItem],
        threads: usize,
    ) -> Result<(), FramebufferError> {
        let workers = threads.clamp(1, 16);
        if workers == 1 || *size.height() < (workers as u32 * 8) || !can_split_bands(items) {
            return self.draw(size, background, scale, items);
        }
        validate_scale(scale)?;
        self.clear(size, background)?;
        if size.is_drawable() {
            let width = *size.width() as usize;
            let height = *size.height() as usize;
            let rows_per_band = height.div_ceil(workers);
            let band_pixels_len = rows_per_band * width;
            std::thread::scope(|scope| {
                for (band_idx, band) in self.pixels.chunks_mut(band_pixels_len).enumerate() {
                    let row_start = band_idx * rows_per_band;
                    let row_end = (row_start + band.len() / width).min(height);
                    scope.spawn(move || {
                        raster::draw(
                            band,
                            size,
                            scale,
                            items,
                            [0, row_start, width, row_end],
                            row_start,
                        );
                    });
                }
            });
        }
        self.raster_state = Some((background, scale));
        Ok(())
    }

    /// Rasters damaged tiles when the previous opaque frame has the same size, scale and clear color.
    /// The tracker must describe all scene changes since the prior draw of this framebuffer.
    ///
    /// # Errors
    /// Returns an error if a full redraw is needed but the scale or framebuffer size is invalid.
    pub fn draw_damage(
        &mut self,
        size: PhysicalSize,
        background: Color,
        scale: f32,
        items: &[PaintItem],
        damage: &DamageTracker,
    ) -> Result<(), FramebufferError> {
        if self.size != size
            || self.raster_state != Some((background, scale))
            || damage.is_full_redraw()
        {
            return self.draw(size, background, scale, items);
        }
        draw_opaque(
            &mut self.pixels,
            size,
            background,
            scale,
            items,
            Some(damage),
        );
        Ok(())
    }

    /// Draws into an existing native `0x00RRGGBB` buffer with no intermediate allocation.
    ///
    /// Pass damage only if `pixels` contains the immediately preceding frame at the same
    /// extent, scale, and background. Otherwise the entire buffer is repainted.
    ///
    /// # Errors
    /// Returns an error for an invalid scale, extent, or buffer length without touching `pixels`.
    pub fn draw_to(
        pixels: &mut [u32],
        size: PhysicalSize,
        background: Color,
        scale: f32,
        items: &[PaintItem],
        damage: Option<&DamageTracker>,
    ) -> Result<(), FramebufferError> {
        validate_scale(scale)?;
        let expected = Self::pixel_count(size)?;
        if pixels.len() != expected {
            return Err(FramebufferError::BufferLength {
                actual: pixels.len(),
                expected,
            });
        }
        draw_opaque(pixels, size, background, scale, items, damage);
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
        validate_scale(scale)?;
        let count = Self::pixel_count(size)?;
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

fn can_split_bands(items: &[PaintItem]) -> bool {
    // Blur reads neighboring rows; callbacks receive the whole frame.
    !items.iter().any(|item| {
        matches!(item.draw(), Primitive::Callback(_))
            || item
                .layer_spec()
                .is_some_and(|spec| spec.backdrop_blur() > 0.0)
    })
}

fn validate_scale(scale: f32) -> Result<(), FramebufferError> {
    if scale <= 0.0 || !scale.is_finite() || !scale.recip().is_finite() {
        return Err(FramebufferError::Scale(scale));
    }
    Ok(())
}

fn draw_opaque(
    pixels: &mut [u32],
    size: PhysicalSize,
    background: Color,
    scale: f32,
    items: &[PaintItem],
    damage: Option<&DamageTracker>,
) {
    if !size.is_drawable() {
        return;
    }
    let Some(damage) = damage.filter(|damage| !damage.is_full_redraw()) else {
        pixels.fill(background.rgb32());
        raster::draw(
            pixels,
            size,
            scale,
            items,
            [0, 0, *size.width() as usize, *size.height() as usize],
            0,
        );
        return;
    };
    let stride = *size.width() as usize;
    let pixel = |edge: f32, round: fn(f32) -> f32, pad: f32, limit: u32| {
        (round(edge * scale) + pad).clamp(0.0, limit as f32) as usize
    };
    for rect in damage.rects() {
        let [l, t, r, b] = rect.edges();
        // A quad can cover pixels outside its logical bounds due to analytic antialiasing.
        let x0 = pixel(l, f32::floor, -1.0, *size.width());
        let y0 = pixel(t, f32::floor, -1.0, *size.height());
        let x1 = pixel(r, f32::ceil, 1.0, *size.width());
        let y1 = pixel(b, f32::ceil, 1.0, *size.height());
        if x0 < x1 && y0 < y1 {
            for y in y0..y1 {
                pixels[y * stride + x0..y * stride + x1].fill(background.rgb32());
            }
            raster::draw(pixels, size, scale, items, [x0, y0, x1, y1], 0);
        }
    }
}
