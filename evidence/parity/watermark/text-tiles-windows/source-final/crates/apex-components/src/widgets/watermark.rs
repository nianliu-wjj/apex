//! Retained transparent text watermark tiles shared by native image renderers.

use std::rc::Rc;

use apex_core::{Color, PhysicalSize, Point, Rect, Rgba};
use apex_layout::Size;
use apex_layout::style_helpers::percent;
use apex_scene::{
    BackgroundImageSpec, BackgroundRepeat, BackgroundSize, Bitmap, BitmapFormat, ImageQuad,
    MAX_BACKGROUND_TILES,
};
use apex_text::{MAX_TEXT_BYTES, TextError, TextLineHeight, TextStyle, TextSystem};

use crate::tokens::WATERMARK_TEXT_COLOR;
use crate::{Element, Role, UiConfig};

/// Repeated text watermark with explicit angle and text opacity.
///
/// Defaults follow Naive UI 2.45.3's text tile: 32 by 32 logical pixels, no gaps or
/// offsets, 14-pixel text and line height, weight 400, and grey at 30% opacity.
/// A tile clips its rotated text; use a larger tile and an offset for longer labels.
/// Image, cross, global rotation, fullscreen and CSS font strings are separate APIs.
#[derive(Debug, Clone, PartialEq)]
pub struct WatermarkSpec {
    text: String,
    angle_deg: f32,
    opacity: f32,
    tile_size: [f32; 2],
    gap: [f32; 2],
    offset: [f32; 2],
    font_size: f32,
    line_height: f32,
    font_weight: u16,
    font_family: Option<Rc<str>>,
    color: Color,
}

impl Default for WatermarkSpec {
    fn default() -> Self {
        Self::new("", 0.0, 0.3)
    }
}

impl WatermarkSpec {
    /// Creates a text watermark. Angle is clockwise around the tile's origin.
    ///
    /// The supplied opacity is the text alpha, replacing the default 0.3; it is
    /// not multiplied by 0.3. Non-finite angle/opacity use 0 degrees/0.3.
    #[must_use]
    pub fn new(text: impl Into<String>, angle_deg: f32, opacity: f32) -> Self {
        Self {
            text: text.into(),
            angle_deg: if angle_deg.is_finite() {
                angle_deg % 360.0
            } else {
                0.0
            },
            opacity: if opacity.is_finite() {
                opacity.clamp(0.0, 1.0)
            } else {
                0.3
            },
            tile_size: [32.0; 2],
            gap: [0.0; 2],
            offset: [0.0; 2],
            font_size: 14.0,
            line_height: 14.0,
            font_weight: 400,
            font_family: None,
            color: WATERMARK_TEXT_COLOR,
        }
    }

    /// Sets the logical tile dimensions before adding gaps, each in 1..=4096.
    /// Non-finite dimensions use 32. The tile including gaps must fit a native
    /// bitmap of at most 4096 pixels per axis at the display scale.
    #[must_use]
    pub fn with_tile_size(mut self, size: [f32; 2]) -> Self {
        self.tile_size = size.map(|v| finite(v, 32.0).clamp(1.0, 4096.0));
        self
    }

    /// Extends the canvas horizontally and vertically, in 0..=4096 logical pixels.
    /// Text can enter this added space; clipping uses the entire canvas, matching
    /// Naive's fillText behavior. The entire canvas repeats from the origin.
    #[must_use]
    pub fn with_gap(mut self, gap: [f32; 2]) -> Self {
        self.gap = gap.map(|v| finite(v, 0.0).clamp(0.0, 4096.0));
        self
    }

    /// Moves text before rotation. The first baseline is y offset plus line height.
    /// Non-finite offsets use zero; negative offsets are allowed.
    #[must_use]
    pub fn with_offset(mut self, offset: [f32; 2]) -> Self {
        self.offset = offset.map(|v| finite(v, 0.0));
        self
    }

    /// Sets logical text size in 0.5..=128 pixels; non-finite values use 14.
    /// Line height stays at its independent default of 14 until explicitly set.
    #[must_use]
    pub fn with_font_size(mut self, size: f32) -> Self {
        self.font_size = finite(size, 14.0).clamp(0.5, 128.0);
        self
    }

    /// Sets spacing between baselines in 0..=4096 logical pixels.
    #[must_use]
    pub fn with_line_height(mut self, height: f32) -> Self {
        self.line_height = finite(height, 14.0).clamp(0.0, 4096.0);
        self
    }

    /// Selects the weight used by the existing text shaper, clamped to 1..=1000.
    #[must_use]
    pub fn with_font_weight(mut self, weight: u16) -> Self {
        self.font_weight = weight.clamp(1, 1000);
        self
    }

    /// Selects a family from this UI's font database.
    #[must_use]
    pub fn with_font_family(mut self, family: impl Into<Rc<str>>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Replaces the sRGB text color while preserving the explicit text opacity.
    #[must_use]
    pub const fn with_font_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    fn extent(&self) -> [f32; 2] {
        std::array::from_fn(|i| self.tile_size[i] + self.gap[i])
    }

    pub(crate) fn paint(
        self: &Rc<Self>,
        text: &mut TextSystem,
        cached: &mut Option<Box<CachedTile>>,
        bounds: Rect,
        scale: f64,
    ) -> Result<Vec<ImageQuad>, TextError> {
        if self.text.is_empty() || self.opacity == 0.0 {
            *cached = None;
            return Ok(Vec::new());
        }
        if self.text.len() > MAX_TEXT_BYTES {
            return Err(TextError::TextLength(self.text.len()));
        }
        if !cached.as_ref().is_some_and(|tile| {
            tile.scale_bits == scale.to_bits() && tile.spec.as_ref() == self.as_ref()
        }) {
            let (bitmap, extent) = self.rasterize(text, scale)?;
            *cached = Some(Box::new(CachedTile {
                spec: Rc::clone(self),
                scale_bits: scale.to_bits(),
                bitmap,
                extent,
            }));
        }
        let Some(tile) = cached.as_ref() else {
            return Ok(Vec::new());
        };
        let [width, height] = tile.extent;
        let [bw, bh] = bounds.size().map(f64::from);
        let groups = (bw / f64::from(width)).ceil() * (bh / f64::from(height)).ceil();
        if groups > MAX_BACKGROUND_TILES as f64 {
            return Err(TextError::RasterBudget);
        }
        let grid = BackgroundImageSpec::new()
            .with_size(BackgroundSize::Exact { width, height })
            .with_position(0.0, 0.0)
            .with_repeat(BackgroundRepeat::Repeat);
        let rectangles = grid.compute_tiles(bounds, tile.bitmap.size());
        let [_, _, right, bottom] = bounds.edges();
        // Float stepping can need an extra cell beyond the analytic ceiling.
        if !rectangles.last().is_some_and(|rect| {
            let [_, _, r, b] = rect.edges();
            r >= right && b >= bottom
        }) {
            return Err(TextError::RasterBudget);
        }
        Ok(rectangles
            .into_iter()
            .map(|rect| ImageQuad::new(tile.bitmap.clone(), rect))
            .collect())
    }

    fn rasterize(
        &self,
        text: &mut TextSystem,
        scale: f64,
    ) -> Result<(Bitmap, [f32; 2]), TextError> {
        let dimensions = self.extent().map(|v| (f64::from(v) * scale).floor());
        if dimensions
            .iter()
            .any(|v| !v.is_finite() || !(1.0..=4096.0).contains(v))
        {
            return Err(TextError::RasterBudget);
        }
        let size = PhysicalSize::new(dimensions[0] as u32, dimensions[1] as u32);
        let style = TextStyle::with_all(
            self.font_family.as_deref(),
            self.font_size,
            self.font_weight,
        )
        .with_line_height(TextLineHeight::absolute(self.line_height));
        let mut glyphs = Vec::new();
        // Canvas fillText uses each authored line's baseline, including empty lines.
        for (line_index, line) in self.text.split('\n').enumerate() {
            if line.is_empty() {
                continue;
            }
            let shaped = text.shape(line, style, None)?;
            let top = self.offset[1] + self.line_height * (line_index + 1) as f32
                - shaped.first_baseline().unwrap_or(0.0);
            glyphs.extend(text.paint(
                &shaped,
                Point::new(f64::from(self.offset[0]), f64::from(top)),
                scale,
                Rgba::from(self.color),
            )?);
        }
        let bytes = raster_glyphs(&glyphs, size, scale, self.angle_deg, self.opacity);
        // Repeating a small atlas keeps the original cell period while avoiding the
        // shared background limit for normal 4K/8K viewports. Grouping depends on
        // display scale and spec only, so resize reuses the same immutable image.
        let cells = [*size.width(), *size.height()];
        let repeat = cells.map(|v| (4096 / v).min(16));
        let atlas_size = PhysicalSize::new(cells[0] * repeat[0], cells[1] * repeat[1]);
        let row_bytes = cells[0] as usize * 4;
        let atlas_row_bytes = *atlas_size.width() as usize * 4;
        let mut atlas = vec![0; atlas_row_bytes * *atlas_size.height() as usize];
        for y in 0..*atlas_size.height() as usize {
            let src = (y % cells[1] as usize) * row_bytes;
            for x in 0..repeat[0] as usize {
                let dst = y * atlas_row_bytes + x * row_bytes;
                atlas[dst..dst + row_bytes].copy_from_slice(&bytes[src..src + row_bytes]);
            }
        }
        // Naive sets one CSS background-size value: authored canvas width, with
        // automatic height from the integer Canvas aspect ratio. Flooring at DPI
        // therefore changes the displayed cell height for fractional dimensions.
        let cell_width = f64::from(self.extent()[0]);
        let cell_height = cell_width * f64::from(cells[1]) / f64::from(cells[0]);
        let extent = [
            (cell_width * f64::from(repeat[0])) as f32,
            (cell_height * f64::from(repeat[1])) as f32,
        ];
        Ok((
            Bitmap::new(atlas_size, BitmapFormat::Rgba8Srgb, atlas)?,
            extent,
        ))
    }
}

fn finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

/// Cache belongs to one mounted node and therefore one UI font database.
pub(crate) struct CachedTile {
    spec: Rc<WatermarkSpec>,
    scale_bits: u64,
    bitmap: Bitmap,
    extent: [f32; 2],
}

/// Covers the assigned box with transparent text tiles without becoming an input target.
///
/// Put the view last in a stack to overlay content, or assign an explicit width and
/// height. It fills its parent by default and clips the last row/column.
/// Empty text or zero opacity draws no image. An unchanged mounted tile is retained;
/// changing the spec or display DPI regenerates it through the existing text system.
/// The image uses at most 16 by 16 repeated cells, each physical axis is at most
/// 4096 pixels, and covering more than MAX_BACKGROUND_TILES groups fails with a
/// raster budget error rather than silently leaving part of the box uncovered.
pub fn watermark_view(spec: &WatermarkSpec, config: &UiConfig) -> Element {
    let mut element = Element::column([])
        .with_role(Role::Presentation)
        .clip(true)
        .theme(config.theme());
    element.style.size = Size {
        width: percent(1.0),
        height: percent(1.0),
    };
    element.paint.watermark = Some(Rc::new(spec.clone()));
    element
}

// Sample the existing glyph quads into one transparent tile. Rotation happens here;
// the retained scene still uses ordinary axis-aligned ImageQuad primitives.
fn raster_glyphs(
    glyphs: &[ImageQuad],
    size: PhysicalSize,
    scale: f64,
    angle: f32,
    opacity: f32,
) -> Vec<u8> {
    let width = *size.width() as usize;
    let height = *size.height() as usize;
    let mut bytes = vec![0; width * height * 4];
    let (sin, cos) = f64::from(angle).to_radians().sin_cos();
    for glyph in glyphs {
        let [left, top, right, bottom] = glyph.bounds().edges().map(f64::from);
        let corners = [[left, top], [right, top], [right, bottom], [left, bottom]]
            .map(|[x, y]| [(cos * x - sin * y) * scale, (sin * x + cos * y) * scale]);
        let min_x = corners.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let min_y = corners.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let max_x = corners
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max);
        let max_y = corners
            .iter()
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let x0 = min_x.floor().clamp(0.0, width as f64) as usize;
        let y0 = min_y.floor().clamp(0.0, height as f64) as usize;
        let x1 = max_x.ceil().clamp(0.0, width as f64) as usize;
        let y1 = max_y.ceil().clamp(0.0, height as f64) as usize;
        for y in y0..y1 {
            for x in x0..x1 {
                let mut src = [0.0; 4];
                // Four coverage samples preserve rotated edge coverage.
                for [dx, dy] in [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]] {
                    let px = (x as f64 + dx) / scale;
                    let py = (y as f64 + dy) / scale;
                    let sample = sample_glyph(glyph, cos * px + sin * py, -sin * px + cos * py);
                    for i in 0..4 {
                        src[i] += sample[i] * f64::from(opacity) * 0.25;
                    }
                }
                if src[3] <= 0.0 {
                    continue;
                }
                let at = (y * width + x) * 4;
                let dst_alpha = f64::from(bytes[at + 3]) / 255.0;
                let alpha = src[3] + dst_alpha * (1.0 - src[3]);
                for channel in 0..3 {
                    let dst = f64::from(bytes[at + channel]) / 255.0 * dst_alpha;
                    bytes[at + channel] = ((src[channel] + dst * (1.0 - src[3])) / alpha * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
                bytes[at + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    bytes
}

fn sample_glyph(glyph: &ImageQuad, x: f64, y: f64) -> [f64; 4] {
    let [left, top, right, bottom] = glyph.bounds().edges().map(f64::from);
    if x < left || y < top || x >= right || y >= bottom {
        return [0.0; 4];
    }
    let [sl, st, sr, sb] = glyph.source();
    let sx = (sl + ((x - left) / (right - left) * f64::from(sr - sl)).floor() as u32).min(sr - 1);
    let sy = (st + ((y - top) / (bottom - top) * f64::from(sb - st)).floor() as u32).min(sb - 1);
    let bitmap = glyph.bitmap();
    let tint = glyph.tint();
    let color = tint.color();
    let rgb = [*color.red(), *color.green(), *color.blue()].map(|v| f64::from(v) / 255.0);
    let tint_alpha = f64::from(*tint.alpha()) / 255.0;
    let pixel = (sy * *bitmap.size().width() + sx) as usize;
    match bitmap.format() {
        BitmapFormat::Mask8 => {
            let alpha = f64::from(bitmap.bytes()[pixel]) / 255.0 * tint_alpha;
            [rgb[0] * alpha, rgb[1] * alpha, rgb[2] * alpha, alpha]
        }
        BitmapFormat::Rgba8Srgb => {
            let at = pixel * 4;
            let alpha = f64::from(bitmap.bytes()[at + 3]) / 255.0 * tint_alpha;
            [
                f64::from(bitmap.bytes()[at]) / 255.0 * rgb[0] * alpha,
                f64::from(bitmap.bytes()[at + 1]) / 255.0 * rgb[1] * alpha,
                f64::from(bitmap.bytes()[at + 2]) / 255.0 * rgb[2] * alpha,
                alpha,
            ]
        }
    }
}

#[cfg(test)]
mod tests;
