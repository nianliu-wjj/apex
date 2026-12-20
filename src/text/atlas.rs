//! Multi-page glyph atlas supporting both Mask8 grayscale (with optional 4-phase horizontal
//! subpixel positioning) and dedicated Rgba8Srgb color glyph (COLR/CBDT emoji) pages.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::num::NonZeroUsize;

use apex::core::{Color, PhysicalSize, Point, Rect, Rgba};
use apex::scene::{Bitmap, BitmapFormat, ImageQuad};
use lru::LruCache;
use parley::PositionedLayoutItem;
use swash::FontRef;
use swash::scale::image::{Content, Image};
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Angle, Transform, Vector};

use crate::text::kinsoku::AtlasDirtyRect;
use crate::text::{ShapedText, TextCacheStats, TextError};

const EDGE: u32 = 512;
const PAGE_LIMIT: NonZeroUsize = NonZeroUsize::MIN.saturating_add(31);
const BLANK_LIMIT: NonZeroUsize = NonZeroUsize::MIN.saturating_add(1023);
const MAX_DIRTY_RECTS: usize = 1024;

#[derive(Clone, PartialEq, Eq, Hash)]
struct GlyphKey {
    face: [u64; 2],
    size: u32,
    coords: std::sync::Arc<[i16]>,
    bold: bool,
    skew: i8,
    /// 水平 1/4 像素相位（0..=3，对应 0.0 / 0.25 / 0.5 / 0.75 px）。
    subpixel_x: u8,
    id: u16,
}

#[derive(Clone, Copy)]
struct Region {
    source: [u32; 4],
    offset: [i32; 2],
}

impl Region {
    fn draw(
        self,
        bitmap: Bitmap,
        [x, y]: [f64; 2],
        scale: f64,
        color: Rgba,
    ) -> Result<ImageQuad, TextError> {
        let [left, top, right, bottom] = self.source;
        let bounds = Rect::from_xywh(
            ((x + f64::from(self.offset[0])) / scale) as f32,
            ((y - f64::from(self.offset[1])) / scale) as f32,
            (f64::from(right - left) / scale) as f32,
            (f64::from(bottom - top) / scale) as f32,
        )
        .ok_or(TextError::RasterScale(scale))?;
        // 彩色字形保持其真实调色板，仅继承文本透明度；灰度遮罩字形使用完整前景色着色。
        let tint = match bitmap.format() {
            BitmapFormat::Rgba8Srgb => Rgba::new(Color::rgb(255, 255, 255), *color.alpha()),
            BitmapFormat::Mask8 => color,
        };
        Ok(ImageQuad::new(bitmap, bounds)
            .with_source(self.source)?
            .tinted(tint))
    }
}

struct Page {
    format: BitmapFormat,
    bytes: Vec<u8>,
    x: u32,
    y: u32,
    bottom: u32,
}

impl Page {
    fn new(format: BitmapFormat) -> Self {
        Self {
            format,
            bytes: Vec::new(),
            x: 0,
            y: 0,
            bottom: 0,
        }
    }

    fn push(&mut self, image: &Image, format: BitmapFormat) -> Option<Region> {
        if self.format != format {
            return None;
        }
        let p = image.placement;
        let bpp = format.bytes_per_pixel() as usize;
        let (x, y) = if self.x + p.width > EDGE {
            (0, self.bottom)
        } else {
            (self.x, self.y)
        };
        if y + p.height > EDGE {
            return None;
        }
        self.x = x + p.width;
        self.y = y;
        self.bottom = self.bottom.max(y + p.height);
        self.bytes.resize((self.bottom * EDGE) as usize * bpp, 0);
        let row_bytes = p.width as usize * bpp;
        for (row, src) in image.data.chunks_exact(row_bytes).enumerate() {
            let to = (((y as usize + row) * EDGE as usize) + x as usize) * bpp;
            self.bytes[to..to + row_bytes].copy_from_slice(src);
        }
        Some(Region {
            source: [x, y, x + p.width, y + p.height],
            offset: [p.left, p.top],
        })
    }

    fn finish(self) -> Result<Bitmap, TextError> {
        Ok(Bitmap::new(
            PhysicalSize::new(EDGE, self.bottom),
            self.format,
            self.bytes,
        )?)
    }
}

type Cached = (Bitmap, Region);
type Staged = (usize, Region);

/// 一个字形在逻辑坐标中的相对位置及已解析的图集区域，可脱离 `ShapedText` 复用。
#[derive(Clone)]
struct Placement {
    bitmap: Bitmap,
    region: Region,
    x: f32,
    y: f32,
    brush: Option<Rgba>,
    /// 水平 1/4 像素相位，复用时用于确认新原点不需要重新光栅化。
    phase: u8,
}

/// 一段整形结果的字形布局缓存：与原点、颜色无关，仅按相位校验复用。
struct GlyphLayout {
    placements: Vec<Placement>,
}

fn glyph_phase(origin_x: f64, x: f32, scale: f64, subpixel_x_enabled: bool) -> u8 {
    if !subpixel_x_enabled {
        return 0;
    }
    let phys_x = (origin_x + f64::from(x)) * scale;
    ((phys_x * 4.0).round() as i64).rem_euclid(4) as u8
}

impl GlyphLayout {
    fn draw(
        &self,
        origin: Point,
        scale: f64,
        color: Rgba,
        subpixel_x_enabled: bool,
        out: &mut Vec<ImageQuad>,
    ) -> Option<Result<(), TextError>> {
        let origin_x = *origin.x();
        let origin_y = *origin.y();
        for placement in &self.placements {
            // 相位不一致说明布局缓存与当前原点不匹配；调用方会清空已追加的图元并回退慢路径。
            if glyph_phase(origin_x, placement.x, scale, subpixel_x_enabled) != placement.phase {
                return None;
            }
            let phys_x = (origin_x + f64::from(placement.x)) * scale;
            let aligned_x = if subpixel_x_enabled {
                ((phys_x * 4.0).round() as i64).div_euclid(4) as f64
            } else {
                phys_x.round()
            };
            let phys_y = ((origin_y + f64::from(placement.y)) * scale).round();
            let tint = placement.brush.unwrap_or(color);
            match placement
                .region
                .draw(placement.bitmap.clone(), [aligned_x, phys_y], scale, tint)
            {
                Ok(quad) => out.push(quad),
                Err(error) => return Some(Err(error)),
            }
        }
        Some(Ok(()))
    }
}

struct RawDraw {
    source: Result<(Bitmap, Region), Staged>,
    position: [f64; 2],
    color: Rgba,
    x: f32,
    y: f32,
    brush: Option<Rgba>,
    phase: u8,
}

/// Minimal multiply-xor hasher for dense glyph keys; avoids SipHash cost on every glyph lookup.
#[derive(Default)]
struct GlyphHasher(u64);

impl std::hash::Hasher for GlyphHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0.rotate_left(5) ^ u64::from(byte)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }

    fn write_u16(&mut self, value: u16) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(value)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_u32(&mut self, value: u32) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(value)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn write_i16(&mut self, value: i16) {
        self.write_u16(value as u16);
    }

    fn write_i8(&mut self, value: i8) {
        self.write_u16(value as u16);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type GlyphMap = HashMap<GlyphKey, Cached, std::hash::BuildHasherDefault<GlyphHasher>>;

pub(super) struct Atlas {
    scaler: ScaleContext,
    pages: LruCache<Bitmap, Vec<GlyphKey>>,
    glyphs: GlyphMap,
    blanks: LruCache<GlyphKey, ()>,
    dirty_rects: Vec<AtlasDirtyRect>,
    /// 最近一次 paint 产出/使用的页位图；`AtlasDirtyRect::page_index` 索引进这里。
    last_pages: Vec<Bitmap>,
    /// 整形结果 → 字形布局缓存（键：整形身份、缩放位、亚像素开关）。
    layouts: LruCache<(u64, u64, bool), GlyphLayout>,
}

const LAYOUT_CACHE_LIMIT: NonZeroUsize = NonZeroUsize::MIN.saturating_add(511);

impl Atlas {
    pub(super) fn new() -> Self {
        Self {
            scaler: ScaleContext::new(),
            pages: LruCache::new(PAGE_LIMIT),
            glyphs: GlyphMap::default(),
            blanks: LruCache::new(BLANK_LIMIT),
            dirty_rects: Vec::new(),
            last_pages: Vec::new(),
            layouts: LruCache::new(LAYOUT_CACHE_LIMIT),
        }
    }

    pub(super) fn take_dirty_rects(&mut self) -> Vec<AtlasDirtyRect> {
        std::mem::take(&mut self.dirty_rects)
    }

    /// 取出脏区并解析出每个 `page_index` 对应的页位图。
    ///
    /// 返回 `(bitmap, rect)` 对：`bitmap` 是要上传到的目标纹理，`rect` 描述子区域。
    /// 超出 `last_pages` 范围的条目被丢弃——它们来自已被 LRU 淘汰的页，上传也没有意义。
    pub(super) fn take_dirty_rects_with_pages(&mut self) -> Vec<(Bitmap, AtlasDirtyRect)> {
        let rects = std::mem::take(&mut self.dirty_rects);
        rects
            .into_iter()
            .filter_map(|rect| {
                self.last_pages
                    .get(*rect.page_index())
                    .cloned()
                    .map(|bitmap| (bitmap, rect))
            })
            .collect()
    }

    pub(super) fn paint(
        &mut self,
        text: &ShapedText,
        origin: Point,
        scale: f64,
        color: Rgba,
        subpixel_x_enabled: bool,
        stats: &mut TextCacheStats,
    ) -> Result<Vec<ImageQuad>, TextError> {
        let mut quads = Vec::new();
        self.paint_into(
            text,
            origin,
            scale,
            color,
            subpixel_x_enabled,
            stats,
            &mut quads,
        )?;
        Ok(quads)
    }

    /// 与 [`Self::paint`] 相同，但把图元追加进调用方提供的缓冲区以复用分配。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_into(
        &mut self,
        text: &ShapedText,
        origin: Point,
        scale: f64,
        color: Rgba,
        subpixel_x_enabled: bool,
        stats: &mut TextCacheStats,
        out: &mut Vec<ImageQuad>,
    ) -> Result<(), TextError> {
        out.clear();
        if !(0.25..=16.0).contains(&scale) || !origin.x().is_finite() || !origin.y().is_finite() {
            return Err(TextError::RasterScale(scale));
        }
        let layout_key = (text.cache_id(), scale.to_bits(), subpixel_x_enabled);
        if let Some(layout) = self.layouts.get(&layout_key)
            && let Some(result) = layout.draw(origin, scale, color, subpixel_x_enabled, out)
        {
            result?;
            stats.set_glyph_hits(*stats.glyph_hits() + out.len() as u64);
            return Ok(());
        }
        out.clear();
        let mut pages = Vec::with_capacity(1);
        let mut staged = HashMap::new();
        let mut draws = Vec::with_capacity(32);
        let mut promoted: Option<Bitmap> = None;
        // 遵守 `max_rows`：超出行数的内容不应被光栅化，否则会画出可视区域外。
        for line in text.layout.lines().take(text.visible_rows()) {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyphs) = item else {
                    continue;
                };
                let brush = glyphs.style().brush;
                let color = brush.unwrap_or(color);
                let run = glyphs.run();
                let size = (f64::from(run.font_size()) * scale) as f32;
                if size > 256.0 {
                    return Err(TextError::RasterScale(scale));
                }
                let face = run.font();
                let Some(font) = FontRef::from_index(face.data.as_ref(), face.index as usize)
                else {
                    continue;
                };
                let face_id = [face.data.id(), u64::from(face.index)];
                let coords: std::sync::Arc<[i16]> = run
                    .normalized_coords()
                    .iter()
                    .map(|coord| coord.to_bits())
                    .collect::<Vec<_>>()
                    .into();
                let synthesis = run.synthesis();
                let bold = synthesis.embolden();
                let skew = synthesis.skew().unwrap_or_default() as i8;
                let transform = (skew != 0)
                    .then(|| Transform::skew(Angle::from_degrees(f32::from(skew)), Angle::ZERO));
                for glyph in glyphs.positioned_glyphs() {
                    let Ok(id) = u16::try_from(glyph.id) else {
                        continue;
                    };
                    let phys_x = (*origin.x() + f64::from(glyph.x)) * scale;
                    let phys_y = (*origin.y() + f64::from(glyph.y)) * scale;
                    let (aligned_x, subpixel_x) = if subpixel_x_enabled {
                        // 量化至最近的 1/4 物理像素相位，同时保证 base_x 与相位和等于量化坐标。
                        let quantized = (phys_x * 4.0).round() as i64;
                        (
                            quantized.div_euclid(4) as f64,
                            quantized.rem_euclid(4) as u8,
                        )
                    } else {
                        (phys_x.round(), 0)
                    };
                    let position = [aligned_x, phys_y.round()];
                    let key = GlyphKey {
                        face: face_id,
                        size: size.to_bits(),
                        coords: std::sync::Arc::clone(&coords),
                        bold,
                        skew,
                        subpixel_x,
                        id,
                    };
                    if let Some((bitmap, region)) = self.glyphs.get(&key) {
                        if promoted.as_ref() != Some(bitmap) {
                            self.pages.promote(bitmap);
                            promoted = Some(bitmap.clone());
                        }
                        stats.set_glyph_hits(*stats.glyph_hits() + 1);
                        draws.push(RawDraw {
                            source: Ok((bitmap.clone(), *region)),
                            position,
                            color,
                            x: glyph.x,
                            y: glyph.y,
                            brush,
                            phase: subpixel_x,
                        });
                    } else if self.blanks.get(&key).is_some() {
                        stats.set_glyph_hits(*stats.glyph_hits() + 1);
                    } else {
                        let pending = match staged.entry(key) {
                            Entry::Occupied(entry) => {
                                stats.set_glyph_hits(*stats.glyph_hits() + 1);
                                *entry.get()
                            }
                            Entry::Vacant(entry) => {
                                stats.set_glyph_misses(*stats.glyph_misses() + 1);
                                let mut scaler = self
                                    .scaler
                                    .builder_with_id(font, face_id)
                                    .size(size)
                                    .hint(!subpixel_x_enabled)
                                    .normalized_coords(coords.iter())
                                    .build();
                                // 优先尝试彩色字形（COLR/CBDT），再回退普通轮廓与位图字形，并应用水平亚像素偏移。
                                let image = Render::new(&[
                                    Source::ColorOutline(0),
                                    Source::ColorBitmap(StrikeWith::BestFit),
                                    Source::Outline,
                                    Source::Bitmap(StrikeWith::BestFit),
                                ])
                                .offset(Vector::new(f32::from(subpixel_x) * 0.25, 0.0))
                                .embolden(if bold { size / 32.0 } else { 0.0 })
                                // shortcut: only slants vector outlines, until bitmap synthesis is needed.
                                .transform(transform)
                                .render(&mut scaler, id);
                                *entry.insert(pack(&mut pages, image)?)
                            }
                        };
                        if let Some(value) = pending {
                            draws.push(RawDraw {
                                source: Err(value),
                                position,
                                color,
                                x: glyph.x,
                                y: glyph.y,
                                brush,
                                phase: subpixel_x,
                            });
                        }
                    }
                }
            }
        }
        let pages = pages
            .into_iter()
            .map(Page::finish)
            .collect::<Result<Vec<_>, _>>()?;
        let mut placements = Vec::with_capacity(draws.len());
        out.reserve(draws.len());
        for draw in draws {
            let (bitmap, region) = match draw.source {
                Ok(resolved) => resolved,
                Err((page, region)) => (pages[page].clone(), region),
            };
            out.push(region.draw(bitmap.clone(), draw.position, scale, draw.color)?);
            placements.push(Placement {
                bitmap,
                region,
                x: draw.x,
                y: draw.y,
                brush: draw.brush,
                phase: draw.phase,
            });
        }
        self.remember(pages, staged, stats);
        self.layouts.put(layout_key, GlyphLayout { placements });
        Ok(())
    }

    fn remember(
        &mut self,
        pages: Vec<Bitmap>,
        staged: HashMap<GlyphKey, Option<Staged>>,
        stats: &mut TextCacheStats,
    ) {
        // 脏区的 page_index 只在本次 paint 内有效，因此把页位图一并留下。
        self.last_pages = pages.clone();
        let mut keys = vec![Vec::new(); pages.len()];
        for (key, region) in staged {
            if let Some((page, region)) = region {
                let [l, t, r, b] = region.source;
                self.push_dirty_rect(AtlasDirtyRect::new(
                    page,
                    [l, t],
                    [r.saturating_sub(l), b.saturating_sub(t)],
                ));
                self.glyphs
                    .insert(key.clone(), (pages[page].clone(), region));
                keys[page].push(key);
            } else {
                self.blanks.put(key, ());
            }
        }
        for (bitmap, keys) in pages.into_iter().zip(keys) {
            if let Some((_, evicted)) = self.pages.push(bitmap, keys) {
                for key in evicted {
                    self.glyphs.remove(&key);
                }
                stats.set_atlas_evictions(*stats.atlas_evictions() + 1);
                // 页位图被淘汰后，缓存布局里的旧位图不再与图集一致，全部失效。
                self.layouts.clear();
            }
        }
    }

    /// Appends a dirty sub-rectangle with bounded memory: once `MAX_DIRTY_RECTS` is reached,
    /// existing entries are coalesced into one tight bounding rectangle per atlas page.
    fn push_dirty_rect(&mut self, incoming: AtlasDirtyRect) {
        if self.dirty_rects.len() >= MAX_DIRTY_RECTS {
            let mut merged: HashMap<usize, [u32; 4]> = HashMap::new();
            for rect in self.dirty_rects.drain(..) {
                let [x0, y0] = *rect.origin();
                let [w, h] = *rect.extent();
                let x1 = x0.saturating_add(w);
                let y1 = y0.saturating_add(h);
                merged
                    .entry(*rect.page_index())
                    .and_modify(|bounds| {
                        bounds[0] = bounds[0].min(x0);
                        bounds[1] = bounds[1].min(y0);
                        bounds[2] = bounds[2].max(x1);
                        bounds[3] = bounds[3].max(y1);
                    })
                    .or_insert([x0, y0, x1, y1]);
            }
            for (page, [x0, y0, x1, y1]) in merged {
                self.dirty_rects.push(AtlasDirtyRect::new(
                    page,
                    [x0, y0],
                    [x1.saturating_sub(x0), y1.saturating_sub(y0)],
                ));
            }
        }
        self.dirty_rects.push(incoming);
    }
}

fn pack(pages: &mut Vec<Page>, image: Option<Image>) -> Result<Option<Staged>, TextError> {
    let Some(image) = image else { return Ok(None) };
    let (width, height) = (image.placement.width, image.placement.height);
    if width == 0 || height == 0 {
        return Ok(None);
    }
    let format = match image.content {
        Content::Mask => BitmapFormat::Mask8,
        Content::Color => BitmapFormat::Rgba8Srgb,
        // 暂不产出 LCD 子像素条带位图，若字体返回 SubpixelMask 则按预算拒绝。
        Content::SubpixelMask => return Err(TextError::RasterBudget),
    };
    let expected_len = (width * height) as usize * format.bytes_per_pixel() as usize;
    if width > EDGE || height > EDGE || image.data.len() != expected_len {
        return Err(TextError::RasterBudget);
    }
    for (idx, page) in pages.iter_mut().enumerate().rev() {
        if let Some(region) = page.push(&image, format) {
            return Ok(Some((idx, region)));
        }
    }
    if pages.len() == PAGE_LIMIT.get() {
        return Err(TextError::RasterBudget);
    }
    let mut page = Page::new(format);
    let region = page.push(&image, format).ok_or(TextError::RasterBudget)?;
    let idx = pages.len();
    pages.push(page);
    Ok(Some((idx, region)))
}

#[cfg(test)]
#[path = "atlas_tests.rs"]
mod tests;
