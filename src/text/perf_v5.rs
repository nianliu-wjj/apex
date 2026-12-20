//! V5 P0 text performance primitives (GAP-ANALYSIS-V2 §6 & §14.2):
//! - `(NodeId, content_rev, known, available)` bounded LRU [`MeasurementCache`] avoiding redundant
//!   parley shaping across incremental relayout passes;
//! - [`SegmentedDocumentShaper`] splitting long documents into independent paragraph segments so
//!   only viewport-visible segments (+ overscan) are shaped, avoiding the 128-entry long-text LRU cliff.

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::ops::Range;

use apex::core::NodeId;
use lru::LruCache;

use crate::text::{TextError, TextStyle, TextSystem};

/// Hashable representation of a single layout axis's available space constraint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AvailableExtentKey {
    /// Definite finite width/height quantized to 1/16 logical pixel.
    Definite(u32),
    /// Minimum-content shrink-wrap constraint.
    MinContent,
    /// Maximum-content unconstrained sizing.
    MaxContent,
}

impl AvailableExtentKey {
    /// Quantizes a finite non-negative pixel extent into a stable cache key.
    #[must_use]
    pub fn definite(px: f32) -> Self {
        Self::Definite(quantize_px(px))
    }
}

fn quantize_px(px: f32) -> u32 {
    if !px.is_finite() || px <= 0.0 {
        0
    } else {
        (px * 16.0).round().min(u32::MAX as f32) as u32
    }
}

/// Composite measurement cache key `(NodeId, content_rev, known, available)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeasureCacheKey {
    node: NodeId,
    content_rev: u64,
    known_width: Option<u32>,
    known_height: Option<u32>,
    avail_width: AvailableExtentKey,
    avail_height: AvailableExtentKey,
}

impl MeasureCacheKey {
    /// Constructs a canonical measurement key from raw layout constraints.
    #[must_use]
    pub fn new(
        node: NodeId,
        content_rev: u64,
        known_width: Option<f32>,
        known_height: Option<f32>,
        avail_width: AvailableExtentKey,
        avail_height: AvailableExtentKey,
    ) -> Self {
        Self {
            node,
            content_rev,
            known_width: known_width.map(quantize_px),
            known_height: known_height.map(quantize_px),
            avail_width,
            avail_height,
        }
    }

    /// Associated scene/layout node identity.
    #[must_use]
    pub const fn node(self) -> NodeId {
        self.node
    }
}

/// Cached leaf text measurement result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CachedMeasurement {
    width: f32,
    height: f32,
    baseline: Option<f32>,
}

impl CachedMeasurement {
    /// Creates a cached measurement record.
    #[must_use]
    pub const fn new(width: f32, height: f32, baseline: Option<f32>) -> Self {
        Self {
            width,
            height,
            baseline,
        }
    }

    /// Measured logical width.
    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    /// Measured logical height.
    #[must_use]
    pub const fn height(self) -> f32 {
        self.height
    }

    /// Optional first vertical baseline offset.
    #[must_use]
    pub const fn baseline(self) -> Option<f32> {
        self.baseline
    }
}

/// Bounded LRU measurement cache keyed by `(NodeId, content_rev, known, available)`.
pub struct MeasurementCache {
    entries: LruCache<MeasureCacheKey, CachedMeasurement>,
    node_keys: HashMap<NodeId, Vec<MeasureCacheKey>>,
    hits: u64,
    misses: u64,
}

impl Default for MeasurementCache {
    fn default() -> Self {
        Self::with_capacity(4096)
    }
}

impl MeasurementCache {
    /// Creates a bounded measurement cache holding up to `capacity` entries (`>= 1`).
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = NonZeroUsize::new(capacity.max(1)).unwrap_or(NonZeroUsize::MIN);
        Self {
            entries: LruCache::new(cap),
            node_keys: HashMap::new(),
            hits: 0,
            misses: 0,
        }
    }

    /// Looks up a cached measurement, incrementing hit/miss counters.
    pub fn get(&mut self, key: &MeasureCacheKey) -> Option<CachedMeasurement> {
        if let Some(&val) = self.entries.get(key) {
            self.hits = self.hits.saturating_add(1);
            Some(val)
        } else {
            self.misses = self.misses.saturating_add(1);
            None
        }
    }

    /// Inserts or updates a cached measurement entry.
    pub fn insert(&mut self, key: MeasureCacheKey, value: CachedMeasurement) {
        if let Some((evicted_key, _)) = self.entries.push(key, value)
            && evicted_key != key
            && let Some(keys) = self.node_keys.get_mut(&evicted_key.node)
        {
            keys.retain(|k| *k != evicted_key);
            if keys.is_empty() {
                self.node_keys.remove(&evicted_key.node);
            }
        }
        let list = self.node_keys.entry(key.node).or_default();
        if !list.contains(&key) {
            list.push(key);
        }
    }

    /// Invalidates every cached measurement belonging to `node`.
    pub fn invalidate_node(&mut self, node: NodeId) {
        if let Some(keys) = self.node_keys.remove(&node) {
            for key in keys {
                let _ = self.entries.pop(&key);
            }
        }
    }

    /// Clears all cached entries without resetting lifetime hit/miss stats.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.node_keys.clear();
    }

    /// Total cache hits.
    #[must_use]
    pub const fn hits(&self) -> u64 {
        self.hits
    }

    /// Total cache misses.
    #[must_use]
    pub const fn misses(&self) -> u64 {
        self.misses
    }

    /// Cache hit ratio in `[0.0, 1.0]`.
    #[must_use]
    pub fn hit_rate(&self) -> f64 {
        let total = self.hits.saturating_add(self.misses);
        if total == 0 {
            0.0
        } else {
            self.hits as f64 / total as f64
        }
    }

    /// Number of currently resident entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache currently holds zero entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// One paragraph slice tracked by [`SegmentedDocumentShaper`].
#[derive(Debug, Clone, PartialEq)]
pub struct ParagraphSegment {
    byte_range: Range<usize>,
    estimated_height: f32,
    shaped_size: Option<[f32; 2]>,
}

impl ParagraphSegment {
    /// UTF-8 byte range of this paragraph inside the source document.
    #[must_use]
    pub fn byte_range(&self) -> Range<usize> {
        self.byte_range.clone()
    }

    /// Effective height (measured if shaped, otherwise estimated).
    #[must_use]
    pub fn height(&self) -> f32 {
        self.shaped_size
            .map_or(self.estimated_height, |size| size[1])
    }

    /// Whether this segment has already been shaped.
    #[must_use]
    pub const fn is_shaped(&self) -> bool {
        self.shaped_size.is_some()
    }
}

/// Long-document paragraph shaper that splits large text into bounded paragraph segments and shapes
/// strictly the segments intersecting the active viewport (`+ overscan`), avoiding the 128-entry
/// long-paragraph shaping cache cliff.
pub struct SegmentedDocumentShaper {
    source: String,
    segments: Vec<ParagraphSegment>,
    wrap_width: Option<f32>,
    shaped_count: usize,
    segment_hits: u64,
    segment_misses: u64,
}

impl SegmentedDocumentShaper {
    /// Splits `document` into independent paragraph segments bounded below `MAX_TEXT_BYTES`.
    #[must_use]
    pub fn new(
        document: impl Into<String>,
        estimated_line_height: f32,
        wrap_width: Option<f32>,
    ) -> Self {
        let source = document.into();
        let line_h = if estimated_line_height.is_finite() && estimated_line_height > 0.0 {
            estimated_line_height
        } else {
            20.0
        };
        let mut segments = Vec::new();
        let mut start = 0usize;
        for (idx, ch) in source.char_indices() {
            if ch == '\n' {
                push_bounded_segments(&source, start..idx, line_h, &mut segments);
                start = idx + 1;
            }
        }
        if start <= source.len() {
            push_bounded_segments(&source, start..source.len(), line_h, &mut segments);
        }
        Self {
            source,
            segments,
            wrap_width,
            shaped_count: 0,
            segment_hits: 0,
            segment_misses: 0,
        }
    }

    /// Total number of paragraph segments across the document.
    #[must_use]
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// Number of distinct segments shaped so far (remains small when viewport only sees a slice).
    #[must_use]
    pub const fn shaped_segment_count(&self) -> usize {
        self.shaped_count
    }

    /// Cache hit rate across viewport shape requests.
    #[must_use]
    pub fn hit_rate(&self) -> f64 {
        let total = self.segment_hits.saturating_add(self.segment_misses);
        if total == 0 {
            0.0
        } else {
            self.segment_hits as f64 / total as f64
        }
    }

    /// Total estimated + measured vertical document height.
    #[must_use]
    pub fn total_height(&self) -> f32 {
        self.segments.iter().map(ParagraphSegment::height).sum()
    }

    /// Shapes only segments overlapping `[scroll_y, scroll_y + viewport_height]` plus `overscan`
    /// segments on each side, returning the shaped segment index range.
    ///
    /// # Errors
    /// Propagates [`TextError`] if any visible segment fails shaping.
    pub fn shape_visible(
        &mut self,
        text_system: &mut TextSystem,
        style: TextStyle<'_>,
        scroll_y: f32,
        viewport_height: f32,
        overscan: usize,
    ) -> Result<Range<usize>, TextError> {
        if self.segments.is_empty() || !viewport_height.is_finite() || viewport_height <= 0.0 {
            return Ok(0..0);
        }
        let view_start = if scroll_y.is_finite() {
            scroll_y.max(0.0)
        } else {
            0.0
        };
        let view_end = view_start + viewport_height;
        let mut first = None;
        let mut last = 0usize;
        let mut y = 0.0_f32;
        for (idx, seg) in self.segments.iter().enumerate() {
            let h = seg.height();
            if y + h >= view_start && first.is_none() {
                first = Some(idx);
            }
            if y <= view_end {
                last = idx + 1;
            } else if first.is_some() {
                break;
            }
            y += h;
        }
        let Some(first_idx) = first else {
            return Ok(0..0);
        };
        let range = first_idx.saturating_sub(overscan)
            ..last.saturating_add(overscan).min(self.segments.len());

        for idx in range.clone() {
            let seg = &mut self.segments[idx];
            if seg.shaped_size.is_some() {
                self.segment_hits = self.segment_hits.saturating_add(1);
                continue;
            }
            self.segment_misses = self.segment_misses.saturating_add(1);
            let slice = &self.source[seg.byte_range.clone()];
            let text_slice = if slice.is_empty() { " " } else { slice };
            let shaped = text_system.shape(text_slice, style, self.wrap_width)?;
            seg.shaped_size = Some(shaped.size());
            self.shaped_count = self.shaped_count.saturating_add(1);
        }
        Ok(range)
    }

    /// Inspects segment metadata by index.
    #[must_use]
    pub fn segment(&self, index: usize) -> Option<&ParagraphSegment> {
        self.segments.get(index)
    }
}

fn push_bounded_segments(
    source: &str,
    range: Range<usize>,
    line_h: f32,
    out: &mut Vec<ParagraphSegment>,
) {
    const CHUNK_LIMIT: usize = 2048;
    if range.len() <= CHUNK_LIMIT {
        out.push(ParagraphSegment {
            byte_range: range,
            estimated_height: line_h,
            shaped_size: None,
        });
        return;
    }
    let mut cursor = range.start;
    while cursor < range.end {
        let mut next = (cursor + CHUNK_LIMIT).min(range.end);
        while next > cursor && !source.is_char_boundary(next) {
            next -= 1;
        }
        if next == cursor {
            break;
        }
        out.push(ParagraphSegment {
            byte_range: cursor..next,
            estimated_height: line_h,
            shaped_size: None,
        });
        cursor = next;
    }
}
