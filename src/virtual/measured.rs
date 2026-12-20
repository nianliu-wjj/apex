//! Same-frame measured block height persistence with prefix/suffix carryover (`MeasuredBlocks`)
//! and 3-tier virtualized extent arithmetic (`Fixed` / `MeasuredPrefix` / `AssumeFirst`).

use std::ops::Range;

/// Virtualized item-extent strategy matching fixed height, exact measured prefix sums, or
/// first-item assumption scaling cleanly to millions of items.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExtentStrategy {
    /// Every item has identical height `f32`.
    Fixed(f32),
    /// Per-item measured heights backed by prefix sums.
    MeasuredPrefix,
    /// Uses an initial estimate until the first item is measured, then scales total height by it.
    AssumeFirst(f32),
}

/// Million-row virtual stack extent calculator supporting all three [`ExtentStrategy`] modes.
#[derive(Debug, Clone)]
pub struct VirtualExtent {
    count: usize,
    strategy: ExtentStrategy,
    first_measured: Option<f32>,
    heights: Vec<f32>,
    default_height: f32,
}

impl VirtualExtent {
    /// Creates an extent calculator for `count` items under `strategy`.
    #[must_use]
    pub fn new(count: usize, strategy: ExtentStrategy) -> Self {
        let default_height = match strategy {
            ExtentStrategy::Fixed(h) | ExtentStrategy::AssumeFirst(h) => sanitize_height(h, 24.0),
            ExtentStrategy::MeasuredPrefix => 24.0,
        };
        let heights = if matches!(strategy, ExtentStrategy::MeasuredPrefix) {
            vec![default_height; count]
        } else {
            Vec::new()
        };
        Self {
            count,
            strategy,
            first_measured: None,
            heights,
            default_height,
        }
    }

    /// Feeds the measured height of the first item when using [`ExtentStrategy::AssumeFirst`].
    pub fn observe_first_measured(&mut self, height: f32) {
        self.first_measured = Some(sanitize_height(height, self.default_height));
    }

    /// Records the exact measured height for item `index` under [`ExtentStrategy::MeasuredPrefix`].
    pub fn set_item_height(&mut self, index: usize, height: f32) {
        if let Some(slot) = self.heights.get_mut(index) {
            *slot = sanitize_height(height, self.default_height);
        }
    }

    /// Total logical scroll extent across all items.
    #[must_use]
    pub fn total_height(&self) -> f32 {
        match self.strategy {
            ExtentStrategy::Fixed(h) => sanitize_height(h, 24.0) * self.count as f32,
            ExtentStrategy::AssumeFirst(est) => {
                self.first_measured
                    .unwrap_or_else(|| sanitize_height(est, 24.0))
                    * self.count as f32
            }
            ExtentStrategy::MeasuredPrefix => self.heights.iter().sum(),
        }
    }

    /// Top logical offset of item `index`.
    #[must_use]
    pub fn offset_of(&self, index: usize) -> f32 {
        let idx = index.min(self.count);
        match self.strategy {
            ExtentStrategy::Fixed(h) => sanitize_height(h, 24.0) * idx as f32,
            ExtentStrategy::AssumeFirst(est) => {
                self.first_measured
                    .unwrap_or_else(|| sanitize_height(est, 24.0))
                    * idx as f32
            }
            ExtentStrategy::MeasuredPrefix => self.heights.iter().take(idx).sum(),
        }
    }

    /// Computes the visible item index range covering `[scroll_y, scroll_y + viewport_height)` plus
    /// `overscan` items on either side, bounded strictly to `O(viewport)` items.
    #[must_use]
    pub fn visible_range(
        &self,
        scroll_y: f32,
        viewport_height: f32,
        overscan: usize,
    ) -> Range<usize> {
        if self.count == 0 || !viewport_height.is_finite() || viewport_height <= 0.0 {
            return 0..0;
        }
        let y0 = if scroll_y.is_finite() {
            scroll_y.max(0.0)
        } else {
            0.0
        };
        let y1 = y0 + viewport_height;
        match self.strategy {
            ExtentStrategy::Fixed(h) => {
                let step = sanitize_height(h, 24.0);
                let first = ((y0 / step).floor() as usize).saturating_sub(overscan);
                let last = (((y1 / step).ceil() as usize) + overscan).min(self.count);
                first.min(last)..last
            }
            ExtentStrategy::AssumeFirst(est) => {
                let step = self
                    .first_measured
                    .unwrap_or_else(|| sanitize_height(est, 24.0));
                let first = ((y0 / step).floor() as usize).saturating_sub(overscan);
                let last = (((y1 / step).ceil() as usize) + overscan).min(self.count);
                first.min(last)..last
            }
            ExtentStrategy::MeasuredPrefix => {
                let mut acc = 0.0_f32;
                let mut start = self.count;
                let mut end = 0usize;
                for (i, &h) in self.heights.iter().enumerate() {
                    let next = acc + h;
                    if next > y0 && start == self.count {
                        start = i;
                    }
                    if acc < y1 {
                        end = i + 1;
                    }
                    acc = next;
                }
                if start >= self.count {
                    return 0..0;
                }
                start.saturating_sub(overscan)..(end + overscan).min(self.count)
            }
        }
    }
}

/// Same-frame preview block height cache carrying measured heights across incremental reparses via
/// common-prefix and common-suffix matching so anchored blocks never jump or flash blank.
#[derive(Debug, Clone)]
pub struct MeasuredBlocks {
    estimated_height: f32,
    hashes: Vec<u64>,
    heights: Vec<Option<f32>>,
}

impl MeasuredBlocks {
    /// Creates a measured-blocks table with fallback `estimated_height` for unmeasured blocks.
    #[must_use]
    pub fn new(estimated_height: f32) -> Self {
        Self {
            estimated_height: sanitize_height(estimated_height, 32.0),
            hashes: Vec::new(),
            heights: Vec::new(),
        }
    }

    /// Initializes or replaces the block content hashes, clearing prior measurements.
    pub fn sync_hashes(&mut self, new_hashes: &[u64]) {
        self.hashes = new_hashes.to_vec();
        self.heights = vec![None; new_hashes.len()];
    }

    /// Carries previously measured heights across a reparse by matching unchanged prefix and suffix
    /// block hashes; only modified interior blocks reset to `estimated_height`.
    pub fn carry_measured(&mut self, new_hashes: &[u64]) {
        let old_len = self.hashes.len();
        let new_len = new_hashes.len();
        let mut next_heights = vec![None; new_len];

        // 1. 公共前缀延续实测高度。
        let mut prefix = 0usize;
        while prefix < old_len && prefix < new_len && self.hashes[prefix] == new_hashes[prefix] {
            next_heights[prefix] = self.heights[prefix];
            prefix += 1;
        }
        // 2. 公共后缀延续实测高度，避免中间编辑导致文档后半段高度全部丢失跳动。
        let mut suffix = 0usize;
        while prefix + suffix < old_len
            && prefix + suffix < new_len
            && self.hashes[old_len - 1 - suffix] == new_hashes[new_len - 1 - suffix]
        {
            next_heights[new_len - 1 - suffix] = self.heights[old_len - 1 - suffix];
            suffix += 1;
        }

        self.hashes = new_hashes.to_vec();
        self.heights = next_heights;
    }

    /// Records the real layout height measured for block `index` during prepaint.
    pub fn record_measured(&mut self, index: usize, height: f32) {
        if let Some(slot) = self.heights.get_mut(index) {
            *slot = Some(sanitize_height(height, self.estimated_height));
        }
    }

    /// Returns measured height for `index`, or the fallback estimate if not yet measured.
    #[must_use]
    pub fn height_of(&self, index: usize) -> f32 {
        self.heights
            .get(index)
            .copied()
            .flatten()
            .unwrap_or(self.estimated_height)
    }

    /// Returns the cumulative top logical offset of block `index`.
    #[must_use]
    pub fn offset_of(&self, index: usize) -> f32 {
        (0..index.min(self.heights.len()))
            .map(|i| self.height_of(i))
            .sum()
    }

    /// Recomputes scroll offset so `anchor_index` stays pinned at `anchor_viewport_offset` even
    /// after blocks above it change height during re-measurement.
    #[must_use]
    pub fn compensate_scroll_for_anchor(
        &self,
        _old_scroll_y: f32,
        anchor_index: usize,
        anchor_viewport_offset: f32,
    ) -> f32 {
        (self.offset_of(anchor_index) - anchor_viewport_offset).max(0.0)
    }
}

fn sanitize_height(h: f32, fallback: f32) -> f32 {
    if h.is_finite() && h > 0.0 {
        h
    } else {
        fallback
    }
}
