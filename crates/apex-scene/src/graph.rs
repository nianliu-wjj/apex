use apex_core::{NodeId, Rect};
use slotmap::SlotMap;
use thiserror::Error;

use crate::Primitive;

/// Display properties of a retained node. Geometry is in window-logical pixels.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Node {
    /// The node's draw command, or `None` for a group.
    pub draw: Option<Primitive>,
    /// An additional rectangular clip for the node and its descendants.
    pub clip: Option<Rect>,
    /// Paint layer; higher layers cover lower layers. This is not inherited.
    pub layer: i32,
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
    /// A move would make a node a descendant of itself.
    #[error("Moving {0:?} would create a cycle.")]
    Cycle(NodeId),
}

/// A draw command with its effective clip, after scene traversal.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintItem {
    /// Source node identity.
    pub id: NodeId,
    /// Layer used for sorting.
    pub layer: i32,
    /// Effective clipping rectangle, or no clip.
    pub clip: Option<Rect>,
    /// Primitive to render.
    pub draw: Primitive,
}

#[derive(Debug)]
struct Entry {
    node: Node,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
}

/// A retained scene with generational node identities and deterministic painter's order.
///
/// ```
/// use apex_scene::{Node, Scene};
///
/// let mut scene = Scene::default();
/// let root = scene.insert(None, Node::default())?;
/// let child = scene.insert(Some(root), Node::default())?;
/// scene.remove(root)?;
/// assert!(scene.get(child).is_none());
/// # Ok::<(), apex_scene::SceneError>(())
/// ```
#[derive(Debug, Default)]
pub struct Scene {
    entries: SlotMap<NodeId, Entry>,
    roots: Vec<NodeId>,
    changes: Vec<SceneChange>,
}

impl Scene {
    /// Appends a node to its parent's children, or to the root list.
    /// # Errors
    /// Returns [`SceneError::Missing`] if the parent is stale.
    pub fn insert(&mut self, parent: Option<NodeId>, node: Node) -> Result<NodeId, SceneError> {
        self.siblings(parent)?;
        let id = self.entries.insert(Entry {
            node,
            parent,
            children: Vec::new(),
        });
        self.siblings_mut(parent)?.push(id);
        self.changes.push(SceneChange::Insert { id, parent });
        Ok(id)
    }

    /// Returns the properties of a live node.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.entries.get(id).map(|entry| &entry.node)
    }

    /// Changes a live node's paint properties in place, ignoring equal replacements.
    /// # Errors
    /// Returns [`SceneError::Missing`] if `id` is stale.
    pub fn update(&mut self, id: NodeId, node: Node) -> Result<(), SceneError> {
        let entry = self.entries.get_mut(id).ok_or(SceneError::Missing(id))?;
        if entry.node != node {
            entry.node = node;
            self.changes.push(SceneChange::Update(id));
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
            self.changes.push(SceneChange::Move { id, parent, after });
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
            self.entries.remove(current);
            self.changes.push(SceneChange::Remove(current));
        }
        Ok(())
    }

    /// Consumes the accumulated change log so subsequent readers only see later mutations.
    pub fn take_changes(&mut self) -> Vec<SceneChange> {
        std::mem::take(&mut self.changes)
    }

    /// Visits visible primitives in layer order, preserving tree order within each layer.
    #[must_use]
    pub fn paint_items(&self) -> Vec<PaintItem> {
        let mut stack: Vec<_> = self.roots.iter().rev().map(|id| (*id, None)).collect();
        let mut items = Vec::new();
        while let Some((id, inherited)) = stack.pop() {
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
            if let Some(draw) = &entry.node.draw {
                items.push(PaintItem {
                    id,
                    layer: entry.node.layer,
                    clip,
                    draw: draw.clone(),
                });
            }
            stack.extend(entry.children.iter().rev().map(|id| (*id, clip)));
        }
        items.sort_by_key(|item| item.layer);
        items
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
