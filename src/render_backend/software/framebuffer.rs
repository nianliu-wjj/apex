use std::collections::TryReserveError;
use std::sync::LazyLock;
use std::thread;

use apex_base::core::{Color, PhysicalSize};
use apex_base::scene::{DamageTracker, PaintItem, Primitive};
use thiserror::Error;

use crate::software::raster;

/// Default native raster width. Each worker is an OS thread, so the cap trades scanline
/// parallelism against per-frame thread creation: measured on a 28-thread i7-14700HX at
/// 1920×1080 with 900 quads, 4 workers cost 0.97 ms and 12 workers 0.50 ms, while still
/// beating 8 workers by only 0.1 ms. Twelve keeps the tail low on wide machines without
/// oversubscribing narrow ones, and `draw_to` still falls back to a single worker for small
/// regions where scoped-thread startup would dominate.
static NATIVE_WORKERS: LazyLock<usize> =
    LazyLock::new(|| thread::available_parallelism().map_or(1, |count| count.get().min(12)));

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

/// 一次像素快照，由 [`Framebuffer::capture`] 产生、[`Framebuffer::restore`] 消费。
#[derive(Debug, Clone, PartialEq)]
pub struct FramebufferSnapshot {
    size: PhysicalSize,
    pixels: Vec<u32>,
    raster_state: Option<(Color, f32)>,
}

impl FramebufferSnapshot {
    /// 快照时的尺寸。
    #[must_use]
    pub const fn size(&self) -> PhysicalSize {
        self.size
    }

    /// 快照时的像素（行主序 `0x00RRGGBB`）。
    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// 快照占用的字节数（供内存预算估算）。
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.pixels.len() * size_of::<u32>()
    }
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
        draw_opaque(&mut self.pixels, size, background, scale, items, None, 1);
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
        self.resize(size)?;
        if size.is_drawable() {
            paint_region(
                &mut self.pixels,
                size,
                background.rgb32(),
                scale,
                items,
                [0, 0, *size.width() as usize, *size.height() as usize],
                workers,
            );
        }
        self.raster_state = Some((background, scale));
        Ok(())
    }

    /// Rasters damaged tiles when the previous opaque frame has the same size, scale and clear color.
    /// The tracker must describe all scene changes since the prior draw of this framebuffer.
    ///
    /// # Errors
    /// 用自绘 Mica/Acrylic/Glass/Smoke 材质填充背景，并叠加场景图元（Fluent-Qt 软件材质回退接线）。
    ///
    /// # Errors
    /// 尺寸或缩放非法时返回 [`FramebufferError`]。
    pub fn draw_with_material_backdrop(
        &mut self,
        size: PhysicalSize,
        material: crate::software::MaterialSurfaceParams,
        scale: f32,
        items: &[PaintItem],
    ) -> Result<(), FramebufferError> {
        let bg_pixels = crate::software::render_material_backdrop(size, material);
        if bg_pixels.is_empty() {
            return Ok(());
        }
        self.size = size;
        self.pixels = bg_pixels;
        self.raster_state = None;
        if !items.is_empty() {
            let mut full = DamageTracker::default();
            full.mark_full();
            draw_opaque(
                &mut self.pixels,
                size,
                Color::rgb(0, 0, 0),
                scale,
                items,
                None,
                1,
            );
        }
        Ok(())
    }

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
            || damage.exceeds_threshold(size, scale, 0.55)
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
            1,
        );
        Ok(())
    }

    /// Draws into an existing native `0x00RRGGBB` buffer without allocating an intermediate framebuffer.
    /// Large, row-independent regions may use multiple threads.
    ///
    /// Pass damage only if it covers every content change since `pixels` was last rendered,
    /// at the same extent, scale, and background. For an older presentation buffer, include all
    /// intervening frames' damage. Unknown contents or changed state require full redraw.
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
        Self::draw_to_with_threads(
            pixels,
            size,
            background,
            scale,
            items,
            damage,
            *NATIVE_WORKERS,
        )
    }

    /// Like [`Self::draw_to`], but pins the number of horizontal stripe workers (clamped to `1..=16`).
    ///
    /// Native presentation uses [`Self::draw_to`]'s automatic worker count; this entry point exists
    /// for measured A/B comparisons and for hosts that already reserve cores for other work. The
    /// pixels are bit-for-bit identical regardless of `threads`.
    ///
    /// # Errors
    /// Returns an error for an invalid scale, extent, or buffer length without touching `pixels`.
    pub fn draw_to_with_threads(
        pixels: &mut [u32],
        size: PhysicalSize,
        background: Color,
        scale: f32,
        items: &[PaintItem],
        damage: Option<&DamageTracker>,
        threads: usize,
    ) -> Result<(), FramebufferError> {
        validate_scale(scale)?;
        let expected = Self::pixel_count(size)?;
        if pixels.len() != expected {
            return Err(FramebufferError::BufferLength {
                actual: pixels.len(),
                expected,
            });
        }
        draw_opaque(
            pixels,
            size,
            background,
            scale,
            items,
            damage,
            threads.clamp(1, 16),
        );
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

    /// 复制当前像素与尺寸成一个独立快照（CPUI `Framebuffer::capture` 对标）。
    ///
    /// 典型用途：离屏效果需要「画完再回滚」——先捕获，再做破坏性绘制，最后用
    /// [`Self::restore`] 还原。快照不共享缓冲区，因此后续绘制不会影响它。
    #[must_use]
    pub fn capture(&self) -> FramebufferSnapshot {
        FramebufferSnapshot {
            size: self.size,
            pixels: self.pixels.clone(),
            raster_state: self.raster_state,
        }
    }

    /// 用快照覆盖当前内容。
    ///
    /// 尺寸不同时会先按快照尺寸调整本帧缓冲（可能重新分配）。返回是否改变了像素。
    /// 快照与当前内容完全一致时返回 `false`，避免无谓的损伤标记。
    pub fn restore(&mut self, snapshot: &FramebufferSnapshot) -> bool {
        if self.size == snapshot.size && self.pixels == snapshot.pixels {
            self.raster_state = snapshot.raster_state;
            return false;
        }
        self.size = snapshot.size;
        self.pixels.clear();
        self.pixels.extend_from_slice(&snapshot.pixels);
        self.raster_state = snapshot.raster_state;
        true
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
    workers: usize,
) {
    if !size.is_drawable() {
        return;
    }
    let mut repaint = |region: [usize; 4]| {
        let [x0, y0, x1, y1] = region;
        // Scoped threads must amortize startup on a substantial repaint.
        let area = (x1 - x0) * (y1 - y0);
        let workers = if workers > 1
            && area >= 512 * 1024
            && y1 - y0 >= workers * 8
            && can_split_bands(items)
        {
            workers
        } else {
            1
        };
        paint_region(
            pixels,
            size,
            background.rgb32(),
            scale,
            items,
            region,
            workers,
        );
    };
    let Some(damage) = damage.filter(|damage| !damage.is_full_redraw()) else {
        repaint([0, 0, *size.width() as usize, *size.height() as usize]);
        return;
    };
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
            repaint([x0, y0, x1, y1]);
        }
    }
}

fn paint_region(
    pixels: &mut [u32],
    size: PhysicalSize,
    background: u32,
    scale: f32,
    items: &[PaintItem],
    [x0, y0, x1, y1]: [usize; 4],
    workers: usize,
) {
    let stride = *size.width() as usize;
    let paint = |pixels: &mut [u32], first_row, start, end| {
        let rows = &mut pixels[(start - first_row) * stride..(end - first_row) * stride];
        // An opaque, unclipped first quad covering the whole band already writes every pixel;
        // skipping the clear avoids one full-window pass for root-filled surfaces.
        let first_opaque = items.first().is_some_and(|item| {
            let Primitive::Quad(quad) = item.draw() else {
                return false;
            };
            if item.clip().is_some() {
                return false;
            }
            if let Some(layer) = item.layer_spec()
                && (layer.opacity() < 1.0
                    || layer.blend() != apex_base::scene::BlendMode::Normal
                    || layer.backdrop_blur() > 0.0)
            {
                return false;
            }
            if quad.radius() > 0.0 || quad.stroke() != 0.0 || quad.feather() != 0.0 {
                return false;
            }
            let apex_base::scene::Fill::Solid(color) = quad.fill() else {
                return false;
            };
            if *color.alpha() != 255 {
                return false;
            }
            let [l, t, r, b] = quad.bounds().edges();
            l * scale <= x0 as f32
                && t * scale <= y0 as f32
                && r * scale >= x1 as f32
                && b * scale >= y1 as f32
        });
        if !first_opaque {
            if x0 == 0 && x1 == stride {
                rows.fill(background);
            } else {
                for row in rows.chunks_exact_mut(stride) {
                    row[x0..x1].fill(background);
                }
            }
        }
        raster::draw(pixels, size, scale, items, [x0, start, x1, end], first_row);
    };
    if workers > 1 {
        let rows_per_band = (y1 - y0).div_ceil(workers);
        let mut bands = pixels[y0 * stride..y1 * stride].chunks_mut(rows_per_band * stride);
        let complete = thread::scope(|scope| {
            let Some(first) = bands.next() else {
                return true;
            };
            let first_end = y0 + first.len() / stride;
            let mut start = first_end;
            for band in bands {
                let end = start + band.len() / stride;
                if thread::Builder::new()
                    .spawn_scoped(scope, move || paint(band, start, start, end))
                    .is_err()
                {
                    return false;
                }
                start = end;
            }
            paint(first, y0, y0, first_end);
            true
        });
        if complete {
            return;
        }
        // Worker creation failed; all started workers have joined before the serial retry.
    }
    paint(pixels, 0, y0, y1);
}
