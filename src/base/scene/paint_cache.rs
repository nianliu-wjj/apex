//! V5 view-level paint reuse (`PaintCache` / `reuse_paint`), multi-buffer age-aware damage
//! with content hashing, repaint-only frame state, and stable named hit-testing tree
//! (GAP-ANALYSIS-V2 §18.10 & §18.17).

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;

use crate::core::{NodeId, Point, Rect};

use crate::scene::{DamageTracker, PaintItem};

/// Cached compiled paint slice belonging to one node/subtree revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaintCacheEntry {
    node: NodeId,
    revision: u64,
    clip_hash: u64,
    items: Range<usize>,
}

impl PaintCacheEntry {
    /// Cached scene node identity.
    #[must_use]
    pub const fn node(&self) -> NodeId {
        self.node
    }

    /// Revision token at which `items` were captured.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Range inside [`PaintCache`] backing storage.
    #[must_use]
    pub fn items(&self) -> Range<usize> {
        self.items.clone()
    }
}

/// Subtree-level paint item cache enabling `reuse_paint`: unchanged subtrees replay their prior
/// `PaintItem`s without rebuilding primitives or reallocating per-frame buffers.
#[derive(Debug, Default)]
pub struct PaintCache {
    storage: Vec<PaintItem>,
    entries: HashMap<NodeId, PaintCacheEntry>,
    hits: u64,
    misses: u64,
}

impl PaintCache {
    /// Creates an empty paint cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replays cached `PaintItem`s for `node` into `out` when `revision` and `clip_hash` match;
    /// otherwise invokes `emit` to rebuild only this subtree and caches the emitted slice.
    /// Returns `true` on cache hit (zero rebuild), `false` on rebuild.
    pub fn reuse_paint(
        &mut self,
        node: NodeId,
        revision: u64,
        clip_hash: u64,
        out: &mut Vec<PaintItem>,
        emit: impl FnOnce(&mut Vec<PaintItem>),
    ) -> bool {
        if let Some(entry) = self.entries.get(&node)
            && entry.revision == revision
            && entry.clip_hash == clip_hash
        {
            self.hits = self.hits.saturating_add(1);
            out.extend_from_slice(&self.storage[entry.items.clone()]);
            return true;
        }
        self.misses = self.misses.saturating_add(1);
        let before_out = out.len();
        emit(out);
        let emitted = &out[before_out..];
        let start = self.storage.len();
        self.storage.extend_from_slice(emitted);
        let end = self.storage.len();
        self.entries.insert(
            node,
            PaintCacheEntry {
                node,
                revision,
                clip_hash,
                items: start..end,
            },
        );
        false
    }

    /// Evicts cached entry for `node`.
    pub fn invalidate(&mut self, node: NodeId) {
        self.entries.remove(&node);
    }

    /// Compacts stale storage ranges while preserving live entries (call periodically after churn).
    pub fn compact(&mut self) {
        let mut next_storage = Vec::new();
        for entry in self.entries.values_mut() {
            let start = next_storage.len();
            next_storage.extend_from_slice(&self.storage[entry.items.clone()]);
            entry.items = start..next_storage.len();
        }
        self.storage = next_storage;
    }

    /// Total `reuse_paint` cache hits.
    #[must_use]
    pub const fn hits(&self) -> u64 {
        self.hits
    }

    /// Total `reuse_paint` cache misses.
    #[must_use]
    pub const fn misses(&self) -> u64 {
        self.misses
    }

    /// Inspects cached entry metadata for `node`.
    #[must_use]
    pub fn entry(&self, node: NodeId) -> Option<&PaintCacheEntry> {
        self.entries.get(&node)
    }
}

/// Multi-buffer swapchain damage tracker combining content hashing (skipping identical frames)
/// with per-frame history so double/triple-buffered surfaces (`buffer_age = 1..=3`) receive the
/// exact union of dirty rects within the 3-rectangle budget.
#[derive(Debug, Clone)]
pub struct MultiBufferDamage {
    history: VecDeque<(Vec<Rect>, bool)>,
    max_age: usize,
    last_content_hash: Option<u64>,
}

impl Default for MultiBufferDamage {
    fn default() -> Self {
        Self::new(3)
    }
}

impl MultiBufferDamage {
    /// Creates a ring storing up to `max_age` completed frames. A zero limit becomes one.
    /// Resolving an uncommitted current frame requires `age - 1` completed frames, so
    /// a four-frame ring supports age five. The legacy resolver includes `age` stored frames.
    #[must_use]
    pub fn new(max_age: usize) -> Self {
        Self {
            history: VecDeque::with_capacity(max_age.max(1)),
            max_age: max_age.max(1),
            last_content_hash: None,
        }
    }

    /// Records the frame's damage tracker and content hash. Returns `false` if the frame's content
    /// hash matches the previous frame and can be skipped entirely (zero redraw).
    pub fn commit_frame(&mut self, tracker: &DamageTracker, content_hash: u64) -> bool {
        if self.last_content_hash == Some(content_hash)
            && !tracker.is_full_redraw()
            && tracker.rects().is_empty()
        {
            return false;
        }
        self.last_content_hash = Some(content_hash);
        self.push_frame(tracker);
        true
    }

    /// Records one successfully presented frame, including an empty damage frame.
    ///
    /// No content hash or skip decision is needed. Call only after the backend accepts
    /// presentation; this also clears the legacy hash identity if the two modes are mixed.
    pub fn record_presented_frame(&mut self, tracker: &DamageTracker) {
        self.last_content_hash = None;
        self.push_frame(tracker);
    }

    /// Resolves an uncommitted current frame against the last `buffer_age - 1` completed frames.
    ///
    /// This does not mutate history. Unknown/unsupported age or missing history requests a full
    /// redraw. Unlike [`Self::resolve_for_age`], the current frame has not been recorded yet.
    #[must_use]
    pub fn resolve_with_current(
        &self,
        current: &DamageTracker,
        buffer_age: usize,
    ) -> DamageTracker {
        let mut combined = current.clone();
        let Some(missed) = buffer_age
            .checked_sub(1)
            .filter(|&missed| missed <= self.max_age && missed <= self.history.len())
        else {
            combined.mark_full();
            return combined;
        };
        for (rects, full) in self.history.iter().rev().take(missed) {
            if *full {
                combined.mark_full();
                return combined;
            }
            for &rect in rects {
                combined.record_change(Some(rect), None, 0.0);
            }
        }
        combined
    }

    fn push_frame(&mut self, tracker: &DamageTracker) {
        // Recycle the oldest three-rectangle allocation once the bounded ring is warm.
        let oldest = if self.history.len() == self.max_age {
            self.history.pop_front()
        } else {
            None
        };
        let mut rects = oldest.map_or_else(|| Vec::with_capacity(3), |(rects, _)| rects);
        rects.clear();
        rects.extend_from_slice(tracker.rects());
        self.history.push_back((rects, tracker.is_full_redraw()));
    }

    /// Computes combined damage rects required for a swapchain backbuffer of `buffer_age`.
    /// `buffer_age == 0` (fresh/unknown buffer) or exceeding tracked history promotes to full redraw.
    #[must_use]
    pub fn resolve_for_age(&self, buffer_age: usize) -> DamageTracker {
        let mut combined = DamageTracker::default();
        if buffer_age == 0 || buffer_age > self.history.len() {
            combined.mark_full();
            return combined;
        }
        for (rects, full) in self.history.iter().rev().take(buffer_age) {
            if *full {
                combined.mark_full();
                return combined;
            }
            for &rect in rects {
                combined.record_change(Some(rect), None, 0.0);
            }
        }
        combined
    }
}

/// Named hit-test target entry preserved across repaint-only frames.
#[derive(Debug, Clone, PartialEq)]
pub struct HitNode {
    id: NodeId,
    name: String,
    bounds: Rect,
    z_order: i32,
}

impl HitNode {
    /// Creates a named hit node.
    #[must_use]
    pub fn new(id: NodeId, name: impl Into<String>, bounds: Rect, z_order: i32) -> Self {
        Self {
            id,
            name: name.into(),
            bounds,
            z_order,
        }
    }

    /// Target node identity.
    #[must_use]
    pub const fn id(&self) -> NodeId {
        self.id
    }

    /// Stable symbolic hit-target name (e.g., `"toolbar.save"`).
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Logical hit rectangle.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Painting z-order used to resolve overlapping targets (higher wins).
    #[must_use]
    pub const fn z_order(&self) -> i32 {
        self.z_order
    }
}

/// Stable cross-frame named hit tree allowing after-paint pointer dispatch without layout rebuild.
#[derive(Debug, Default, Clone)]
pub struct NamedHitTree {
    nodes: Vec<HitNode>,
    index_by_name: HashMap<String, usize>,
}

impl NamedHitTree {
    /// Creates an empty hit tree.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a named hit node in place (reusing vector capacity when possible).
    pub fn upsert(&mut self, node: HitNode) {
        if let Some(&idx) = self.index_by_name.get(&node.name) {
            self.nodes[idx] = node;
        } else {
            let idx = self.nodes.len();
            self.index_by_name.insert(node.name.clone(), idx);
            self.nodes.push(node);
        }
    }

    /// Clears entries while retaining backing vector capacity for zero-allocation steady frames.
    pub fn clear_retain(&mut self) {
        self.nodes.clear();
        self.index_by_name.clear();
    }

    /// Returns the topmost hit node containing `point` (highest `z_order`, ties break by last inserted).
    #[must_use]
    pub fn hit_test(&self, point: Point) -> Option<&HitNode> {
        let mut best: Option<(usize, &HitNode)> = None;
        for (idx, node) in self.nodes.iter().enumerate() {
            if !node.bounds.contains(point) {
                continue;
            }
            let wins = match best {
                None => true,
                Some((prev_idx, prev)) => {
                    node.z_order > prev.z_order || (node.z_order == prev.z_order && idx >= prev_idx)
                }
            };
            if wins {
                best = Some((idx, node));
            }
        }
        best.map(|(_, node)| node)
    }

    /// Looks up a hit target by its stable symbolic name.
    #[must_use]
    pub fn by_name(&self, name: &str) -> Option<&HitNode> {
        let &idx = self.index_by_name.get(name)?;
        self.nodes.get(idx)
    }

    /// Number of registered hit nodes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the hit tree is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// Repaint-only frame descriptor separating paint-only animation ticks from build/layout frames.
#[derive(Debug, Default)]
pub struct RepaintFrame {
    dirty_nodes: HashSet<NodeId>,
    layout_required: bool,
    hit_tree: NamedHitTree,
}

impl RepaintFrame {
    /// Creates a clean repaint frame descriptor.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks `node` for repaint-only redraw without requesting layout.
    pub fn mark_repaint(&mut self, node: NodeId) {
        self.dirty_nodes.insert(node);
    }

    /// Escalates this frame to require full/incremental layout.
    pub const fn mark_layout_required(&mut self) {
        self.layout_required = true;
    }

    /// Returns `true` when this frame can bypass build & layout and execute repaint-only draw calls.
    #[must_use]
    pub fn is_repaint_only(&self) -> bool {
        !self.layout_required && !self.dirty_nodes.is_empty()
    }

    /// Dirty paint-only nodes queued for this frame.
    #[must_use]
    pub const fn dirty_nodes(&self) -> &HashSet<NodeId> {
        &self.dirty_nodes
    }

    /// Mutable access to the persistent named hit tree.
    pub fn hit_tree_mut(&mut self) -> &mut NamedHitTree {
        &mut self.hit_tree
    }

    /// Immutable access to the persistent named hit tree.
    #[must_use]
    pub const fn hit_tree(&self) -> &NamedHitTree {
        &self.hit_tree
    }

    /// Resets per-frame dirty flags while keeping the persistent hit tree & capacities warm.
    pub fn finish_frame(&mut self) {
        self.dirty_nodes.clear();
        self.layout_required = false;
    }
}

/// One spatial entry stored inside [`BoundsTree`] (GPUI-inspired 8-slot paged spatial R-tree).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundsEntry {
    id: NodeId,
    bounds: Rect,
    order: u32,
}

impl BoundsEntry {
    /// Entry node identity.
    #[must_use]
    pub const fn id(self) -> NodeId {
        self.id
    }

    /// Logical bounding rectangle.
    #[must_use]
    pub const fn bounds(self) -> Rect {
        self.bounds
    }

    /// Assigned painter draw order (`> any overlapped prior entry`).
    #[must_use]
    pub const fn order(self) -> u32 {
        self.order
    }
}

const BOUNDS_PAGE_SLOTS: usize = 8;

#[derive(Debug, Clone)]
struct BoundsPage {
    union: Rect,
    max_order: u32,
    entries: Vec<BoundsEntry>,
}

impl BoundsPage {
    fn new(entry: BoundsEntry) -> Self {
        let mut entries = Vec::with_capacity(BOUNDS_PAGE_SLOTS);
        entries.push(entry);
        Self {
            union: entry.bounds,
            max_order: entry.order,
            entries,
        }
    }

    fn push(&mut self, entry: BoundsEntry) {
        self.entries.push(entry);
        self.max_order = self.max_order.max(entry.order);
        let a = self.union.edges();
        let b = entry.bounds.edges();
        if let Some(merged) = Rect::from_edges(
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ) {
            self.union = merged;
        }
    }
}

/// Paged 8-slot spatial AABB tree accelerating occlusion draw-order assignment and point/rect
/// hit-testing across large retained scenes (`gpui.bounds-tree.paged-rtree`).
#[derive(Debug, Default, Clone)]
pub struct BoundsTree {
    pages: Vec<BoundsPage>,
    count: usize,
}

impl BoundsTree {
    /// Creates an empty spatial bounds tree.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts `bounds` for `id`, automatically assigning `order = max_intersecting_order + 1`
    /// so non-overlapping elements share lower draw orders for maximal GPU batching.
    pub fn insert(&mut self, id: NodeId, bounds: Rect) -> u32 {
        let order = self.max_intersecting_order(bounds).map_or(0, |o| o + 1);
        let entry = BoundsEntry { id, bounds, order };
        if let Some(last) = self.pages.last_mut()
            && last.entries.len() < BOUNDS_PAGE_SLOTS
        {
            last.push(entry);
        } else {
            self.pages.push(BoundsPage::new(entry));
        }
        self.count = self.count.saturating_add(1);
        order
    }

    /// Returns the highest draw order among all inserted bounds intersecting `rect`, or `None`.
    #[must_use]
    pub fn max_intersecting_order(&self, rect: Rect) -> Option<u32> {
        let mut max_ord: Option<u32> = None;
        for page in &self.pages {
            if let Some(cur) = max_ord
                && page.max_order <= cur
            {
                continue;
            }
            if page.union.intersect(rect).is_none() {
                continue;
            }
            for entry in &page.entries {
                if entry.bounds.intersect(rect).is_some() {
                    max_ord = Some(max_ord.map_or(entry.order, |cur| cur.max(entry.order)));
                }
            }
        }
        max_ord
    }

    /// Queries the topmost entry containing `point` (highest order wins, ties break by insertion).
    #[must_use]
    pub fn hit_test(&self, point: Point) -> Option<BoundsEntry> {
        let mut best: Option<BoundsEntry> = None;
        for page in &self.pages {
            if !page.union.contains(point) {
                continue;
            }
            for &entry in &page.entries {
                if entry.bounds.contains(point) && best.is_none_or(|prev| entry.order >= prev.order)
                {
                    best = Some(entry);
                }
            }
        }
        best
    }

    /// Clears all pages while keeping outer vector capacity warm for steady frames.
    pub fn clear(&mut self) {
        self.pages.clear();
        self.count = 0;
    }

    /// Total number of spatial entries indexed.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    /// Whether the tree contains no entries.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }
}

#[cfg(test)]
mod presented_history_allocation_tests {
    use super::*;

    #[test]
    fn completed_damage_reuses_the_warm_ring_and_rectangle_allocations() {
        let mut history = MultiBufferDamage::new(4);
        let mut damage = DamageTracker::default();
        damage.record_change(Rect::from_xywh(0.0, 0.0, 16.0, 16.0), None, 0.0);
        for _ in 0..4 {
            history.record_presented_frame(&damage);
        }
        let capacity = history.history.capacity();
        let allocations: HashSet<_> = history.history.iter().map(|(r, _)| r.as_ptr()).collect();
        assert_eq!(allocations.len(), 4);
        for frame in 0..1000 {
            if frame % 3 == 0 {
                history.record_presented_frame(&DamageTracker::default());
            } else {
                history.record_presented_frame(&damage);
            }
            assert_eq!(history.history.capacity(), capacity);
            assert_eq!(history.history.len(), 4);
            assert_eq!(
                history
                    .history
                    .iter()
                    .map(|(r, _)| r.as_ptr())
                    .collect::<HashSet<_>>(),
                allocations
            );
        }
    }
}
