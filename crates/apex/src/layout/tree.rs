use std::collections::{HashMap, HashSet};

use apex::core::{NodeId, Rect};
use taffy::style::{LengthPercentage, LengthPercentageAuto};
use taffy::tree::TraversePartialTree;
use taffy::{TaffyError, TaffyTree, compute_leaf_layout};
use thiserror::Error;

use crate::layout::{AvailableSpace, Size, Style};

/// Intrinsic size and optional first vertical baseline of a leaf's content box.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct Measurement {
    size: Size<f32>,
    baseline: Option<f32>,
}

/// A layout operation could not be applied.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum LayoutError {
    /// The supplied identity has not been registered, or has been removed.
    #[error("Layout node is absent: {0:?}.")]
    Missing(NodeId),
    /// The identity is already registered.
    #[error("Layout node already exists: {0:?}.")]
    Duplicate(NodeId),
    /// Only non-root leaves can be removed.
    #[error("Cannot remove layout root or non-leaf: {0:?}.")]
    NotRemovable(NodeId),
    /// The order is not a permutation of the parent's current children.
    #[error("The requested layout order is not a permutation of the current siblings.")]
    InvalidOrder,
    /// Definite available space must be finite and non-negative.
    #[error("Invalid definite layout extent: {0}.")]
    InvalidExtent(f32),
    /// The underlying layout engine rejected the operation.
    #[error(transparent)]
    Engine(#[from] TaffyError),
}

/// Summary of a single-frame multi-pass convergent layout run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConvergenceReport {
    passes: u32,
    converged: bool,
}

impl ConvergenceReport {
    /// Number of layout passes executed in this frame.
    #[must_use]
    pub const fn passes(self) -> u32 {
        self.passes
    }

    /// Whether the layout stabilized without needing another discard pass.
    #[must_use]
    pub const fn converged(self) -> bool {
        self.converged
    }
}

/// One retained layout tree keyed by the same identities as a single scene.
///
/// Coordinates stay fractional until [`Self::snapped_rect`] is requested. Content
/// changes are explicitly invalidated so cached measurements can survive other edits.
#[derive(Debug)]
pub struct LayoutTree {
    tree: TaffyTree<NodeId>,
    nodes: HashMap<NodeId, taffy::NodeId>,
    root_id: NodeId,
    root: taffy::NodeId,
    computed_space: Option<Size<AvailableSpace>>,
    relayout_boundaries: HashSet<NodeId>,
    fixed_roots: HashSet<NodeId>,
    dirty_boundaries: HashSet<NodeId>,
    boundary_locations: HashMap<taffy::NodeId, taffy::Point<f32>>,
    needs_full_layout: bool,
    last_pass_nodes: usize,
}

impl LayoutTree {
    /// Creates a tree with a scene node as its root.
    /// # Errors
    /// Returns an error if the layout engine rejects the root.
    pub fn new(id: NodeId, style: Style) -> Result<Self, LayoutError> {
        let mut tree = TaffyTree::new();
        tree.disable_rounding();
        let root = tree.new_leaf_with_context(style, id)?;
        Ok(Self {
            tree,
            nodes: HashMap::from([(id, root)]),
            root_id: id,
            root,
            computed_space: None,
            relayout_boundaries: HashSet::new(),
            fixed_roots: HashSet::new(),
            dirty_boundaries: HashSet::new(),
            boundary_locations: HashMap::new(),
            needs_full_layout: true,
            last_pass_nodes: 0,
        })
    }

    /// Appends a scene node under a registered layout parent.
    /// # Errors
    /// Returns an error if the parent is missing or the child identity is already present.
    pub fn append(&mut self, parent: NodeId, id: NodeId, style: Style) -> Result<(), LayoutError> {
        let parent = self.raw(parent)?;
        if self.nodes.contains_key(&id) {
            return Err(LayoutError::Duplicate(id));
        }
        let node = self.tree.new_leaf_with_context(style, id)?;
        self.tree.add_child(parent, node)?;
        self.nodes.insert(id, node);
        self.computed_space = None;
        self.needs_full_layout = true;
        Ok(())
    }

    /// Marks or unmarks `id` as a relayout boundary whose internal invalidations do not escape to
    /// ancestors or sibling subtrees when its outer box size is already known.
    /// # Errors
    /// Returns an error if `id` is absent.
    pub fn set_relayout_boundary(&mut self, id: NodeId, enabled: bool) -> Result<(), LayoutError> {
        let _ = self.raw(id)?;
        if enabled {
            self.relayout_boundaries.insert(id);
        } else {
            self.relayout_boundaries.remove(&id);
            self.dirty_boundaries.remove(&id);
        }
        Ok(())
    }

    /// Registers a viewport root without changing its logical/Taffy parent.
    /// Its authored style must use `Position::Fixed` and viewport-sized dimensions.
    /// # Errors
    /// Returns an error if `id` is absent.
    pub fn set_fixed_root(&mut self, id: NodeId, enabled: bool) -> Result<(), LayoutError> {
        let raw = self.raw(id)?;
        let changed = if enabled {
            self.fixed_roots.insert(id)
        } else {
            self.fixed_roots.remove(&id)
        };
        if changed {
            self.tree.mark_dirty(raw)?;
            self.needs_full_layout = true;
            self.computed_space = None;
        }
        Ok(())
    }

    /// Computes an attached fixed subtree against the actual viewport.
    /// # Errors
    /// Returns an error for an absent node or invalid available space.
    pub fn compute_fixed(
        &mut self,
        id: NodeId,
        viewport: Size<AvailableSpace>,
        mut measure: impl FnMut(NodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Measurement>,
    ) -> Result<(), LayoutError> {
        validate_space(viewport)?;
        let raw = self.raw(id)?;
        self.tree
            .compute_layout_with_measure(raw, viewport, |input, _, id, style| {
                measure_leaf(input, id, style, &mut measure)
            })?;
        self.boundary_locations.remove(&raw);
        Ok(())
    }

    fn compute_fixed_roots(
        &mut self,
        viewport: Size<AvailableSpace>,
        measure: &mut impl FnMut(NodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Measurement>,
    ) -> Result<(), LayoutError> {
        // Parent fixed roots first; a nested root's viewport solution must be last.
        let mut roots: Vec<_> = self.fixed_roots.iter().copied().collect();
        roots.sort_by_key(|id| {
            let mut depth = 0;
            let mut parent = self.nodes.get(id).and_then(|raw| self.tree.parent(*raw));
            while let Some(raw) = parent {
                depth += 1;
                parent = self.tree.parent(raw);
            }
            depth
        });
        for id in roots {
            self.compute_fixed(id, viewport, &mut *measure)?;
        }
        Ok(())
    }

    /// Returns whether `id` is registered as an isolated relayout boundary.
    #[must_use]
    pub fn is_relayout_boundary(&self, id: NodeId) -> bool {
        self.relayout_boundaries.contains(&id)
    }

    /// Removes a non-root leaf. Remove descendants before their parents.
    /// # Errors
    /// Returns an error if the node is missing, is the root, or has children.
    pub fn remove_leaf(&mut self, id: NodeId) -> Result<(), LayoutError> {
        let node = self.raw(id)?;
        if node == self.root || self.tree.child_count(node) != 0 {
            return Err(LayoutError::NotRemovable(id));
        }
        self.tree.remove(node)?;
        self.nodes.remove(&id);
        self.fixed_roots.remove(&id);
        self.relayout_boundaries.remove(&id);
        self.dirty_boundaries.remove(&id);
        self.computed_space = None;
        self.needs_full_layout = true;
        Ok(())
    }

    /// Reorders a parent's existing children without invalidating their identities.
    /// # Errors
    /// Returns an error if a node is absent or the order is not a permutation.
    pub fn reorder_children(&mut self, id: NodeId, order: &[NodeId]) -> Result<(), LayoutError> {
        let parent = self.raw(id)?;
        let current = self.tree.children(parent)?;
        let order = order
            .iter()
            .map(|id| self.raw(*id))
            .collect::<Result<Vec<_>, _>>()?;
        if current != order {
            let mut required: HashSet<_> = current.iter().copied().collect();
            if order.len() != current.len() || !order.iter().all(|id| required.remove(id)) {
                return Err(LayoutError::InvalidOrder);
            }
            self.tree.set_children(parent, &order)?;
            self.computed_space = None;
            self.needs_full_layout = true;
        }
        Ok(())
    }

    /// Replaces the node's style, invalidating layout only when it differs.
    /// # Errors
    /// Returns an error if the node is missing.
    pub fn set_style(&mut self, id: NodeId, style: Style) -> Result<(), LayoutError> {
        let node = self.raw(id)?;
        if self.tree.style(node)? != &style {
            self.tree.set_style(node, style)?;
            self.record_invalidation(id);
        }
        Ok(())
    }

    /// Invalidates a node whose intrinsic content changed and its dependent ancestors up to the
    /// nearest relayout boundary.
    /// # Errors
    /// Returns an error if the node is missing.
    pub fn invalidate(&mut self, id: NodeId) -> Result<(), LayoutError> {
        self.tree.mark_dirty(self.raw(id)?)?;
        self.record_invalidation(id);
        Ok(())
    }

    /// Computes layout or reuses the current solution when neither the tree nor space changed.
    ///
    /// The callback receives known content dimensions and the available content space.
    /// Return `None` for ordinary leaves; their intrinsic content is empty. Use finite,
    /// non-negative measured dimensions, and call [`Self::invalidate`] when they change.
    /// # Errors
    /// Returns an error if a definite available extent is negative or non-finite.
    pub fn compute(
        &mut self,
        space: Size<AvailableSpace>,
        mut measure: impl FnMut(NodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Measurement>,
    ) -> Result<(), LayoutError> {
        validate_space(space)?;
        // Mutations clear the space or enqueue dirty boundaries, so stale sizes are never reused.
        if !self.needs_full_layout
            && self.dirty_boundaries.is_empty()
            && self.computed_space == Some(space)
        {
            self.last_pass_nodes = 0;
            return Ok(());
        }
        self.computed_space = None;
        self.tree
            .compute_layout_with_measure(self.root, space, |input, _, id, style| {
                measure_leaf(input, id, style, &mut measure)
            })?;
        self.computed_space = Some(space);
        self.needs_full_layout = false;
        self.dirty_boundaries.clear();
        self.boundary_locations.clear();
        self.compute_fixed_roots(space, &mut measure)?;
        self.last_pass_nodes = self.nodes.len();
        Ok(())
    }

    /// Runs incremental subtree-only layout when all pending invalidations are enclosed inside
    /// previously laid-out relayout boundaries, returning the number of nodes laid out.
    /// # Errors
    /// Returns an error if `space` is invalid or the underlying layout engine fails.
    pub fn compute_incremental(
        &mut self,
        space: Size<AvailableSpace>,
        mut measure: impl FnMut(NodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Measurement>,
    ) -> Result<usize, LayoutError> {
        validate_space(space)?;
        if !self.needs_full_layout
            && self.computed_space == Some(space)
            && !self.dirty_boundaries.is_empty()
        {
            let boundaries: Vec<NodeId> = self.dirty_boundaries.drain().collect();
            let mut visited = 0usize;
            for boundary_id in boundaries {
                let raw_boundary = self.raw(boundary_id)?;
                // 边界节点保持其既定外框尺寸与相对父偏移，仅对其内部子树重新求解，不触及兄弟节点。
                let prev_layout = *self.tree.layout(raw_boundary)?;
                let saved_location = self
                    .boundary_locations
                    .get(&raw_boundary)
                    .copied()
                    .unwrap_or(prev_layout.location);
                let boundary_space = Size {
                    width: AvailableSpace::Definite(prev_layout.size.width),
                    height: AvailableSpace::Definite(prev_layout.size.height),
                };
                self.tree.compute_layout_with_measure(
                    raw_boundary,
                    boundary_space,
                    |input, _, id, style| measure_leaf(input, id, style, &mut measure),
                )?;
                self.boundary_locations.insert(raw_boundary, saved_location);
                visited += self.subtree_node_count(raw_boundary);
            }
            self.compute_fixed_roots(space, &mut measure)?;
            self.last_pass_nodes = visited;
            return Ok(visited);
        }
        self.compute(space, measure)?;
        Ok(self.last_pass_nodes)
    }

    /// Executes up to `max_passes` layout passes in a single frame until `should_discard` returns
    /// `false`, enabling content-driven sizing to stabilize without a one-frame flash.
    /// # Errors
    /// Returns an error if any layout pass fails.
    pub fn compute_convergent(
        &mut self,
        space: Size<AvailableSpace>,
        max_passes: u32,
        mut measure: impl FnMut(NodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Measurement>,
        mut should_discard: impl FnMut(&mut Self, u32) -> bool,
    ) -> Result<ConvergenceReport, LayoutError> {
        let limit = max_passes.max(1);
        for pass in 1..=limit {
            self.compute(space, &mut measure)?;
            if !should_discard(self, pass) {
                return Ok(ConvergenceReport {
                    passes: pass,
                    converged: true,
                });
            }
            // 请求同帧重排时标记下一趟重算，避免读到旧解。
            self.needs_full_layout = true;
        }
        Ok(ConvergenceReport {
            passes: limit,
            converged: false,
        })
    }

    /// Number of nodes laid out during the most recent layout pass.
    #[must_use]
    pub const fn last_pass_nodes(&self) -> usize {
        self.last_pass_nodes
    }

    fn record_invalidation(&mut self, id: NodeId) {
        if self.computed_space.is_none() || self.needs_full_layout || id == self.root_id {
            self.needs_full_layout = true;
            self.computed_space = None;
            return;
        }
        // 自底向上查找最近的 relayout boundary；边界节点本身样式改变仍可能影响父级尺寸，故仅从父链查找。
        let mut cursor = self
            .nodes
            .get(&id)
            .copied()
            .and_then(|raw| self.tree.parent(raw));
        while let Some(raw_parent) = cursor {
            if let Some(&parent_id) = self.tree.get_node_context(raw_parent)
                && self.relayout_boundaries.contains(&parent_id)
            {
                self.dirty_boundaries.insert(parent_id);
                return;
            }
            cursor = self.tree.parent(raw_parent);
        }
        self.needs_full_layout = true;
        self.computed_space = None;
    }

    fn subtree_node_count(&self, root: taffy::NodeId) -> usize {
        let mut stack = vec![root];
        let mut count = 0usize;
        while let Some(node) = stack.pop() {
            count += 1;
            if let Ok(children) = self.tree.children(node) {
                stack.extend(children);
            }
        }
        count
    }

    /// Returns the node's nonempty window-relative border box after layout.
    /// Returns `None` for hidden, stale or not yet laid out nodes.
    #[must_use]
    pub fn rect(&self, id: NodeId) -> Option<Rect> {
        self.computed_space?;
        let node = self.raw(id).ok()?;
        let layout = self.tree.layout(node).ok()?;
        let loc = self
            .boundary_locations
            .get(&node)
            .copied()
            .unwrap_or(layout.location);
        let (mut x, mut y) = (loc.x, loc.y);
        let mut parent = (!self.fixed_roots.contains(&id))
            .then(|| self.tree.parent(node))
            .flatten();
        while let Some(id) = parent {
            let layout = self.tree.layout(id).ok()?;
            let ploc = self
                .boundary_locations
                .get(&id)
                .copied()
                .unwrap_or(layout.location);
            x += ploc.x;
            y += ploc.y;
            let fixed = self
                .tree
                .get_node_context(id)
                .is_some_and(|id| self.fixed_roots.contains(id));
            parent = if fixed { None } else { self.tree.parent(id) };
        }
        Rect::from_xywh(x, y, layout.size.width, layout.size.height)
    }

    /// Returns the laid-out border-box size without converting to absolute coordinates.
    /// Returns `None` if the node is missing or layout is stale.
    #[must_use]
    pub fn size(&self, id: NodeId) -> Option<Size<f32>> {
        self.computed_space?;
        Some(self.tree.layout(self.raw(id).ok()?).ok()?.size)
    }

    /// Returns the window-relative content box, excluding padding and border.
    #[must_use]
    pub fn content_rect(&self, id: NodeId) -> Option<Rect> {
        let [left, top, right, bottom] = self.rect(id)?.edges();
        let layout = self.tree.layout(self.raw(id).ok()?).ok()?;
        Rect::from_edges(
            left + layout.padding.left + layout.border.left,
            top + layout.padding.top + layout.border.top,
            right - layout.padding.right - layout.border.right,
            bottom - layout.padding.bottom - layout.border.bottom,
        )
    }

    /// Returns the box with each edge snapped to the physical pixel grid, still in logical units.
    /// Returns `None` for an invalid scale or when snapping eliminates the box.
    #[must_use]
    pub fn snapped_rect(&self, id: NodeId, scale: f32) -> Option<Rect> {
        if !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let [left, top, right, bottom] = self
            .rect(id)?
            .edges()
            .map(|edge| (edge * scale).round() / scale);
        Rect::from_edges(left, top, right, bottom)
    }

    fn raw(&self, id: NodeId) -> Result<taffy::NodeId, LayoutError> {
        self.nodes.get(&id).copied().ok_or(LayoutError::Missing(id))
    }
}

fn validate_space(space: Size<AvailableSpace>) -> Result<(), LayoutError> {
    for axis in [space.width, space.height] {
        if let AvailableSpace::Definite(value) = axis
            && (!value.is_finite() || value < 0.0)
        {
            return Err(LayoutError::InvalidExtent(value));
        }
    }
    Ok(())
}

fn measure_leaf(
    input: taffy::LayoutInput,
    id: Option<&mut NodeId>,
    style: &Style,
    measure: &mut impl FnMut(NodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Measurement>,
) -> taffy::LayoutOutput {
    let mut baseline = None;
    let mut output = compute_leaf_layout(
        input,
        style,
        |_, _| 0.0,
        |known, available| {
            let Some(result) = id.and_then(|id| measure(*id, known, available)) else {
                return known.unwrap_or(Size::ZERO);
            };
            baseline = result.baseline;
            known.unwrap_or(result.size)
        },
    );
    output.baselines.first = baseline.map(|value| {
        let width = input.parent_size.width.unwrap_or(0.0);
        value + inset(style.padding.top, width) + inset(style.border.top, width)
    });
    output
}

fn inset(length: LengthPercentage, available_width: f32) -> f32 {
    LengthPercentageAuto::from(length)
        .resolve_to_option(available_width, |_, _| 0.0)
        .unwrap_or(0.0)
}
