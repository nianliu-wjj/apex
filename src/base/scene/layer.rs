//! Offscreen compositing layers, blend modes, subtree retained-layer caching, and CSS background
//! image layout/tiling with deterministic bounds.

use std::collections::HashMap;

use crate::core::{NodeId, PhysicalSize, Rect};
use apex_macros::Getter;
use thiserror::Error;

/// Default resize stabilization window (frames) before rebuilding cached subtree layers.
pub const DEFAULT_RESIZE_STABLE_FRAMES: u32 = 16;

/// Default minimum draw cost required for a subtree to qualify for retained layer caching.
pub const DEFAULT_RETAINED_MIN_DRAW_COST: usize = 4;

/// Hard cap on generated CSS background repeat tiles to protect frame budgets.
pub const MAX_BACKGROUND_TILES: usize = 400;

/// Sixteen Porter-Duff/CSS separable and non-separable blend modes aligned with Vello semantics.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendMode {
    /// Standard source-over normal compositing.
    #[default]
    Normal,
    /// Multiplies source and destination color channels.
    Multiply,
    /// Inverse-multiplies colors to brighten highlights.
    Screen,
    /// Combines Multiply and Screen depending on destination luminance.
    Overlay,
    /// Retains the darker channel value.
    Darken,
    /// Retains the lighter channel value.
    Lighten,
    /// Brightens destination to reflect source color.
    ColorDodge,
    /// Darkens destination to reflect source color.
    ColorBurn,
    /// Combines Multiply and Screen depending on source luminance.
    HardLight,
    /// Softened contrast adjustment controlled by source luminance.
    SoftLight,
    /// Subtracts darker color from lighter color.
    Difference,
    /// Lower-contrast equivalent of Difference.
    Exclusion,
    /// Adopts hue of source with saturation and luminosity of destination.
    Hue,
    /// Adopts saturation of source with hue and luminosity of destination.
    Saturation,
    /// Adopts hue and saturation of source with luminosity of destination.
    Color,
    /// Adopts luminosity of source with hue and saturation of destination.
    Luminosity,
}

impl BlendMode {
    /// Complete ordered list of all 16 supported blend modes.
    pub const ALL: [Self; 16] = [
        Self::Normal,
        Self::Multiply,
        Self::Screen,
        Self::Overlay,
        Self::Darken,
        Self::Lighten,
        Self::ColorDodge,
        Self::ColorBurn,
        Self::HardLight,
        Self::SoftLight,
        Self::Difference,
        Self::Exclusion,
        Self::Hue,
        Self::Saturation,
        Self::Color,
        Self::Luminosity,
    ];
}

/// Offscreen compositing parameters attached to an isolated layer subtree.
#[derive(Debug, Clone, Copy, PartialEq, Getter)]
pub struct LayerEffect {
    opacity: f32,
    blend_mode: BlendMode,
    backdrop_blur_radius: f32,
    clip_mask: Option<Rect>,
}

impl Default for LayerEffect {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            backdrop_blur_radius: 0.0,
            clip_mask: None,
        }
    }
}

impl LayerEffect {
    /// Sets group opacity clamped to `0.0..=1.0`.
    #[must_use]
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Sets the compositing [`BlendMode`].
    #[must_use]
    pub const fn with_blend_mode(mut self, blend_mode: BlendMode) -> Self {
        self.blend_mode = blend_mode;
        self
    }

    /// Sets optional backdrop blur radius in logical pixels (clamped non-negative).
    #[must_use]
    pub fn with_backdrop_blur(mut self, radius: f32) -> Self {
        self.backdrop_blur_radius = if radius.is_finite() {
            radius.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Sets an optional mask clip rectangle for the offscreen layer.
    #[must_use]
    pub const fn with_clip_mask(mut self, mask: Option<Rect>) -> Self {
        self.clip_mask = mask;
        self
    }

    /// Returns whether this effect requires an offscreen intermediate target rather than inline draw.
    #[must_use]
    pub fn requires_offscreen(&self) -> bool {
        self.opacity < 1.0
            || self.blend_mode != BlendMode::Normal
            || self.backdrop_blur_radius > 0.0
            || self.clip_mask.is_some()
    }
}

/// Error returned when nested offscreen layers exceed the configured intermediate texture limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IntermediateTextureError {
    /// Active nested offscreen layer count exceeded the budget.
    #[error("Intermediate texture limit reached: requested {requested}, limit {limit}.")]
    LimitReached {
        /// Total intermediate targets that would be live simultaneously.
        requested: usize,
        /// Configured upper bound.
        limit: usize,
    },
}

/// Opaque lease identifying an active intermediate texture slot in [`LayerSchedule`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayerLease(usize);

impl LayerLease {
    /// Returns the leased intermediate slot index.
    #[must_use]
    pub const fn slot(self) -> usize {
        self.0
    }
}

/// Bounded intermediate-texture scheduler enforcing deterministic memory ceilings for nested layers.
#[derive(Debug, Clone)]
pub struct LayerSchedule {
    limit: usize,
    active: Vec<(LayerLease, LayerEffect)>,
    free_slots: Vec<usize>,
    next_slot: usize,
    peak: usize,
}

impl LayerSchedule {
    /// Creates a scheduler allowing at most `max_intermediate_textures` live offscreen surfaces.
    #[must_use]
    pub fn new(max_intermediate_textures: usize) -> Self {
        Self {
            limit: max_intermediate_textures,
            active: Vec::new(),
            free_slots: Vec::new(),
            next_slot: 0,
            peak: 0,
        }
    }

    /// Acquires an intermediate texture slot for `effect`.
    ///
    /// # Errors
    /// Returns [`IntermediateTextureError::LimitReached`] if acquiring another slot exceeds `limit`.
    pub fn push(&mut self, effect: LayerEffect) -> Result<LayerLease, IntermediateTextureError> {
        let requested = self.active.len() + 1;
        if requested > self.limit {
            return Err(IntermediateTextureError::LimitReached {
                requested,
                limit: self.limit,
            });
        }
        // 优先复用已归还的中间纹理槽位，保证同深度层树不会持续分配新纹理。
        let slot = self.free_slots.pop().unwrap_or_else(|| {
            let assigned = self.next_slot;
            self.next_slot += 1;
            assigned
        });
        let lease = LayerLease(slot);
        self.active.push((lease, effect));
        self.peak = self.peak.max(self.active.len());
        Ok(lease)
    }

    /// Releases an active intermediate texture lease back into the reusable pool.
    pub fn pop(&mut self, lease: LayerLease) {
        if let Some(pos) = self.active.iter().rposition(|(l, _)| *l == lease) {
            self.active.remove(pos);
            self.free_slots.push(lease.0);
        }
    }

    /// Number of currently live intermediate textures.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Peak concurrent intermediate textures observed during this schedule's lifetime.
    #[must_use]
    pub const fn peak_count(&self) -> usize {
        self.peak
    }

    /// Configured maximum concurrent intermediate textures.
    #[must_use]
    pub const fn limit(&self) -> usize {
        self.limit
    }
}

/// Telemetry counters for [`RetainedLayerCache`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Getter)]
pub struct RetainedLayerStats {
    hits: u64,
    misses: u64,
    rebuilds: u64,
    skipped_for_resize: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CachedSubtreeEntry {
    signature: u64,
    bounds: Rect,
}

/// Subtree-level raster cache scheduler with draw-cost/area filtering, quantized signature matching,
/// and 16-frame resize stabilization to avoid thrashing offscreen surfaces during live drags.
#[derive(Debug, Clone)]
pub struct RetainedLayerCache {
    entries: HashMap<NodeId, CachedSubtreeEntry>,
    min_draw_cost: usize,
    min_area: f32,
    resize_cooldown: u32,
    resize_stable_frames: u32,
    stats: RetainedLayerStats,
}

impl Default for RetainedLayerCache {
    fn default() -> Self {
        Self::new()
    }
}

impl RetainedLayerCache {
    /// Creates a subtree retained-layer cache using default cost/area and 16-frame resize thresholds.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            min_draw_cost: DEFAULT_RETAINED_MIN_DRAW_COST,
            min_area: 64.0 * 64.0,
            resize_cooldown: 0,
            resize_stable_frames: DEFAULT_RESIZE_STABLE_FRAMES,
            stats: RetainedLayerStats::default(),
        }
    }

    /// Notifies the cache that the viewport resized, starting the stabilization cooldown window.
    pub fn on_resize(&mut self) {
        self.resize_cooldown = self.resize_stable_frames;
    }

    /// Evaluates whether subtree `root` with `bounds`, `draw_cost`, and FNV `signature` can reuse
    /// its cached offscreen layer. Returns `true` on a cache hit, or `false` when it must paint.
    pub fn evaluate_subtree(
        &mut self,
        root: NodeId,
        bounds: Rect,
        draw_cost: usize,
        signature: u64,
    ) -> bool {
        if draw_cost < self.min_draw_cost || bounds.area() < self.min_area {
            self.entries.remove(&root);
            return false;
        }
        if let Some(existing) = self.entries.get(&root)
            && existing.signature == signature
            && existing.bounds == bounds
        {
            self.stats.hits += 1;
            return true;
        }
        // resize 抖动窗口内不频繁重建子树光栅层，仅累计跳过计数，待稳定后再缓存。
        if self.resize_cooldown > 0 {
            self.resize_cooldown -= 1;
            self.stats.skipped_for_resize += 1;
            return false;
        }
        self.stats.misses += 1;
        self.stats.rebuilds += 1;
        self.entries
            .insert(root, CachedSubtreeEntry { signature, bounds });
        false
    }

    /// Merges adjacent sibling bounds whose combined area stays within `1.25x` of the sum of areas.
    #[must_use]
    pub fn merge_adjacent_spans(rects: &[Rect]) -> Vec<Rect> {
        let mut merged: Vec<Rect> = Vec::with_capacity(rects.len());
        for &rect in rects {
            if let Some(last) = merged.last_mut() {
                let candidate = last.union(rect);
                if candidate.area() <= (last.area() + rect.area()) * 1.25 {
                    *last = candidate;
                    continue;
                }
            }
            merged.push(rect);
        }
        merged
    }

    /// Evicts a specific subtree entry (for example when removed from the scene).
    pub fn invalidate(&mut self, root: NodeId) {
        self.entries.remove(&root);
    }

    /// Returns accumulated cache statistics.
    #[must_use]
    pub const fn stats(&self) -> &RetainedLayerStats {
        &self.stats
    }
}

/// CSS `background-size` sizing rule for a scene background image.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum BackgroundSize {
    /// Preserves intrinsic pixel dimensions.
    #[default]
    Auto,
    /// Scales uniformly so the image completely covers the container.
    Cover,
    /// Scales uniformly so the entire image fits inside the container.
    Contain,
    /// Scales to explicit logical width and height.
    Exact {
        /// Target tile width in logical pixels.
        width: f32,
        /// Target tile height in logical pixels.
        height: f32,
    },
}

/// CSS `background-repeat` tiling policy.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundRepeat {
    /// Draw a single aligned image without repetition.
    #[default]
    NoRepeat,
    /// Tile horizontally and vertically up to [`MAX_BACKGROUND_TILES`].
    Repeat,
    /// Tile horizontally only.
    RepeatX,
    /// Tile vertically only.
    RepeatY,
}

/// Target surface scope where a background image is anchored.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundScope {
    /// Anchored to the entire application window.
    #[default]
    Window,
    /// Anchored to an individual terminal or pane viewport.
    Terminal,
}

/// Deterministic CSS-like background image box model shared across GPU and software backends.
#[derive(Debug, Clone, Copy, PartialEq, Getter)]
pub struct BackgroundImageSpec {
    size: BackgroundSize,
    position: [f32; 2],
    repeat: BackgroundRepeat,
    opacity: f32,
    scope: BackgroundScope,
    max_tiles: usize,
}

impl Default for BackgroundImageSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl BackgroundImageSpec {
    /// Creates a centered, opaque, non-repeating window-scoped background specification.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            size: BackgroundSize::Auto,
            position: [0.5, 0.5],
            repeat: BackgroundRepeat::NoRepeat,
            opacity: 1.0,
            scope: BackgroundScope::Window,
            max_tiles: MAX_BACKGROUND_TILES,
        }
    }

    /// Sets [`BackgroundSize`].
    #[must_use]
    pub const fn with_size(mut self, size: BackgroundSize) -> Self {
        self.size = size;
        self
    }

    /// Sets normalized `[x, y]` alignment ratios in `0.0..=1.0` (`0.5, 0.5` = centered).
    #[must_use]
    pub fn with_position(mut self, x: f32, y: f32) -> Self {
        let nx = if x.is_finite() {
            x.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let ny = if y.is_finite() {
            y.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.position = [nx, ny];
        self
    }

    /// Sets [`BackgroundRepeat`].
    #[must_use]
    pub const fn with_repeat(mut self, repeat: BackgroundRepeat) -> Self {
        self.repeat = repeat;
        self
    }

    /// Sets image opacity in `0.0..=1.0`.
    #[must_use]
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Sets [`BackgroundScope`].
    #[must_use]
    pub const fn with_scope(mut self, scope: BackgroundScope) -> Self {
        self.scope = scope;
        self
    }

    /// Computes exact tile rectangles covering `container` for an image of `image_size`, capped at
    /// `self.max_tiles` (at most [`MAX_BACKGROUND_TILES`]).
    #[must_use]
    pub fn compute_tiles(&self, container: Rect, image_size: PhysicalSize) -> Vec<Rect> {
        if !image_size.is_drawable() || self.opacity <= 0.0 {
            return Vec::new();
        }
        let [cw, ch] = container.size();
        let iw = *image_size.width() as f32;
        let ih = *image_size.height() as f32;
        let (tw, th) = match self.size {
            BackgroundSize::Auto => (iw, ih),
            BackgroundSize::Cover => {
                let s = (cw / iw).max(ch / ih);
                (iw * s, ih * s)
            }
            BackgroundSize::Contain => {
                let s = (cw / iw).min(ch / ih);
                (iw * s, ih * s)
            }
            BackgroundSize::Exact { width, height } => {
                if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
                    return Vec::new();
                }
                (width, height)
            }
        };
        if tw <= 0.0 || th <= 0.0 || !tw.is_finite() || !th.is_finite() {
            return Vec::new();
        }
        let [cl, ct, cr, cb] = container.edges();
        let ox = cl + (cw - tw) * self.position[0];
        let oy = ct + (ch - th) * self.position[1];
        let cap = self.max_tiles.min(MAX_BACKGROUND_TILES);
        let mut tiles = Vec::new();
        match self.repeat {
            BackgroundRepeat::NoRepeat => {
                if let Some(rect) = Rect::from_xywh(ox, oy, tw, th)
                    && cap > 0
                {
                    tiles.push(rect);
                }
            }
            BackgroundRepeat::RepeatX => {
                let mut x = start_tile_origin(ox, cl, tw);
                while x < cr && tiles.len() < cap {
                    if let Some(rect) = Rect::from_xywh(x, oy, tw, th) {
                        tiles.push(rect);
                    }
                    x += tw;
                }
            }
            BackgroundRepeat::RepeatY => {
                let mut y = start_tile_origin(oy, ct, th);
                while y < cb && tiles.len() < cap {
                    if let Some(rect) = Rect::from_xywh(ox, y, tw, th) {
                        tiles.push(rect);
                    }
                    y += th;
                }
            }
            BackgroundRepeat::Repeat => {
                let start_x = start_tile_origin(ox, cl, tw);
                let mut y = start_tile_origin(oy, ct, th);
                while y < cb && tiles.len() < cap {
                    let mut x = start_x;
                    while x < cr && tiles.len() < cap {
                        if let Some(rect) = Rect::from_xywh(x, y, tw, th) {
                            tiles.push(rect);
                        }
                        x += tw;
                    }
                    y += th;
                }
            }
        }
        tiles
    }
}

fn start_tile_origin(anchor: f32, edge: f32, step: f32) -> f32 {
    if anchor <= edge {
        anchor
    } else {
        let count = ((anchor - edge) / step).ceil();
        anchor - count * step
    }
}
