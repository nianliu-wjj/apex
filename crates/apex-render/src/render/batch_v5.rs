//! V5 P0 GPU batching & upload primitives (GAP-ANALYSIS-V2 §6 & §14.1):
//! - [`BatchKeyV2`] (`pipeline`, `texture_page`, `clip_hash`, `blend`, `layer`) + overlap-safe
//!   global [`BatchPlannerV2`] collapsing interleaved non-overlapping cards from 700+ draws to <20;
//! - 3-frame ring [`StagingRingBelt`] avoiding steady-state per-frame buffer reallocations;
//! - Disk-backed checksummed [`PipelineCacheStore`] for fast second-launch shader cache hits;
//! - [`AtlasUploadPlanner`] coalescing glyph atlas dirty sub-rectangles into minimal [`TextureDelta`] uploads.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use apex_base::core::Rect;
use apex_base::scene::{Bitmap, BlendMode};

use crate::render::TextureDelta;

/// Five-tuple global batch key (`GAP-ANALYSIS-V2 §14.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BatchKeyV2 {
    pipeline: u16,
    texture_page: u32,
    clip_hash: u64,
    blend: BlendMode,
    layer: u32,
}

impl BatchKeyV2 {
    /// Creates a 5-tuple batch key governing pipeline, atlas page, clip, blend mode, and layer.
    #[must_use]
    pub const fn new(
        pipeline: u16,
        texture_page: u32,
        clip_hash: u64,
        blend: BlendMode,
        layer: u32,
    ) -> Self {
        Self {
            pipeline,
            texture_page,
            clip_hash,
            blend,
            layer,
        }
    }

    /// Pipeline identifier (e.g. SDF quad, shadow, path).
    #[must_use]
    pub const fn pipeline(self) -> u16 {
        self.pipeline
    }

    /// Resident atlas / texture page index.
    #[must_use]
    pub const fn texture_page(self) -> u32 {
        self.texture_page
    }

    /// Quantized clip rectangle hash.
    #[must_use]
    pub const fn clip_hash(self) -> u64 {
        self.clip_hash
    }

    /// Porter-Duff / blend mode state.
    #[must_use]
    pub const fn blend(self) -> BlendMode {
        self.blend
    }

    /// Compositor offscreen layer id.
    #[must_use]
    pub const fn layer(self) -> u32 {
        self.layer
    }
}

/// One planned draw call produced by [`BatchPlannerV2`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedBatch {
    key: BatchKeyV2,
    item_indices: Vec<usize>,
}

impl PlannedBatch {
    /// Shared GPU pipeline/state key for this draw call.
    #[must_use]
    pub const fn key(&self) -> BatchKeyV2 {
        self.key
    }

    /// Source item indices packed into this batch in valid painter order.
    #[must_use]
    pub fn item_indices(&self) -> &[usize] {
        &self.item_indices
    }
}

#[derive(Debug)]
struct OpenBatch {
    key: BatchKeyV2,
    indices: Vec<usize>,
    bounds: Vec<Rect>,
    union_bounds: Rect,
}

impl OpenBatch {
    fn intersects(&self, rect: Rect) -> bool {
        if self.union_bounds.intersect(rect).is_none() {
            return false;
        }
        self.bounds.iter().any(|b| b.intersect(rect).is_some())
    }

    fn push(&mut self, index: usize, rect: Rect) {
        self.indices.push(index);
        self.bounds.push(rect);
        let a = self.union_bounds.edges();
        let b = rect.edges();
        if let Some(merged) = Rect::from_edges(
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ) {
            self.union_bounds = merged;
        }
    }
}

/// Overlap-safe global draw-call batch planner.
///
/// Merges items sharing a [`BatchKeyV2`] across intervening batches whenever their bounding
/// rectangles do not intersect any primitive in the crossed batches, preserving 100% exact
/// painter/transparency order while eliminating draw-call fragmentation on interleaved UI cards.
#[derive(Debug, Default)]
pub struct BatchPlannerV2 {
    batches: Vec<OpenBatch>,
}

impl BatchPlannerV2 {
    /// Creates an empty reusable batch planner.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Plans draw batches for painter-ordered `(bounds, key)` items, returning minimal draw calls.
    pub fn plan(&mut self, items: &[(Rect, BatchKeyV2)]) -> Vec<PlannedBatch> {
        self.batches.clear();
        for (idx, &(rect, key)) in items.iter().enumerate() {
            let mut target_batch = None;
            // 从最后一个批次倒序寻找同键批次：遇到任何与当前图元包围盒相交的异键批次立即止步，确保严格遮挡与半透明顺序。
            for b in (0..self.batches.len()).rev() {
                if self.batches[b].key == key {
                    target_batch = Some(b);
                    break;
                }
                if self.batches[b].intersects(rect) {
                    break;
                }
            }
            if let Some(b) = target_batch {
                self.batches[b].push(idx, rect);
            } else {
                self.batches.push(OpenBatch {
                    key,
                    indices: vec![idx],
                    bounds: vec![rect],
                    union_bounds: rect,
                });
            }
        }
        self.batches
            .iter()
            .map(|b| PlannedBatch {
                key: b.key,
                item_indices: b.indices.clone(),
            })
            .collect()
    }
}

/// Three-frame ring staging belt reusing byte slabs across frames to eliminate steady-state
/// per-frame staging allocations (`GAP-ANALYSIS-V2 §14.1`).
#[derive(Debug)]
pub struct StagingRingBelt {
    slots: [Vec<u8>; 3],
    active_slot: usize,
    frame_seq: u64,
    allocations: u64,
    peak_bytes: usize,
}

impl Default for StagingRingBelt {
    fn default() -> Self {
        Self::with_slot_capacity(64 * 1024)
    }
}

impl StagingRingBelt {
    /// Creates a 3-frame staging belt pre-reserved with `initial_slot_bytes` per frame slot.
    #[must_use]
    pub fn with_slot_capacity(initial_slot_bytes: usize) -> Self {
        Self {
            slots: [
                Vec::with_capacity(initial_slot_bytes),
                Vec::with_capacity(initial_slot_bytes),
                Vec::with_capacity(initial_slot_bytes),
            ],
            active_slot: 0,
            frame_seq: 0,
            allocations: 0,
            peak_bytes: 0,
        }
    }

    /// Advances to the next ring slot for `frame_seq`, reclaiming its existing backing memory.
    pub fn begin_frame(&mut self, frame_seq: u64) {
        self.frame_seq = frame_seq;
        self.active_slot = (frame_seq as usize) % self.slots.len();
        self.slots[self.active_slot].clear();
    }

    /// Appends `bytes` into the active frame's staging slab and returns `(slot_index, byte_offset)`.
    pub fn write_slice(&mut self, bytes: &[u8]) -> (usize, usize) {
        let slot = &mut self.slots[self.active_slot];
        let cap_before = slot.capacity();
        let offset = slot.len();
        slot.extend_from_slice(bytes);
        if slot.capacity() > cap_before {
            self.allocations = self.allocations.saturating_add(1);
        }
        self.peak_bytes = self.peak_bytes.max(slot.len());
        (self.active_slot, offset)
    }

    /// Active frame slot's staged byte count.
    #[must_use]
    pub fn active_bytes(&self) -> usize {
        self.slots[self.active_slot].len()
    }

    /// Peak single-frame staged byte count observed.
    #[must_use]
    pub const fn peak_bytes(&self) -> usize {
        self.peak_bytes
    }

    /// Number of backing-vector growth reallocations since creation (should stay `0` in steady state).
    #[must_use]
    pub const fn reallocations(&self) -> u64 {
        self.allocations
    }

    /// Active frame slot's immutable staged bytes.
    #[must_use]
    pub fn active_slice(&self) -> &[u8] {
        &self.slots[self.active_slot]
    }
}

const PIPELINE_CACHE_MAGIC: &[u8; 4] = b"APXP";
const PIPELINE_CACHE_FORMAT_VERSION: u32 = 1;

/// Disk-backed shader/pipeline cache store with adapter-fingerprint and FNV-1a checksum validation
/// so warm restarts reuse compiled pipelines while corrupt or mismatched files safely miss.
#[derive(Debug, Default)]
pub struct PipelineCacheStore {
    adapter_fingerprint: u64,
    hits: u64,
    misses: u64,
}

impl PipelineCacheStore {
    /// Creates a cache store scoped to a specific GPU adapter/driver fingerprint.
    #[must_use]
    pub const fn new(adapter_fingerprint: u64) -> Self {
        Self {
            adapter_fingerprint,
            hits: 0,
            misses: 0,
        }
    }

    /// Serializes and writes `payload` with a validated header to `path`.
    ///
    /// # Errors
    /// Propagates filesystem I/O errors.
    pub fn save_to_path(&self, path: &Path, payload: &[u8]) -> std::io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let checksum = fnv1a_64(payload);
        let mut blob = Vec::with_capacity(24 + payload.len());
        blob.extend_from_slice(PIPELINE_CACHE_MAGIC);
        blob.extend_from_slice(&PIPELINE_CACHE_FORMAT_VERSION.to_le_bytes());
        blob.extend_from_slice(&self.adapter_fingerprint.to_le_bytes());
        blob.extend_from_slice(&checksum.to_le_bytes());
        blob.extend_from_slice(payload);
        fs::write(path, blob)
    }

    /// Loads and validates cached pipeline bytes from `path`, returning `None` on missing,
    /// truncated, adapter-mismatched, or checksum-corrupted files.
    pub fn load_from_path(&mut self, path: &Path) -> Option<Vec<u8>> {
        let raw = match fs::read(path) {
            Ok(data) if data.len() >= 24 => data,
            _ => {
                self.misses = self.misses.saturating_add(1);
                return None;
            }
        };
        if &raw[0..4] != PIPELINE_CACHE_MAGIC {
            self.misses = self.misses.saturating_add(1);
            return None;
        }
        let ver = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
        let fp = u64::from_le_bytes([
            raw[8], raw[9], raw[10], raw[11], raw[12], raw[13], raw[14], raw[15],
        ]);
        let stored_crc = u64::from_le_bytes([
            raw[16], raw[17], raw[18], raw[19], raw[20], raw[21], raw[22], raw[23],
        ]);
        let payload = &raw[24..];
        if ver != PIPELINE_CACHE_FORMAT_VERSION
            || fp != self.adapter_fingerprint
            || fnv1a_64(payload) != stored_crc
        {
            self.misses = self.misses.saturating_add(1);
            return None;
        }
        self.hits = self.hits.saturating_add(1);
        Some(payload.to_vec())
    }

    /// Valid cache loads.
    #[must_use]
    pub const fn hits(&self) -> u64 {
        self.hits
    }

    /// Cache misses (absent, mismatched adapter, or corrupted checksum).
    #[must_use]
    pub const fn misses(&self) -> u64 {
        self.misses
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Dirty sub-rectangle input describing newly rasterized glyphs on one atlas page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasDirtyRegion {
    page: usize,
    origin: [u32; 2],
    extent: [u32; 2],
}

impl AtlasDirtyRegion {
    /// Creates an atlas dirty region descriptor.
    #[must_use]
    pub const fn new(page: usize, origin: [u32; 2], extent: [u32; 2]) -> Self {
        Self {
            page,
            origin,
            extent,
        }
    }

    /// Target atlas page index.
    #[must_use]
    pub const fn page(self) -> usize {
        self.page
    }

    /// Sub-rectangle origin `[x, y]`.
    #[must_use]
    pub const fn origin(self) -> [u32; 2] {
        self.origin
    }

    /// Sub-rectangle extent `[width, height]`.
    #[must_use]
    pub const fn extent(self) -> [u32; 2] {
        self.extent
    }
}

/// Planned minimal sub-rectangle GPU upload for one atlas page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedAtlasUpload {
    page: usize,
    page_version: u64,
    delta: TextureDelta,
}

impl PlannedAtlasUpload {
    /// Atlas page index.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }

    /// Monotonic page revision after applying this upload.
    #[must_use]
    pub const fn page_version(&self) -> u64 {
        self.page_version
    }

    /// Tightly packed sub-rectangle [`TextureDelta`].
    #[must_use]
    pub const fn delta(&self) -> &TextureDelta {
        &self.delta
    }
}

/// Tracks glyph atlas page versions and merges per-page dirty regions into minimal [`TextureDelta`]
/// sub-rectangle uploads (uploading 0 bytes on idle frames).
#[derive(Debug, Default)]
pub struct AtlasUploadPlanner {
    page_versions: BTreeMap<usize, u64>,
    total_uploaded_bytes: u64,
}

impl AtlasUploadPlanner {
    /// Creates an empty atlas upload planner.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Merges `dirty_regions` per page into tight bounding sub-rectangles and extracts minimal
    /// [`TextureDelta`] buffers from `pages`. Idle calls (`dirty_regions.is_empty()`) upload 0 bytes.
    pub fn plan_uploads(
        &mut self,
        pages: &[&Bitmap],
        dirty_regions: &[AtlasDirtyRegion],
    ) -> Vec<PlannedAtlasUpload> {
        if dirty_regions.is_empty() {
            return Vec::new();
        }
        // 按页合并所有脏矩形为单页紧致外接框，减少每帧 write_texture 调用次数并显著低于整页重传字节数。
        let mut merged_by_page: BTreeMap<usize, [u32; 4]> = BTreeMap::new();
        for reg in dirty_regions {
            if reg.extent[0] == 0 || reg.extent[1] == 0 {
                continue;
            }
            let x0 = reg.origin[0];
            let y0 = reg.origin[1];
            let x1 = x0.saturating_add(reg.extent[0]);
            let y1 = y0.saturating_add(reg.extent[1]);
            merged_by_page
                .entry(reg.page)
                .and_modify(|b| {
                    b[0] = b[0].min(x0);
                    b[1] = b[1].min(y0);
                    b[2] = b[2].max(x1);
                    b[3] = b[3].max(y1);
                })
                .or_insert([x0, y0, x1, y1]);
        }

        let mut uploads = Vec::with_capacity(merged_by_page.len());
        for (page_idx, [x0, y0, x1, y1]) in merged_by_page {
            let Some(&bitmap) = pages.get(page_idx) else {
                continue;
            };
            let extent = [x1.saturating_sub(x0), y1.saturating_sub(y0)];
            if let Some(delta) = TextureDelta::from_bitmap(bitmap, [x0, y0], extent) {
                let ver = self.page_versions.entry(page_idx).or_insert(0);
                *ver = ver.saturating_add(1);
                self.total_uploaded_bytes = self
                    .total_uploaded_bytes
                    .saturating_add(delta.data().len() as u64);
                uploads.push(PlannedAtlasUpload {
                    page: page_idx,
                    page_version: *ver,
                    delta,
                });
            }
        }
        uploads
    }

    /// Cumulative sub-rectangle upload bytes planned.
    #[must_use]
    pub const fn total_uploaded_bytes(&self) -> u64 {
        self.total_uploaded_bytes
    }

    /// Current revision of `page`, or `0` if never uploaded.
    #[must_use]
    pub fn page_version(&self, page: usize) -> u64 {
        self.page_versions.get(&page).copied().unwrap_or(0)
    }
}
