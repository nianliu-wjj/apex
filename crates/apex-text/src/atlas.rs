use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::num::NonZeroUsize;

use apex_core::{PhysicalSize, Point, Rect, Rgba};
use apex_scene::{Bitmap, BitmapFormat, ImageQuad};
use lru::LruCache;
use parley::PositionedLayoutItem;
use swash::FontRef;
use swash::scale::image::Image;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};

use crate::{ShapedText, TextCacheStats, TextError};

const EDGE: u32 = 512;
const PAGE_LIMIT: NonZeroUsize = NonZeroUsize::MIN.saturating_add(31);
const BLANK_LIMIT: NonZeroUsize = NonZeroUsize::MIN.saturating_add(1023);

#[derive(Clone, PartialEq, Eq, Hash)]
struct GlyphKey {
    face: [u64; 2],
    size: u32,
    coords: Vec<i16>,
    bold: bool,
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
        Ok(ImageQuad::new(bitmap, bounds)
            .with_source(self.source)?
            .tinted(color))
    }
}

struct Page {
    bytes: Vec<u8>,
    x: u32,
    y: u32,
    bottom: u32,
}

impl Page {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            x: 0,
            y: 0,
            bottom: 0,
        }
    }

    fn push(&mut self, image: &Image) -> Option<Region> {
        let p = image.placement;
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
        self.bytes.resize((self.bottom * EDGE) as usize, 0);
        for (row, src) in image.data.chunks_exact(p.width as usize).enumerate() {
            let to = ((y as usize + row) * EDGE as usize) + x as usize;
            self.bytes[to..to + src.len()].copy_from_slice(src);
        }
        Some(Region {
            source: [x, y, x + p.width, y + p.height],
            offset: [p.left, p.top],
        })
    }

    fn finish(self) -> Result<Bitmap, TextError> {
        Ok(Bitmap::new(
            PhysicalSize {
                width: EDGE,
                height: self.bottom,
            },
            BitmapFormat::Mask8,
            self.bytes,
        )?)
    }
}

type Cached = (Bitmap, Region);
type Staged = (usize, Region);

pub(super) struct Atlas {
    scaler: ScaleContext,
    pages: LruCache<Bitmap, Vec<GlyphKey>>,
    glyphs: HashMap<GlyphKey, Cached>,
    blanks: LruCache<GlyphKey, ()>,
}

impl Atlas {
    pub(super) fn new() -> Self {
        Self {
            scaler: ScaleContext::new(),
            pages: LruCache::new(PAGE_LIMIT),
            glyphs: HashMap::new(),
            blanks: LruCache::new(BLANK_LIMIT),
        }
    }

    pub(super) fn paint(
        &mut self,
        text: &ShapedText,
        origin: Point,
        scale: f64,
        color: Rgba,
        stats: &mut TextCacheStats,
    ) -> Result<Vec<ImageQuad>, TextError> {
        if !(0.25..=16.0).contains(&scale) || !origin.x.is_finite() || !origin.y.is_finite() {
            return Err(TextError::RasterScale(scale));
        }
        let mut pages = Vec::new();
        let mut staged = HashMap::new();
        let mut draws = Vec::new();
        for line in text.layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyphs) = item else {
                    continue;
                };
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
                let coords: Vec<_> = run
                    .normalized_coords()
                    .iter()
                    .map(|coord| coord.to_bits())
                    .collect();
                let bold = run.synthesis().embolden();
                for glyph in glyphs.positioned_glyphs() {
                    let Ok(id) = u16::try_from(glyph.id) else {
                        continue;
                    };
                    let key = GlyphKey {
                        face: face_id,
                        size: size.to_bits(),
                        coords: coords.clone(),
                        bold,
                        id,
                    };
                    // shortcut: pixel-aligned grayscale glyphs until subpixel phases and color glyphs are validated.
                    let position = [
                        ((origin.x + f64::from(glyph.x)) * scale).round(),
                        ((origin.y + f64::from(glyph.y)) * scale).round(),
                    ];
                    if let Some((bitmap, region)) = self.glyphs.get(&key) {
                        self.pages.promote(bitmap);
                        stats.glyph_hits += 1;
                        draws.push((Ok((bitmap.clone(), *region)), position));
                    } else if self.blanks.get(&key).is_some() {
                        stats.glyph_hits += 1;
                    } else {
                        let pending = match staged.entry(key) {
                            Entry::Occupied(entry) => {
                                stats.glyph_hits += 1;
                                *entry.get()
                            }
                            Entry::Vacant(entry) => {
                                stats.glyph_misses += 1;
                                let mut scaler = self
                                    .scaler
                                    .builder_with_id(font, face_id)
                                    .size(size)
                                    .hint(true)
                                    .normalized_coords(coords.iter())
                                    .build();
                                let image = Render::new(&[
                                    Source::Outline,
                                    Source::Bitmap(StrikeWith::BestFit),
                                ])
                                .embolden(if bold { size / 32.0 } else { 0.0 })
                                .render(&mut scaler, id);
                                *entry.insert(pack(&mut pages, image)?)
                            }
                        };
                        if let Some(value) = pending {
                            draws.push((Err(value), position));
                        }
                    }
                }
            }
        }
        let pages = pages
            .into_iter()
            .map(Page::finish)
            .collect::<Result<Vec<_>, _>>()?;
        let draws = draws
            .into_iter()
            .map(|(source, position)| {
                let (bitmap, region) =
                    source.unwrap_or_else(|(page, region)| (pages[page].clone(), region));
                region.draw(bitmap, position, scale, color)
            })
            .collect::<Result<_, _>>()?;
        self.remember(pages, staged, stats);
        Ok(draws)
    }

    fn remember(
        &mut self,
        pages: Vec<Bitmap>,
        staged: HashMap<GlyphKey, Option<Staged>>,
        stats: &mut TextCacheStats,
    ) {
        let mut keys = vec![Vec::new(); pages.len()];
        for (key, region) in staged {
            if let Some((page, region)) = region {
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
                stats.atlas_evictions += 1;
            }
        }
    }
}

fn pack(pages: &mut Vec<Page>, image: Option<Image>) -> Result<Option<Staged>, TextError> {
    let Some(image) = image else { return Ok(None) };
    let (width, height) = (image.placement.width, image.placement.height);
    if width == 0 || height == 0 {
        return Ok(None);
    }
    if width > EDGE || height > EDGE || image.data.len() != (width * height) as usize {
        return Err(TextError::RasterBudget);
    }
    let count = pages.len();
    if let Some(region) = pages.last_mut().and_then(|page| page.push(&image)) {
        return Ok(Some((count - 1, region)));
    }
    if count == PAGE_LIMIT.get() {
        return Err(TextError::RasterBudget);
    }
    let mut page = Page::new();
    let region = page.push(&image).ok_or(TextError::RasterBudget)?;
    pages.push(page);
    Ok(Some((count, region)))
}
