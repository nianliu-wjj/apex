//! Scene and UI inspection query helpers for headless behavioral assertions.

use apex::components::{Role, Ui};
use apex::core::{NodeId, Point, Rect};
use apex::scene::Scene;

/// Read-only query facade inspecting mounted UI nodes, layout boxes, hit targets, and draw counts.
pub struct SceneQuery<'a> {
    ui: &'a Ui,
    scene: &'a Scene,
}

impl<'a> SceneQuery<'a> {
    /// Creates a query wrapper over a synced [`Ui`] and [`Scene`].
    #[must_use]
    pub const fn new(ui: &'a Ui, scene: &'a Scene) -> Self {
        Self { ui, scene }
    }

    /// Returns the total number of emitted scene paint items.
    #[must_use]
    pub fn paint_item_count(&self) -> usize {
        self.scene.paint_items().len()
    }

    /// Returns the resolved logical bounding box for `id`.
    #[must_use]
    pub fn bounds(&self, id: NodeId) -> Option<Rect> {
        self.ui.bounds(id)
    }

    /// Returns the semantic [`Role`] of `id`.
    #[must_use]
    pub fn role(&self, id: NodeId) -> Option<Role> {
        self.ui.role(id)
    }

    /// Returns the hit-tested node at logical point `p`.
    #[must_use]
    pub fn hit_test(&self, p: Point) -> Option<NodeId> {
        self.ui.hit_test(p)
    }

    /// Collects all mounted node ids in pre-order traversal starting from the view root.
    #[must_use]
    pub fn all_nodes(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        let Some(root) = self.ui.view() else {
            return out;
        };
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            out.push(id);
            if let Some(children) = self.ui.children(id) {
                for &child in children.iter().rev() {
                    stack.push(child);
                }
            }
        }
        out
    }

    /// Finds the first mounted node matching `role`.
    #[must_use]
    pub fn find_by_role(&self, role: Role) -> Option<NodeId> {
        self.all_nodes()
            .into_iter()
            .find(|&id| self.ui.role(id) == Some(role))
    }

    /// Finds the first mounted node whose accessible name or static text equals `expected`.
    #[must_use]
    pub fn find_by_label(&self, expected: &str) -> Option<NodeId> {
        self.all_nodes()
            .into_iter()
            .find(|&id| self.ui.label(id) == Some(expected))
    }
}
