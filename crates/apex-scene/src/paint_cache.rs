//! V5 view-level paint reuse (`PaintCache` / `reuse_paint`), multi-buffer age-aware damage
//! with content hashing, repaint-only frame state, and stable named hit-testing tree
//! (GAP-ANALYSIS-V2 §18.10 & §18.17).

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;

use apex_core::{NodeId, Point, Rect};

use crate::{DamageTracker, PaintItem};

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
    /// Creates a swapchain damage ring storing up to `max_age` frames (`>= 1`).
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
        if self.history.len() == self.max_age {
            let _ = self.history.pop_front();
        }
        self.history
            .push_back((tracker.rects().to_vec(), tracker.is_full_redraw()));
        true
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
