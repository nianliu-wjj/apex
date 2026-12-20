use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::ops::Range;

use crate::core::{NodeId, Rect};
use slotmap::SlotMap;
use thiserror::Error;

use crate::scene::{BlendMode, DamageTracker, LayerSpec, Primitive, Quad};

/// Display properties of a retained node. Geometry is in window-logical pixels.
#[derive(Debug, Default, Clone, PartialEq, apex_macros::Getter, apex_macros::Setter)]
pub struct Node {
    draw: Option<Primitive>,
    clip: Option<Rect>,
    layer: i32,
    layer_spec: Option<LayerSpec>,
    stacking_scope: bool,
}

impl Node {
    /// Creates a node descriptor from its draw primitive, optional clip, and layer order.
    #[must_use]
    pub const fn with_all(draw: Option<Primitive>, clip: Option<Rect>, layer: i32) -> Self {
        Self {
            draw,
            clip,
            layer,
            layer_spec: None,
            stacking_scope: false,
        }
    }

    /// Attaches a draw primitive to this node descriptor.
    #[must_use]
    pub fn with_draw(mut self, draw: Option<Primitive>) -> Self {
        self.draw = draw;
        self
    }

    /// Attaches an additional rectangular clip to this node descriptor.
    #[must_use]
    pub const fn with_clip(mut self, clip: Option<Rect>) -> Self {
        self.clip = clip;
        self
    }

    /// Sets the non-inherited paint layer for this node descriptor.
    #[must_use]
    pub const fn with_layer(mut self, layer: i32) -> Self {
        self.layer = layer;
        self
    }

    /// Keeps all descendant paint layers inside one atomic external layer group.
    /// The group's external order is this node's `layer`; descendant layers remain local.
    #[must_use]
    pub const fn with_stacking_scope(mut self, enabled: bool) -> Self {
        self.stacking_scope = enabled;
        self
    }

    /// Attaches an inherited compositing [`LayerSpec`] (group opacity, blend mode, backdrop blur).
    #[must_use]
    pub const fn with_layer_spec(mut self, spec: Option<LayerSpec>) -> Self {
        self.layer_spec = spec;
        self
    }
}

/// An ordered scene mutation, delivered once by [`Scene::take_changes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SceneChange {
    /// A node was added at the end of its parent's children or the root list.
    Insert {
        /// New node.
        id: NodeId,
        /// Its parent, or `None` for a root.
        parent: Option<NodeId>,
    },
    /// A node was removed. Descendants are reported before their parent.
    Remove(NodeId),
    /// A node's paint properties changed.
    Update(NodeId),
    /// A subtree moved to another position, with identities unchanged.
    Move {
        /// Root of the moved subtree.
        id: NodeId,
        /// New parent, or `None` for a root.
        parent: Option<NodeId>,
        /// Preceding sibling, or `None` for the first position.
        after: Option<NodeId>,
    },
}

/// An operation could not be performed without breaking the scene tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum SceneError {
    /// The specified node or parent does not exist in this scene.
    #[error("Scene node is absent: {0:?}.")]
    Missing(NodeId),
    /// The requested position is not a sibling other than the moved node.
    #[error("Scene node is not a valid preceding sibling: {0:?}.")]
    InvalidSibling(NodeId),
    /// The order is not a permutation of the current siblings.
    #[error("The requested scene order is not a permutation of the current siblings.")]
    InvalidOrder,
    /// A move would make a node a descendant of itself.
    #[error("Moving {0:?} would create a cycle.")]
    Cycle(NodeId),
}

/// Primitive category participating in interleaved draw batching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BatchKind {
    /// SDF rounded/feathered rectangle.
    Quad,
    /// Textured image or glyph mask quad.
    Image,
    /// Triangulated vector polygon path.
    Path,
    /// Custom render callback (never merged across distinct callback draws).
    Callback,
}

/// Five-tuple batching key `(layer, kind, clip_bits, texture_id, blend)` preserving painter's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, apex_macros::Getter)]
pub struct BatchKey {
    layer: i32,
    kind: BatchKind,
    clip_bits: Option<[u32; 4]>,
    texture_id: u64,
    blend: BlendMode,
}

/// Contiguous slice of [`PaintItem`]s that can be submitted in a single GPU draw batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaintBatch {
    key: BatchKey,
    start: usize,
    end: usize,
}

impl PaintBatch {
    /// Batch compatibility key shared by every item in this slice.
    #[must_use]
    pub const fn key(&self) -> BatchKey {
        self.key
    }

    /// Half-open index range into the ordered `PaintItem` slice.
    #[must_use]
    pub const fn range(&self) -> Range<usize> {
        self.start..self.end
    }
}

/// A draw command with its effective clip and optional inherited compositing layer spec.
#[derive(Debug, Clone, PartialEq, apex_macros::Getter, apex_macros::Setter)]
pub struct PaintItem {
    id: NodeId,
    layer: i32,
    clip: Option<Rect>,
    draw: Primitive,
    layer_spec: Option<LayerSpec>,
}

impl PaintItem {
    /// Creates a [`PaintItem`] with default (no offscreen compositing) layer spec.
    #[must_use]
    pub const fn with_all(id: NodeId, layer: i32, clip: Option<Rect>, draw: Primitive) -> Self {
        Self {
            id,
            layer,
            clip,
            draw,
            layer_spec: None,
        }
    }

    /// Attaches an effective compositing [`LayerSpec`] to this paint item.
    #[must_use]
    pub const fn with_layer_spec(mut self, spec: Option<LayerSpec>) -> Self {
        self.layer_spec = spec;
        self
    }
}

/// Reusable traversal scratch buffer for zero-allocation steady-frame [`Scene::collect_paint_items_with_scratch`].
#[derive(Debug, Default)]
pub struct PaintScratch {
    stack: Vec<(NodeId, Option<Rect>, Option<LayerSpec>)>,
}

impl PaintScratch {
    /// Creates a pre-allocated traversal scratch buffer.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            stack: Vec::with_capacity(capacity),
        }
    }

    /// Current stack capacity (used by steady-frame zero-reallocation assertions).
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.stack.capacity()
    }
}

#[derive(Debug)]
struct Entry {
    node: Node,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    source_order: Option<(NodeId, u64)>,
}

#[derive(Debug)]
struct QuadBatch {
    clip: Rect,
    quads: Vec<Quad>,
}

/// A retained scene with generational node identities and deterministic painter's order.
///
/// ```
/// use apex_base::scene::{Node, Scene};
///
/// let mut scene = Scene::default();
/// let root = scene.insert(None, Node::default())?;
/// let child = scene.insert(Some(root), Node::default())?;
/// scene.remove(root)?;
/// assert!(scene.get(child).is_none());
/// # Ok::<(), apex_base::scene::SceneError>(())
/// ```
#[derive(Debug, Default)]
pub struct Scene {
    entries: SlotMap<NodeId, Entry>,
    roots: Vec<NodeId>,
    changes: Vec<SceneChange>,
    revision: u64,
    damage: DamageTracker,
    quad_batches: HashMap<NodeId, QuadBatch>,
    stacking_scopes: HashSet<NodeId>,
    source_orders: HashSet<NodeId>,
}

impl Scene {
    /// Appends a node to its parent's children, or to the root list.
    /// # Errors
    /// Returns [`SceneError::Missing`] if the parent is stale.
    pub fn insert(&mut self, parent: Option<NodeId>, node: Node) -> Result<NodeId, SceneError> {
        self.siblings(parent)?;
        record_damage(&mut self.damage, node.draw());
        let scope = node.stacking_scope;
        let id = self.entries.insert(Entry {
            node,
            parent,
            children: Vec::new(),
            source_order: None,
        });
        if scope {
            self.stacking_scopes.insert(id);
            self.damage.mark_full();
        }
        self.siblings_mut(parent)?.push(id);
        self.record(SceneChange::Insert { id, parent });
        Ok(id)
    }

    /// Appends a drop shadow node under `parent`, recording 3-sigma expanded damage automatically.
    /// # Errors
    /// Returns [`SceneError::Missing`] if `parent` is stale.
    pub fn insert_shadow(
        &mut self,
        parent: Option<NodeId>,
        shadow: crate::scene::ShadowQuad,
    ) -> Result<NodeId, SceneError> {
        self.insert(parent, Node::default().with_draw(Some(shadow.into())))
    }

    /// Returns the properties of a live node.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.entries.get(id).map(|entry| &entry.node)
    }

    /// Returns the actual retained parent of a live node (or None for a root/absent node).
    #[must_use]
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.entries.get(id).and_then(|entry| entry.parent)
    }

    /// Sets a logical source position within `anchor` while retaining the actual visual parent.
    /// Scope collection consumes this position; ordinary scenes keep their existing tree order.
    /// # Errors
    /// Returns an error for absent `id` or `anchor`.
    pub fn set_source_order(
        &mut self,
        id: NodeId,
        order: Option<(NodeId, u64)>,
    ) -> Result<(), SceneError> {
        if let Some((anchor, _)) = order {
            self.entry(anchor)?;
        }
        let entry = self.entries.get_mut(id).ok_or(SceneError::Missing(id))?;
        if entry.source_order != order {
            entry.source_order = order;
            if order.is_some() {
                self.source_orders.insert(id);
            } else {
                self.source_orders.remove(&id);
            }
            self.damage.mark_full();
            self.record(SceneChange::Update(id));
        }
        Ok(())
    }

    /// Changes a live node's paint properties in place, ignoring equal replacements.
    /// # Errors
    /// Returns [`SceneError::Missing`] if `id` is stale.
    pub fn update(&mut self, id: NodeId, node: Node) -> Result<(), SceneError> {
        let entry = self.entries.get_mut(id).ok_or(SceneError::Missing(id))?;
        if entry.node != node {
            if entry.node.stacking_scope != node.stacking_scope {
                if node.stacking_scope {
                    self.stacking_scopes.insert(id);
                } else {
                    self.stacking_scopes.remove(&id);
                }
            }
            if entry.node.clip != node.clip
                || entry.node.layer_spec != node.layer_spec
                || entry.node.stacking_scope != node.stacking_scope
                || (node.stacking_scope && entry.node.layer != node.layer)
            {
                self.damage.mark_full();
            } else {
                record_damage(&mut self.damage, entry.node.draw());
                record_damage(&mut self.damage, node.draw());
            }
            entry.node = node;
            self.record(SceneChange::Update(id));
        }
        Ok(())
    }

    /// Replaces a clipped sequence of quads drawn after the node's primitive and before its children.
    /// An empty sequence or absent clip clears the batch. Nonempty updates reuse its backing buffer.
    /// # Errors
    /// Returns [`SceneError::Missing`] if `id` is stale.
    pub fn set_quads(
        &mut self,
        id: NodeId,
        clip: Option<Rect>,
        quads: impl IntoIterator<Item = Quad>,
    ) -> Result<(), SceneError> {
        self.entry(id)?;
        let mut quads = quads.into_iter();
        let old = self.quad_batches.get(&id).map(|batch| batch.clip);
        let mut new = None;
        if let Some((clip, first)) = clip.zip(quads.next()) {
            let batch = self.quad_batches.entry(id).or_insert_with(|| QuadBatch {
                clip,
                quads: Vec::new(),
            });
            batch.clip = clip;
            batch.quads.clear();
            batch.quads.push(first);
            batch.quads.extend(quads);
            new = Some(clip);
        } else {
            self.quad_batches.remove(&id);
        }
        if old.is_some() || new.is_some() {
            self.damage.record_change(old, new, 0.0);
            self.record(SceneChange::Update(id));
        }
        Ok(())
    }

    /// Moves a subtree after `after`, or to the first position when `after` is `None`.
    /// # Errors
    /// Returns an error for a stale identity, invalid preceding sibling or cycle.
    pub fn move_after(
        &mut self,
        id: NodeId,
        parent: Option<NodeId>,
        after: Option<NodeId>,
    ) -> Result<(), SceneError> {
        let old_parent = self.entry(id)?.parent;
        let siblings = self.siblings(parent)?;
        let mut index = match after {
            Some(after) if after != id => siblings
                .iter()
                .position(|node| *node == after)
                .map(|index| index + 1)
                .ok_or(SceneError::InvalidSibling(after))?,
            Some(after) => return Err(SceneError::InvalidSibling(after)),
            None => 0,
        };
        let mut ancestor = parent;
        while let Some(candidate) = ancestor {
            if candidate == id {
                return Err(SceneError::Cycle(id));
            }
            ancestor = self.entry(candidate)?.parent;
        }
        let previous = self.unlink(old_parent, id)?;
        if old_parent == parent && previous < index {
            index -= 1;
        }
        self.siblings_mut(parent)?.insert(index, id);
        if let Some(entry) = self.entries.get_mut(id) {
            entry.parent = parent;
        }
        if old_parent != parent || previous != index {
            self.record(SceneChange::Move { id, parent, after });
        }
        Ok(())
    }

    /// Reorders existing siblings without changing their identities or parents.
    /// # Errors
    /// Returns an error for a missing parent or an invalid permutation.
    pub fn reorder_children(
        &mut self,
        parent: Option<NodeId>,
        order: &[NodeId],
    ) -> Result<(), SceneError> {
        let current = self.siblings(parent)?;
        if current == order {
            return Ok(());
        }
        let mut required: HashSet<_> = current.iter().copied().collect();
        if order.len() != current.len() || !order.iter().all(|id| required.remove(id)) {
            return Err(SceneError::InvalidOrder);
        }
        self.siblings_mut(parent)?.copy_from_slice(order);
        let mut after = None;
        for &id in order {
            self.record(SceneChange::Move { id, parent, after });
            after = Some(id);
        }
        Ok(())
    }

    /// Removes a node and all descendants without invalidating other identities.
    /// # Errors
    /// Returns [`SceneError::Missing`] if `id` is stale.
    pub fn remove(&mut self, id: NodeId) -> Result<(), SceneError> {
        let parent = self.entry(id)?.parent;
        self.unlink(parent, id)?;
        let mut preorder = vec![id];
        let mut index = 0;
        while let Some(&current) = preorder.get(index) {
            preorder.extend_from_slice(&self.entry(current)?.children);
            index += 1;
        }
        for current in preorder.into_iter().rev() {
            self.source_orders.remove(&current);
            if self.stacking_scopes.remove(&current) {
                self.damage.mark_full();
            }
            if let Some(entry) = self.entries.remove(current) {
                record_damage(&mut self.damage, entry.node.draw());
            }
            if let Some(batch) = self.quad_batches.remove(&current) {
                self.damage.record_change(Some(batch.clip), None, 0.0);
            }
            self.record(SceneChange::Remove(current));
        }
        Ok(())
    }

    /// Mutation token for testing whether this scene changed during an operation.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Consumes the accumulated change log so subsequent readers only see later mutations.
    pub fn take_changes(&mut self) -> Vec<SceneChange> {
        std::mem::take(&mut self.changes)
    }

    /// Visits visible primitives in layer order, preserving tree order within each layer.
    #[must_use]
    pub fn paint_items(&self) -> Vec<PaintItem> {
        let mut items = Vec::new();
        self.collect_paint_items(&mut items);
        items
    }

    /// Replaces `items` with the scene's painter-ordered primitives, reusing `items`'s allocation.
    pub fn collect_paint_items(&self, items: &mut Vec<PaintItem>) {
        let mut scratch = PaintScratch::default();
        self.collect_paint_items_with_scratch(items, &mut scratch);
    }

    /// Replaces `items` with the scene's painter-ordered primitives while reusing BOTH `items` and
    /// `scratch` traversal buffers (zero heap allocation on steady frames without stacking scopes or explicit source ordering).
    /// Scope scenes allocate temporary ordered groups for atomic subtree ordering.
    pub fn collect_paint_items_with_scratch(
        &self,
        items: &mut Vec<PaintItem>,
        scratch: &mut PaintScratch,
    ) {
        items.clear();
        if !self.stacking_scopes.is_empty() || !self.source_orders.is_empty() {
            let mut culled = 0;
            let positions = self.scene_positions();
            items.extend(self.collect_stacking_context(
                &self.roots,
                None,
                None,
                None,
                None,
                None,
                &positions,
                &mut culled,
            ));
            return;
        }
        scratch.stack.clear();
        scratch
            .stack
            .extend(self.roots.iter().rev().map(|id| (*id, None, None)));
        while let Some((id, inherited_clip, inherited_layer)) = scratch.stack.pop() {
            let Some(entry) = self.entries.get(id) else {
                continue;
            };
            let clip = match (inherited_clip, entry.node.clip) {
                (Some(parent), Some(local)) => {
                    let Some(intersection) = local.intersect(parent) else {
                        continue;
                    };
                    Some(intersection)
                }
                (inherited, local) => local.or(inherited),
            };
            let layer_spec = compose_layer_spec(inherited_layer, entry.node.layer_spec);
            if let Some(draw) = &entry.node.draw {
                items.push(PaintItem {
                    id,
                    layer: entry.node.layer,
                    clip,
                    draw: draw.clone(),
                    layer_spec,
                });
            }
            self.collect_quads(id, clip, layer_spec, entry.node.layer, None, items);
            scratch.stack.extend(
                entry
                    .children
                    .iter()
                    .rev()
                    .map(|id| (*id, clip, layer_spec)),
            );
        }
        items.sort_by_key(|item| item.layer);
    }

    /// Collects visible primitives clipped against `viewport`, skipping offscreen subtrees and
    /// primitives and returning the number of culled primitives.
    pub fn collect_paint_items_culled(&self, viewport: Rect, items: &mut Vec<PaintItem>) -> usize {
        items.clear();
        let mut culled = 0usize;
        if !self.stacking_scopes.is_empty() || !self.source_orders.is_empty() {
            let positions = self.scene_positions();
            items.extend(self.collect_stacking_context(
                &self.roots,
                None,
                None,
                Some(viewport),
                None,
                None,
                &positions,
                &mut culled,
            ));
            return culled;
        }
        let mut stack: Vec<_> = self
            .roots
            .iter()
            .rev()
            .map(|id| (*id, None, None))
            .collect();
        while let Some((id, inherited, inherited_layer)) = stack.pop() {
            let Some(entry) = self.entries.get(id) else {
                continue;
            };
            let clip = match (inherited, entry.node.clip) {
                (Some(parent), Some(local)) => {
                    let Some(intersection) = local.intersect(parent) else {
                        continue;
                    };
                    Some(intersection)
                }
                (inherited, local) => local.or(inherited),
            };
            let layer_spec = compose_layer_spec(inherited_layer, entry.node.layer_spec);
            // 若当前子树裁剪框完全落在视口外，则直接整棵子树剪枝。
            if let Some(c) = clip
                && c.intersect(viewport).is_none()
            {
                culled += usize::from(entry.node.draw.is_some());
                if let Some(batch) = self.quad_batches.get(&id) {
                    culled += batch.quads.len();
                }
                continue;
            }
            if let Some(draw) = &entry.node.draw {
                let effective_clip = clip.map_or(Some(viewport), |c| c.intersect(viewport));
                if let Some(vis_clip) = effective_clip
                    && primitive_intersects(draw, vis_clip)
                {
                    items.push(PaintItem {
                        id,
                        layer: entry.node.layer,
                        clip,
                        draw: draw.clone(),
                        layer_spec,
                    });
                } else {
                    culled += 1;
                }
            }
            culled += self.collect_quads(
                id,
                clip,
                layer_spec,
                entry.node.layer,
                Some(viewport),
                items,
            );
            stack.extend(
                entry
                    .children
                    .iter()
                    .rev()
                    .map(|id| (*id, clip, layer_spec)),
            );
        }
        items.sort_by_key(|item| item.layer);
        culled
    }

    /// A stacking context is a list of atomic units. Ordinary nodes contribute
    /// their local-layer primitive units; nested scopes contribute one complete
    /// internally ordered unit at their external layer. Stable sorting preserves
    /// source order at equal z. Neither a large local z nor negative z escapes.
    fn scene_positions(&self) -> HashMap<NodeId, usize> {
        let mut positions = HashMap::with_capacity(self.entries.len());
        let mut stack: Vec<_> = self.roots.iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            positions.insert(id, positions.len());
            if let Some(entry) = self.entries.get(id) {
                stack.extend(entry.children.iter().rev().copied());
            }
        }
        positions
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "one traversal carries visual and logical ordering contexts"
    )]
    fn collect_stacking_context(
        &self,
        roots: &[NodeId],
        inherited_clip: Option<Rect>,
        inherited_layer: Option<LayerSpec>,
        viewport: Option<Rect>,
        scope_root: Option<NodeId>,
        inherited_source: Option<(NodeId, u64)>,
        positions: &HashMap<NodeId, usize>,
        culled: &mut usize,
    ) -> Vec<PaintItem> {
        let mut units = Vec::new();
        let mut stack: Vec<_> = roots
            .iter()
            .rev()
            .map(|id| (*id, inherited_clip, inherited_layer, inherited_source))
            .collect();
        while let Some((id, inherited, inherited_layer, inherited_source)) = stack.pop() {
            let Some(entry) = self.entries.get(id) else {
                continue;
            };
            let source = entry.source_order.or(inherited_source);
            let visual_position = positions[&id];
            let source_key =
                source.map_or((visual_position, 0, visual_position), |(anchor, order)| {
                    (
                        positions.get(&anchor).copied().unwrap_or(visual_position),
                        order,
                        visual_position,
                    )
                });
            if entry.node.stacking_scope && Some(id) != scope_root {
                let group = self.collect_stacking_context(
                    &[id],
                    inherited,
                    inherited_layer,
                    viewport,
                    Some(id),
                    source,
                    positions,
                    culled,
                );
                if !group.is_empty() {
                    units.push((entry.node.layer, source_key, group));
                }
                continue;
            }
            let clip = match (inherited, entry.node.clip) {
                (Some(parent), Some(local)) => {
                    let Some(clip) = parent.intersect(local) else {
                        continue;
                    };
                    Some(clip)
                }
                (parent, local) => local.or(parent),
            };
            let layer_spec = compose_layer_spec(inherited_layer, entry.node.layer_spec);
            if let Some(viewport) = viewport
                && clip.is_some_and(|clip| clip.intersect(viewport).is_none())
            {
                *culled += usize::from(entry.node.draw.is_some())
                    + self
                        .quad_batches
                        .get(&id)
                        .map_or(0, |batch| batch.quads.len());
                continue;
            }
            let layer = if Some(id) == scope_root {
                0
            } else {
                entry.node.layer
            };
            let mut local = Vec::new();
            if let Some(draw) = &entry.node.draw {
                let visible = viewport.is_none_or(|viewport| {
                    clip.map_or(Some(viewport), |clip| clip.intersect(viewport))
                        .is_some_and(|clip| primitive_intersects(draw, clip))
                });
                if visible {
                    local.push(PaintItem {
                        id,
                        layer,
                        clip,
                        draw: draw.clone(),
                        layer_spec,
                    });
                } else {
                    *culled += 1;
                }
            }
            *culled += self.collect_quads(id, clip, layer_spec, layer, viewport, &mut local);
            if !local.is_empty() {
                units.push((layer, source_key, local));
            }
            stack.extend(
                entry
                    .children
                    .iter()
                    .rev()
                    .map(|id| (*id, clip, layer_spec, source)),
            );
        }
        units.sort_by_key(|unit| (unit.0, unit.1));
        units.into_iter().flat_map(|unit| unit.2).collect()
    }

    fn collect_quads(
        &self,
        id: NodeId,
        clip: Option<Rect>,
        layer_spec: Option<LayerSpec>,
        layer: i32,
        viewport: Option<Rect>,
        items: &mut Vec<PaintItem>,
    ) -> usize {
        if self.quad_batches.is_empty() {
            return 0;
        }
        let Some(batch) = self.quad_batches.get(&id) else {
            return 0;
        };
        let Some(clip) = clip.map_or(Some(batch.clip), |parent| parent.intersect(batch.clip))
        else {
            return batch.quads.len();
        };
        let visible = viewport.map_or(Some(clip), |viewport| clip.intersect(viewport));
        let before = items.len();
        if let Some(visible) = visible {
            items.extend(
                batch
                    .quads
                    .iter()
                    .filter(|quad| {
                        viewport.is_none() || quad_paint_bounds(quad).intersect(visible).is_some()
                    })
                    .map(|quad| PaintItem {
                        id,
                        layer,
                        clip: Some(clip),
                        draw: Primitive::Quad(quad.clone()),
                        layer_spec,
                    }),
            );
        }
        batch.quads.len() - (items.len() - before)
    }

    /// 采集当前场景绘制列表并执行反向不透明矩形遮挡剔除（`cpui.render.cover-next-frame`）。
    ///
    /// 若上层存在完全不透明、无圆角、无离屏特效的实色矩形，覆盖在其正下方的同层/底层矩形将被剔除。
    #[must_use]
    pub fn paint_items_with_occlusion(&self) -> Vec<PaintItem> {
        let raw = self.paint_items();
        let mut occluders: Vec<Rect> = Vec::new();
        let mut keep = vec![true; raw.len()];
        for idx in (0..raw.len()).rev() {
            let item = &raw[idx];
            let bounds = match item.draw() {
                Primitive::Quad(q) => Some(q.bounds()),
                Primitive::Image(img) => Some(img.bounds()),
                _ => None,
            };
            if let Some(b) = bounds {
                let effective = item.clip().map_or(Some(b), |c| c.intersect(b));
                if let Some(eff) = effective {
                    let [el, et, er, eb] = eff.edges();
                    let occluded = occluders.iter().any(|occ| {
                        let [ol, ot, or, ob] = occ.edges();
                        el >= ol && et >= ot && er <= or && eb <= ob
                    });
                    if occluded {
                        keep[idx] = false;
                        continue;
                    }
                    // 仅当本图元为完全不透明、无圆角、无模糊/混合的实色矩形时加入遮挡集合。
                    if let Primitive::Quad(q) = item.draw()
                        && let crate::scene::Fill::Solid(rgba) = q.fill()
                        && *rgba.alpha() == 255
                        && q.radius() <= 0.0
                        && item.layer_spec().is_none()
                    {
                        occluders.push(eff);
                    }
                }
            }
        }
        raw.into_iter()
            .zip(keep)
            .filter_map(|(item, k)| k.then_some(item))
            .collect()
    }

    /// Partitions an ordered `PaintItem` list into contiguous draw batches while preserving exact
    /// interleaved occlusion order across quads, images, paths, and custom callbacks.
    #[must_use]
    pub fn plan_batches(items: &[PaintItem]) -> Vec<PaintBatch> {
        let mut batches: Vec<PaintBatch> = Vec::new();
        for (idx, item) in items.iter().enumerate() {
            let key = batch_key_for(item);
            let mergeable = key.kind != BatchKind::Callback;
            if mergeable
                && let Some(last) = batches.last_mut()
                && last.key == key
            {
                last.end = idx + 1;
                continue;
            }
            batches.push(PaintBatch {
                key,
                start: idx,
                end: idx + 1,
            });
        }
        batches
    }

    /// Damage accumulated since the last successfully rendered frame.
    #[must_use]
    pub const fn damage(&self) -> &DamageTracker {
        &self.damage
    }

    /// Clears accumulated damage after rendering; independent of the change log.
    pub fn clear_damage(&mut self) {
        self.damage.clear();
    }

    fn record(&mut self, change: SceneChange) {
        if matches!(change, SceneChange::Move { .. }) {
            self.damage.mark_full();
        }
        self.changes.push(change);
        self.revision = self.revision.wrapping_add(1);
    }

    fn entry(&self, id: NodeId) -> Result<&Entry, SceneError> {
        self.entries.get(id).ok_or(SceneError::Missing(id))
    }

    fn siblings(&self, parent: Option<NodeId>) -> Result<&[NodeId], SceneError> {
        match parent {
            None => Ok(&self.roots),
            Some(id) => Ok(&self.entry(id)?.children),
        }
    }

    fn siblings_mut(&mut self, parent: Option<NodeId>) -> Result<&mut Vec<NodeId>, SceneError> {
        match parent {
            None => Ok(&mut self.roots),
            Some(id) => self
                .entries
                .get_mut(id)
                .map(|entry| &mut entry.children)
                .ok_or(SceneError::Missing(id)),
        }
    }

    fn unlink(&mut self, parent: Option<NodeId>, id: NodeId) -> Result<usize, SceneError> {
        let siblings = self.siblings_mut(parent)?;
        let index = siblings
            .iter()
            .position(|node| *node == id)
            .ok_or(SceneError::Missing(id))?;
        siblings.remove(index);
        Ok(index)
    }
}

fn compose_layer_spec(parent: Option<LayerSpec>, local: Option<LayerSpec>) -> Option<LayerSpec> {
    match (parent, local) {
        (None, None) => None,
        (Some(p), None) => Some(p),
        (None, Some(l)) => Some(l),
        (Some(p), Some(l)) => {
            let opacity = (p.opacity() * l.opacity()).clamp(0.0, 1.0);
            let blend = if l.blend() != BlendMode::Normal {
                l.blend()
            } else {
                p.blend()
            };
            let blur = p.backdrop_blur().max(l.backdrop_blur());
            let clip = match (p.clip(), l.clip()) {
                (Some(a), Some(b)) => a.intersect(b),
                (a, b) => a.or(b),
            };
            Some(
                LayerSpec::new()
                    .with_opacity(opacity)
                    .with_blend(blend)
                    .with_backdrop_blur(blur)
                    .with_clip(clip),
            )
        }
    }
}

fn record_damage(damage: &mut DamageTracker, draw: &Option<Primitive>) {
    match draw {
        Some(Primitive::Quad(quad)) => {
            let [l, t, r, b] = quad.bounds().edges();
            let pad = quad.feather();
            if let Some(bounds) = Rect::from_edges(l - pad, t - pad, r + pad, b + pad) {
                damage.record_change(Some(bounds), None, 0.0);
            } else {
                damage.mark_full();
            }
        }
        Some(Primitive::Shadow(shadow)) => {
            damage.record_change(Some(shadow.expanded_bounds()), None, 0.0);
        }
        Some(Primitive::Image(image)) => damage.record_change(Some(image.bounds()), None, 0.0),
        Some(Primitive::Callback(callback)) => {
            damage.record_change(Some(callback.bounds()), None, 0.0);
        }
        // shortcut: changing paths redraws the whole scene, until stroke extents are shared.
        Some(Primitive::Path(_)) => damage.mark_full(),
        None => {}
    }
}

fn quad_paint_bounds(quad: &Quad) -> Rect {
    let [l, t, r, b] = quad.bounds().edges();
    let pad = quad.feather() + 1.0;
    Rect::from_edges(l - pad, t - pad, r + pad, b + pad).unwrap_or(quad.bounds())
}

fn primitive_intersects(draw: &Primitive, viewport: Rect) -> bool {
    let bounds = match draw {
        Primitive::Quad(q) => quad_paint_bounds(q),
        Primitive::Shadow(s) => s.expanded_bounds(),
        Primitive::Image(img) => img.bounds(),
        Primitive::Path(p) => {
            let [l, t, r, b] = p.bounds().edges();
            let pad = p.stroke().map_or(1.0, |s| s.width() * 0.5 + 1.0);
            Rect::from_edges(l - pad, t - pad, r + pad, b + pad).unwrap_or(p.bounds())
        }
        Primitive::Callback(cb) => cb.bounds(),
    };
    bounds.intersect(viewport).is_some()
}

fn batch_key_for(item: &PaintItem) -> BatchKey {
    let clip_bits = item.clip.map(|r| r.edges().map(f32::to_bits));
    let (kind, texture_id) = match &item.draw {
        Primitive::Quad(_) | Primitive::Shadow(_) => (BatchKind::Quad, 0),
        Primitive::Image(img) => {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            img.bitmap().hash(&mut hasher);
            (BatchKind::Image, hasher.finish())
        }
        Primitive::Path(_) => (BatchKind::Path, 0),
        Primitive::Callback(cb) => (BatchKind::Callback, cb.id()),
    };
    BatchKey {
        layer: item.layer,
        kind,
        clip_bits,
        texture_id,
        blend: BlendMode::Normal,
    }
}
