//! Retained transparent text watermark tiles shared by native image renderers.

use std::rc::Rc;

use apex::core::{Color, NodeId, PhysicalSize, Point, Rect, Rgba};
use apex::layout::Size;
use apex::layout::{
    style::Position,
    style_helpers::{length, percent},
};
use apex::scene::{
    BackgroundImageSpec, BackgroundRepeat, BackgroundSize, Bitmap, BitmapFormat, ImageQuad,
    MAX_BACKGROUND_TILES,
};
use apex::text::{MAX_TEXT_BYTES, TextError, TextLineHeight, TextStyle, TextSystem};

use crate::components::tokens::{WATERMARK_DEBUG_COLOR, WATERMARK_TEXT_COLOR};
use crate::components::{Element, Role, UiConfig};

/// Repeated text watermark with explicit angle and text opacity.
///
/// Defaults follow Naive UI 2.45.3's text tile: 32 by 32 logical pixels, no gaps or
/// offsets, 14-pixel text and line height, weight 400, and grey at 30% opacity.
/// A tile clips its rotated text; use a larger tile and an offset for longer labels.
/// Images accept an already decoded Bitmap. Global rotation transforms the entire
/// repeated lattice; fullscreen paints through a visual owned by this Ui root.
/// Complete CSS font shorthand semantics remain a separate contract.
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
    image: Option<Bitmap>,
    image_opacity: f32,
    image_dimensions: [Option<f32>; 2],
    cross: bool,
    text_align: WatermarkTextAlign,
    italic: bool,
    debug: bool,
    global_angle_deg: f32,
    fullscreen: bool,
    z_index: i32,
}

/// Aligns authored lines against the longest measured line, not the tile width.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkTextAlign {
    /// Every line starts at xOffset.
    #[default]
    Left,
    /// Shorter lines receive half their difference from the longest line.
    Center,
    /// Shorter lines receive their full difference from the longest line.
    Right,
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
            image: None,
            image_opacity: 1.0,
            image_dimensions: [None; 2],
            cross: false,
            text_align: WatermarkTextAlign::Left,
            italic: false,
            debug: false,
            global_angle_deg: 0.0,
            fullscreen: false,
            z_index: 10,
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

    /// Gives an already decoded image priority over text. Decode through apex-assets
    /// before mounting; network loading, CORS and browser Image lifecycle stay outside
    /// this retained component. Passing None restores the authored text.
    #[must_use]
    pub fn with_image(mut self, image: Option<Bitmap>) -> Self {
        self.image = image;
        self
    }

    /// Applies image alpha independently of text alpha; the default is 1.
    #[must_use]
    pub fn with_image_opacity(mut self, opacity: f32) -> Self {
        self.image_opacity = finite(opacity, 1.0).clamp(0.0, 1.0);
        self
    }

    /// Sets optional logical image dimensions. One dimension preserves intrinsic
    /// aspect ratio; neither uses decoded pixel dimensions as intrinsic logical size.
    /// Zero acts as unset. Negative/nonfinite dimensions return RasterBudget at paint;
    /// negative Canvas drawImage extents are not implemented by this API.
    #[must_use]
    pub const fn with_image_dimensions(mut self, width: Option<f32>, height: Option<f32>) -> Self {
        self.image_dimensions = [width, height];
        self
    }

    /// Adds the same tile as a top background layer shifted by width/2,height/2.
    /// Gaps do not contribute to that shift. Both layers keep the existing shared
    /// image-command budget and fail instead of silently truncating coverage.
    #[must_use]
    pub const fn with_cross(mut self, cross: bool) -> Self {
        self.cross = cross;
        self
    }

    /// Aligns authored lines within their longest measured line.
    #[must_use]
    pub const fn with_text_align(mut self, alignment: WatermarkTextAlign) -> Self {
        self.text_align = alignment;
        self
    }

    /// Requests the existing shaper's italic face/synthesis. Normal and italic are
    /// supported; arbitrary CSS oblique angles and variant/stretch are not implied.
    #[must_use]
    pub const fn with_italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// Draws the nominal mark's grey outline before local rotation and a green
    /// outline after rotation for nonempty text. Both have one physical pixel
    /// stroke width and independent full opacity. Empty text performs the actual
    /// rotated clearRect; a nonzero angle can leave part of the grey outline.
    #[must_use]
    pub const fn with_debug(mut self, debug: bool) -> Self {
        self.debug = debug;
        self
    }

    /// Rotates the repeated lattice clockwise around its container's top-left.
    /// Local rotation remains inside each source tile. Nonfinite angles use zero.
    /// A finite nonzero multiple of 360 still selects the global CSS branch.
    #[must_use]
    pub fn with_global_rotate(mut self, angle: f32) -> Self {
        self.global_angle_deg = finite(angle, 0.0);
        self
    }

    /// Paints over the actual drawable client viewport through a Ui-owned visual.
    /// This selects a fixed watermark, not an operating-system fullscreen window.
    #[must_use]
    pub const fn with_fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// Sets the actual non-inherited Scene layer of every watermark image.
    /// The default is 10, matching Naive's default zIndex.
    #[must_use]
    pub const fn with_z_index(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }

    pub(crate) const fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub(crate) const fn has_global_rotate(&self) -> bool {
        self.global_angle_deg != 0.0
    }

    pub(crate) const fn z_index(&self) -> i32 {
        self.z_index
    }

    fn image_extent(&self, image: &Bitmap) -> Result<[f32; 2], TextError> {
        let [width, height] = self
            .image_dimensions
            .map(|value| value.filter(|v| *v != 0.0));
        if [width, height]
            .into_iter()
            .flatten()
            .any(|v| !v.is_finite() || v <= 0.0)
        {
            return Err(TextError::RasterBudget);
        }
        let intrinsic = image.size();
        let iw = *intrinsic.width() as f32;
        let ih = *intrinsic.height() as f32;
        let extent = [
            width.unwrap_or_else(|| height.map_or(iw, |height| iw * height / ih)),
            height.unwrap_or_else(|| width.map_or(ih, |width| ih * width / iw)),
        ];
        if extent.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(TextError::RasterBudget);
        }
        Ok(extent)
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
        let clear = if self.image.is_some() {
            self.image_opacity == 0.0 && !self.debug
        } else if self.text.is_empty() {
            !self.debug || self.angle_deg == 0.0
        } else {
            self.opacity == 0.0 && !self.debug
        };
        if clear {
            *cached = None;
            return Ok(Vec::new());
        }
        if self.image.is_none() && self.text.len() > MAX_TEXT_BYTES {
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
                global: None,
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
        let mut draws: Vec<_> = rectangles
            .into_iter()
            .map(|rect| ImageQuad::new(tile.bitmap.clone(), rect))
            .collect();
        if self.cross {
            let rectangles = cross_rectangles(
                bounds,
                tile.extent,
                self.tile_size.map(|value| value * 0.5),
                MAX_BACKGROUND_TILES - draws.len(),
            )?;
            draws.extend(
                rectangles
                    .into_iter()
                    .map(|rect| ImageQuad::new(tile.bitmap.clone(), rect)),
            );
        }
        Ok(draws)
    }

    pub(crate) fn paint_at(
        self: &Rc<Self>,
        text: &mut TextSystem,
        cached: &mut Option<Box<CachedTile>>,
        bounds: Rect,
        viewport: Rect,
        scale: f64,
    ) -> Result<Vec<ImageQuad>, TextError> {
        if self.global_angle_deg == 0.0 {
            return self.paint(text, cached, bounds, scale);
        }
        // Reuse the existing independently rasterized cell and its bounded atlas.
        // A tiny seed box ensures the old repeat budget is not confused with the
        // new output-image budget. No Naive PNG is read to produce these images.
        let seed = Rect::from_xywh(0.0, 0.0, 1.0, 1.0).ok_or(TextError::RasterBudget)?;
        if self.paint(text, cached, seed, scale)?.is_empty() {
            return Ok(Vec::new());
        }
        let Some(tile) = cached.as_mut() else {
            return Ok(Vec::new());
        };
        if let Some(global) = &tile.global
            && global.bounds == bounds
            && global.viewport == viewport
        {
            return Ok(global.images.clone());
        }
        let images = raster_global(self, tile, bounds, viewport, scale)?;
        tile.global = Some(Box::new(CachedGlobal {
            bounds,
            viewport,
            images: images.clone(),
        }));
        Ok(images)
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
        let glyphs = if let Some(image) = &self.image {
            let [width, height] = self.image_extent(image)?;
            let bounds = Rect::from_xywh(self.offset[0], self.offset[1], width, height)
                .ok_or(TextError::RasterBudget)?;
            vec![ImageQuad::new(image.clone(), bounds)]
        } else if self.opacity == 0.0 {
            Vec::new()
        } else {
            let style = TextStyle::with_all(
                self.font_family.as_deref(),
                self.font_size,
                self.font_weight,
            )
            .with_line_height(TextLineHeight::absolute(self.line_height))
            .with_italic(self.italic);
            let mut glyphs = Vec::new();
            // Canvas fillText uses each authored line's baseline, including empty lines.
            if self.text_align == WatermarkTextAlign::Left {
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
            } else {
                let mut lines = Vec::new();
                let mut longest: f32 = 0.0;
                for (line_index, line) in self.text.split('\n').enumerate() {
                    if line.is_empty() {
                        continue;
                    }
                    let shaped = text.shape(line, style, None)?;
                    longest = longest.max(shaped.advance_width());
                    lines.push((line_index, shaped));
                }
                for (line_index, shaped) in lines {
                    let difference = longest - shaped.advance_width();
                    let align_offset = if self.text_align == WatermarkTextAlign::Center {
                        difference * 0.5
                    } else {
                        difference
                    };
                    let top = self.offset[1] + self.line_height * (line_index + 1) as f32
                        - shaped.first_baseline().unwrap_or(0.0);
                    glyphs.extend(text.paint(
                        &shaped,
                        Point::new(f64::from(self.offset[0] + align_offset), f64::from(top)),
                        scale,
                        Rgba::from(self.color),
                    )?);
                }
            }
            glyphs
        };
        let opacity = if self.image.is_some() {
            self.image_opacity
        } else {
            self.opacity
        };
        let bytes = if self.debug {
            let mut bytes = vec![0; *size.width() as usize * *size.height() as usize * 4];
            raster_debug_stroke(
                &mut bytes,
                size,
                self.tile_size,
                scale,
                0.0,
                WATERMARK_TEXT_COLOR,
            );
            if self.image.is_none() && !self.text.is_empty() {
                raster_debug_stroke(
                    &mut bytes,
                    size,
                    self.tile_size,
                    scale,
                    self.angle_deg,
                    WATERMARK_DEBUG_COLOR,
                );
            }
            if self.image.is_none() && self.text.is_empty() {
                raster_debug_clear(&mut bytes, size, self.angle_deg);
            }
            raster_glyphs_into(&glyphs, size, scale, self.angle_deg, opacity, &mut bytes);
            bytes
        } else {
            raster_glyphs(&glyphs, size, scale, self.angle_deg, opacity)
        };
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

fn cross_rectangles(
    bounds: Rect,
    extent: [f32; 2],
    phase: [f32; 2],
    budget: usize,
) -> Result<Vec<Rect>, TextError> {
    let [left, top, right, bottom] = bounds.edges();
    let [width, height] = extent;
    let phase = [phase[0].rem_euclid(width), phase[1].rem_euclid(height)];
    let start_x = left + phase[0] - if phase[0] > 0.0 { width } else { 0.0 };
    let start_y = top + phase[1] - if phase[1] > 0.0 { height } else { 0.0 };
    let count = ((right - start_x) / width).ceil() * ((bottom - start_y) / height).ceil();
    if !count.is_finite() || count > budget as f32 {
        return Err(TextError::RasterBudget);
    }
    let mut rectangles = Vec::new();
    let mut y = start_y;
    while y < bottom {
        let mut x = start_x;
        while x < right {
            if rectangles.len() == budget {
                return Err(TextError::RasterBudget);
            }
            let rect = Rect::from_xywh(x, y, width, height).ok_or(TextError::RasterBudget)?;
            rectangles.push(rect);
            if x + width <= x {
                return Err(TextError::RasterBudget);
            }
            x += width;
        }
        if y + height <= y {
            return Err(TextError::RasterBudget);
        }
        y += height;
    }
    if !rectangles
        .first()
        .is_some_and(|rect| rect.edges()[0] <= left && rect.edges()[1] <= top)
        || !rectangles
            .last()
            .is_some_and(|rect| rect.edges()[2] >= right && rect.edges()[3] >= bottom)
    {
        return Err(TextError::RasterBudget);
    }
    Ok(rectangles)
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
    global: Option<Box<CachedGlobal>>,
}

struct CachedGlobal {
    bounds: Rect,
    viewport: Rect,
    images: Vec<ImageQuad>,
}

/// A root child distinct from every managed logical/layout node.
pub(crate) struct WatermarkPortal {
    pub(crate) id: NodeId,
    pub(crate) ink: Vec<NodeId>,
}

/// Maximum retained global output: 16 megapixels / 64 MiB of RGBA bytes.
/// A larger target returns RasterBudget before allocating output images.
const MAX_GLOBAL_PIXELS: u64 = 16_777_216;

fn raster_global(
    spec: &WatermarkSpec,
    tile: &CachedTile,
    bounds: Rect,
    viewport: Rect,
    scale: f64,
) -> Result<Vec<ImageQuad>, TextError> {
    let [width, height] = bounds.size().map(|value| (f64::from(value) * scale).ceil());
    if !scale.is_finite()
        || scale <= 0.0
        || [width, height]
            .iter()
            .any(|v| !v.is_finite() || *v < 1.0 || *v > u32::MAX as f64)
        || width * height > MAX_GLOBAL_PIXELS as f64
    {
        return Err(TextError::RasterBudget);
    }
    let width = width as u32;
    let height = height as u32;
    let commands = u64::from(width.div_ceil(4096)) * u64::from(height.div_ceil(4096));
    if commands > MAX_BACKGROUND_TILES as u64 {
        return Err(TextError::RasterBudget);
    }
    let [left, top, ..] = bounds.edges();
    let half_side = 1.42 * f64::from(viewport.size()[0].max(viewport.size()[1]));
    let (sin, cos) = f64::from(spec.global_angle_deg).to_radians().sin_cos();
    let mut images = Vec::new();
    for y0 in (0..height).step_by(4096) {
        for x0 in (0..width).step_by(4096) {
            let w = (width - x0).min(4096);
            let h = (height - y0).min(4096);
            let mut bytes = vec![0; w as usize * h as usize * 4];
            for y in 0..h {
                for x in 0..w {
                    let mut rgba = [0.0; 4];
                    for [dx, dy] in [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]] {
                        let qx = (f64::from(x0 + x) + dx) / scale;
                        let qy = (f64::from(y0 + y) + dy) / scale;
                        let u = cos * qx + sin * qy;
                        let v = -sin * qx + cos * qy;
                        // CSS origin is the finite square's center, followed by
                        // translate(-50%,-50%). q = R(g) * (p - c).
                        // Background position c cancels here, not in local angle.
                        if u < -half_side || v < -half_side || u >= half_side || v >= half_side {
                            continue;
                        }
                        let mut sample = sample_lattice(tile, u, v);
                        if spec.cross {
                            let upper = sample_lattice(
                                tile,
                                u - f64::from(spec.tile_size[0]) * 0.5,
                                v - f64::from(spec.tile_size[1]) * 0.5,
                            );
                            for channel in 0..4 {
                                sample[channel] =
                                    upper[channel] + sample[channel] * (1.0 - upper[3]);
                            }
                        }
                        for channel in 0..4 {
                            rgba[channel] += sample[channel] * 0.25;
                        }
                    }
                    let at = (y as usize * w as usize + x as usize) * 4;
                    if rgba[3] > 0.0 {
                        for channel in 0..3 {
                            bytes[at + channel] =
                                (rgba[channel] / rgba[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                        }
                        bytes[at + 3] = (rgba[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
            let image_bounds = Rect::from_xywh(
                left + (f64::from(x0) / scale) as f32,
                top + (f64::from(y0) / scale) as f32,
                (f64::from(w) / scale) as f32,
                (f64::from(h) / scale) as f32,
            )
            .ok_or(TextError::RasterBudget)?;
            let bitmap = Bitmap::new(PhysicalSize::new(w, h), BitmapFormat::Rgba8Srgb, bytes)?;
            images.push(ImageQuad::new(bitmap, image_bounds));
        }
    }
    Ok(images)
}

/// Periodic bilinear sampling in premultiplied sRGB avoids colors from zero-alpha
/// pixels bleeding into the lattice. Both native backends consume the resulting
/// ordinary ImageQuad. This is not a claim of CSS/Skia resampling equivalence.
fn sample_lattice(tile: &CachedTile, x: f64, y: f64) -> [f64; 4] {
    let width = *tile.bitmap.size().width() as i64;
    let height = *tile.bitmap.size().height() as i64;
    let sx =
        x.rem_euclid(f64::from(tile.extent[0])) / f64::from(tile.extent[0]) * width as f64 - 0.5;
    let sy =
        y.rem_euclid(f64::from(tile.extent[1])) / f64::from(tile.extent[1]) * height as f64 - 0.5;
    let ix = sx.floor() as i64;
    let iy = sy.floor() as i64;
    let fx = sx - sx.floor();
    let fy = sy - sy.floor();
    let mut rgba = [0.0; 4];
    for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
        for (dy, wy) in [(0, 1.0 - fy), (1, fy)] {
            let px = (ix + dx).rem_euclid(width) as usize;
            let py = (iy + dy).rem_euclid(height) as usize;
            let at = (py * width as usize + px) * 4;
            let alpha = f64::from(tile.bitmap.bytes()[at + 3]) / 255.0;
            for (channel, value) in rgba.iter_mut().enumerate().take(3) {
                *value += f64::from(tile.bitmap.bytes()[at + channel]) / 255.0 * alpha * wx * wy;
            }
            rgba[3] += alpha * wx * wy;
        }
    }
    rgba
}

/// Covers the assigned box with transparent text tiles without becoming an input target.
///
/// Put the view last in a stack to overlay content, or assign an explicit width and
/// height. It fills its parent by default and clips the last row/column.
/// Empty text or zero opacity draws no image with debug disabled. An unchanged mounted tile is retained;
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
    if spec.fullscreen {
        element.style.position = Position::Absolute;
        element.style.inset.left = length(0.0);
        element.style.inset.top = length(0.0);
    }
    element.paint.watermark = Some(Rc::new(spec.clone()));
    element
}

/// Normal local default-slot container. Content determines intrinsic height; the
/// absolutely positioned watermark fills it and preserves descendant input.
/// Fullscreen without global rotation discards content before mount, matching
/// Naive. Fullscreen with global rotation mounts a real viewport-fixed container;
/// its slot remains keyboard focusable and inherits pointer-events:none.
pub fn watermark_view_with_content(
    spec: &WatermarkSpec,
    config: &UiConfig,
    content: Element,
) -> Element {
    if spec.fullscreen && spec.global_angle_deg == 0.0 {
        return watermark_view(spec, config);
    }
    let mut mark = watermark_view(spec, config);
    mark.style.position = Position::Absolute;
    mark.style.inset.left = length(0.0);
    mark.style.inset.top = length(0.0);
    if spec.fullscreen {
        // The leaf is local to the real fixed container; its z-index is auto in Naive.
        mark.paint.watermark = Some(Rc::new(spec.clone().with_fullscreen(false).with_z_index(0)));
        let mut container = Element::stack([content, mark])
            .clip(true)
            .theme(config.theme());
        container.style.position = Position::Fixed;
        container.style.inset.left = length(0.0);
        container.style.inset.top = length(0.0);
        container.style.size = Size {
            width: percent(1.0),
            height: percent(1.0),
        };
        container.paint.fixed_watermark_container = Some(spec.z_index);
        return container;
    }
    let mut container = Element::stack([content, mark])
        .clip(spec.global_angle_deg != 0.0)
        .theme(config.theme());
    container.style.position = Position::Relative;
    container
}

/// Sample the existing glyph quads into one transparent tile. Rotation happens here;
/// the retained scene still uses ordinary axis-aligned ImageQuad primitives.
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
    raster_glyphs_into(glyphs, size, scale, angle, opacity, &mut bytes);
    bytes
}

/// Shared only inside Watermark: preserve per-glyph source-over ordering while debug
/// outlines already occupy the cell. The ordinary non-debug caller starts at zero.
fn raster_glyphs_into(
    glyphs: &[ImageQuad],
    size: PhysicalSize,
    scale: f64,
    angle: f32,
    opacity: f32,
    bytes: &mut [u8],
) {
    let width = *size.width() as usize;
    let height = *size.height() as usize;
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
}

/// A Canvas strokeRect is the outer rectangle minus its inner rectangle, with
/// miter corners. Its default width is one physical pixel even at nonunit DPI.
/// One coverage test for the whole ring prevents separately painted edges from
/// increasing corner alpha. Debug uses the existing four coverage sample positions.
fn raster_debug_stroke(
    bytes: &mut [u8],
    size: PhysicalSize,
    mark: [f32; 2],
    scale: f64,
    angle: f32,
    color: Color,
) {
    let [mark_width, mark_height] = mark.map(|value| f64::from(value) * scale);
    let width = *size.width() as usize;
    let height = *size.height() as usize;
    let (sin, cos) = f64::from(angle).to_radians().sin_cos();
    let corners = [
        [-0.5, -0.5],
        [mark_width + 0.5, -0.5],
        [mark_width + 0.5, mark_height + 0.5],
        [-0.5, mark_height + 0.5],
    ]
    .map(|[x, y]| [cos * x - sin * y, sin * x + cos * y]);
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
    let rgba = Rgba::from(color);
    let color = rgba.color();
    let rgb = [*color.red(), *color.green(), *color.blue()].map(|v| f64::from(v) / 255.0);
    for y in y0..y1 {
        for x in x0..x1 {
            let mut coverage = 0.0;
            for [dx, dy] in [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]] {
                let px = x as f64 + dx;
                let py = y as f64 + dy;
                let local_x = cos * px + sin * py;
                let local_y = -sin * px + cos * py;
                let outer = local_x >= -0.5
                    && local_y >= -0.5
                    && local_x < mark_width + 0.5
                    && local_y < mark_height + 0.5;
                let inner = local_x >= 0.5
                    && local_y >= 0.5
                    && local_x < mark_width - 0.5
                    && local_y < mark_height - 0.5;
                if outer && !inner {
                    coverage += 0.25;
                }
            }
            if coverage == 0.0 {
                continue;
            }
            let at = (y * width + x) * 4;
            let dst_alpha = f64::from(bytes[at + 3]) / 255.0;
            let alpha = coverage + dst_alpha * (1.0 - coverage);
            for channel in 0..3 {
                let dst = f64::from(bytes[at + channel]) / 255.0 * dst_alpha;
                bytes[at + channel] = ((rgb[channel] * coverage + dst * (1.0 - coverage)) / alpha
                    * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            bytes[at + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Naive calls clearRect after ctx.rotate. This is a transformed clear operation,
/// not a reset of the whole buffer: grey outside that rectangle remains visible.
/// Coverage follows Watermark's own four-sample rasterizer; Canvas pixel equality
/// requires an independent real-browser reference, especially at clear edges.
fn raster_debug_clear(bytes: &mut [u8], size: PhysicalSize, angle: f32) {
    let width = *size.width() as usize;
    let height = *size.height() as usize;
    let (sin, cos) = f64::from(angle).to_radians().sin_cos();
    for y in 0..height {
        for x in 0..width {
            let at = (y * width + x) * 4;
            if bytes[at + 3] == 0 {
                continue;
            }
            let mut coverage = 0.0;
            for [dx, dy] in [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]] {
                let px = x as f64 + dx;
                let py = y as f64 + dy;
                let local_x = cos * px + sin * py;
                let local_y = -sin * px + cos * py;
                if local_x >= 0.0
                    && local_y >= 0.0
                    && local_x < width as f64
                    && local_y < height as f64
                {
                    coverage += 0.25;
                }
            }
            let alpha = (f64::from(bytes[at + 3]) * (1.0 - coverage)).round() as u8;
            if alpha == 0 {
                bytes[at..at + 4].fill(0);
            } else {
                bytes[at + 3] = alpha;
            }
        }
    }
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
