use std::collections::{HashMap, HashSet};

use apex_core::{NodeId, Rect};
use taffy::style::{LengthPercentage, LengthPercentageAuto};
use taffy::tree::TraversePartialTree;
use taffy::{TaffyError, TaffyTree, compute_leaf_layout};
use thiserror::Error;

use crate::{AvailableSpace, Size, Style};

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

/// One retained layout tree keyed by the same identities as a single scene.
///
/// Coordinates stay fractional until [`Self::snapped_rect`] is requested. Content
/// changes are explicitly invalidated so cached measurements can survive other edits.
#[derive(Debug)]
pub struct LayoutTree {
    tree: TaffyTree<NodeId>,
    nodes: HashMap<NodeId, taffy::NodeId>,
    root: taffy::NodeId,
    computed_space: Option<Size<AvailableSpace>>,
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
            root,
            computed_space: None,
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
        Ok(())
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
        self.computed_space = None;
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
            self.computed_space = None;
        }
        Ok(())
    }

    /// Invalidates a node whose intrinsic content changed and its dependent ancestors.
    /// # Errors
    /// Returns an error if the node is missing.
    pub fn invalidate(&mut self, id: NodeId) -> Result<(), LayoutError> {
        self.tree.mark_dirty(self.raw(id)?)?;
        self.computed_space = None;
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
        for axis in [space.width, space.height] {
            if let AvailableSpace::Definite(value) = axis
                && (!value.is_finite() || value < 0.0)
            {
                return Err(LayoutError::InvalidExtent(value));
            }
        }
        // Mutations clear the space, so this exact key never reuses stale intrinsic sizes.
        if self.computed_space == Some(space) {
            return Ok(());
        }
        self.computed_space = None;
        self.tree
            .compute_layout_with_measure(self.root, space, |input, _, id, style| {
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
            })?;
        self.computed_space = Some(space);
        Ok(())
    }

    /// Returns the node's nonempty window-relative border box after layout.
    /// Returns `None` for hidden, stale or not yet laid out nodes.
    #[must_use]
    pub fn rect(&self, id: NodeId) -> Option<Rect> {
        if self.computed_space.is_none() {
            return None;
        }
        let node = self.raw(id).ok()?;
        let layout = self.tree.layout(node).ok()?;
        let (mut x, mut y) = (layout.location.x, layout.location.y);
        let mut parent = self.tree.parent(node);
        while let Some(id) = parent {
            let layout = self.tree.layout(id).ok()?;
            x += layout.location.x;
            y += layout.location.y;
            parent = self.tree.parent(id);
        }
        Rect::from_xywh(x, y, layout.size.width, layout.size.height)
    }

    /// Returns the laid-out border-box size without converting to absolute coordinates.
    /// Returns `None` if the node is missing or layout is stale.
    #[must_use]
    pub fn size(&self, id: NodeId) -> Option<Size<f32>> {
        if self.computed_space.is_none() {
            return None;
        }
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

fn inset(length: LengthPercentage, available_width: f32) -> f32 {
    LengthPercentageAuto::from(length)
        .resolve_to_option(available_width, |_, _| 0.0)
        .unwrap_or(0.0)
}
