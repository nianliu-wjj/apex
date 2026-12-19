//! Retained [`CanvasScene`] with AABB spatial hit testing and transactional undo/redo history.

use crate::core::Rgba;

use crate::canvas::path::{FillRule, Path, PathPoint, contains_point, flatten_path};
use crate::canvas::transform::Transform2D;

/// Unique identifier for a node inside a [`CanvasScene`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CanvasNodeId(u64);

impl CanvasNodeId {
    /// Returns the raw monotonic id.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Fill and stroke styling for a vector [`CanvasNode`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintStyle {
    fill: Option<Rgba>,
    stroke: Option<Rgba>,
    stroke_width: f32,
    fill_rule: FillRule,
    /// 填充色来自 `currentColor`（而非显式颜色），着色时应跟随主题替换。
    current_fill: bool,
    /// 描边色来自 `currentColor`。
    current_stroke: bool,
}

impl PaintStyle {
    /// Creates a solid fill style.
    #[must_use]
    pub const fn fill(color: Rgba) -> Self {
        Self {
            fill: Some(color),
            stroke: None,
            stroke_width: 0.0,
            fill_rule: FillRule::NonZero,
            current_fill: false,
            current_stroke: false,
        }
    }

    /// Creates a style with no fill (stroke-only shapes, or `fill="none"`).
    #[must_use]
    pub const fn no_fill() -> Self {
        Self {
            fill: None,
            stroke: None,
            stroke_width: 0.0,
            fill_rule: FillRule::NonZero,
            current_fill: false,
            current_stroke: false,
        }
    }

    /// Adds a stroke color and width.
    #[must_use]
    pub const fn with_stroke(mut self, color: Rgba, width: f32) -> Self {
        self.stroke = Some(color);
        self.stroke_width = width;
        self
    }

    /// Sets the fill rule.
    #[must_use]
    pub const fn with_fill_rule(mut self, rule: FillRule) -> Self {
        self.fill_rule = rule;
        self
    }

    /// 标记填充色来自 `currentColor`。
    #[must_use]
    pub const fn with_current_fill(mut self, current: bool) -> Self {
        self.current_fill = current;
        self
    }

    /// 标记描边色来自 `currentColor`。
    #[must_use]
    pub const fn with_current_stroke(mut self, current: bool) -> Self {
        self.current_stroke = current;
        self
    }

    /// Fill color if present.
    #[must_use]
    pub const fn fill_color(self) -> Option<Rgba> {
        self.fill
    }

    /// Stroke color if present.
    #[must_use]
    pub const fn stroke_color(self) -> Option<Rgba> {
        self.stroke
    }

    /// Stroke width in logical pixels.
    #[must_use]
    pub const fn stroke_width(self) -> f32 {
        self.stroke_width
    }

    /// Fill winding rule.
    #[must_use]
    pub const fn fill_rule(self) -> FillRule {
        self.fill_rule
    }

    /// 填充色是否来自 `currentColor`。
    #[must_use]
    pub const fn fill_is_current(self) -> bool {
        self.current_fill
    }

    /// 描边色是否来自 `currentColor`。
    #[must_use]
    pub const fn stroke_is_current(self) -> bool {
        self.current_stroke
    }
}

/// One vector drawing node stored inside a [`CanvasScene`].
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasNode {
    id: CanvasNodeId,
    label: String,
    path: Path,
    style: PaintStyle,
    transform: Transform2D,
}

impl CanvasNode {
    /// Node identifier.
    #[must_use]
    pub const fn id(&self) -> CanvasNodeId {
        self.id
    }

    /// Optional semantic label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Vector geometry path.
    #[must_use]
    pub const fn path(&self) -> &Path {
        &self.path
    }

    /// Visual paint style.
    #[must_use]
    pub const fn style(&self) -> PaintStyle {
        self.style
    }

    /// Local 2D affine transform.
    #[must_use]
    pub const fn transform(&self) -> Transform2D {
        self.transform
    }
}

#[derive(Debug, Clone)]
enum UndoAction {
    Added(CanvasNodeId),
    Removed(usize, CanvasNode),
}

/// Retained 2D vector scene supporting spatial hit testing, incremental validation, and undo/redo.
#[derive(Debug, Default, Clone)]
pub struct CanvasScene {
    nodes: Vec<CanvasNode>,
    next_id: u64,
    undo: Vec<UndoAction>,
    redo: Vec<UndoAction>,
    generation: u64,
}

impl CanvasScene {
    /// Creates an empty vector canvas scene.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a node and records an undoable transaction.
    pub fn add_node(
        &mut self,
        label: impl Into<String>,
        path: Path,
        style: PaintStyle,
        transform: Transform2D,
    ) -> CanvasNodeId {
        self.next_id = self.next_id.saturating_add(1);
        let id = CanvasNodeId(self.next_id);
        self.nodes.push(CanvasNode {
            id,
            label: label.into(),
            path,
            style,
            transform,
        });
        self.undo.push(UndoAction::Added(id));
        self.redo.clear();
        self.generation = self.generation.saturating_add(1);
        #[cfg(feature = "logging")]
        crate::log::trace!(target: "apex.canvas", node_id = id.raw(), "canvas node added");
        id
    }

    /// Removes the node matching `id` and records an undoable transaction.
    pub fn remove_node(&mut self, id: CanvasNodeId) -> bool {
        let Some(pos) = self.nodes.iter().position(|n| n.id == id) else {
            return false;
        };
        let removed = self.nodes.remove(pos);
        self.undo.push(UndoAction::Removed(pos, removed));
        self.redo.clear();
        self.generation = self.generation.saturating_add(1);
        true
    }

    /// Undoes the most recent scene mutation.
    pub fn undo(&mut self) -> bool {
        let Some(action) = self.undo.pop() else {
            return false;
        };
        match action {
            UndoAction::Added(id) => {
                if let Some(pos) = self.nodes.iter().position(|n| n.id == id) {
                    let removed = self.nodes.remove(pos);
                    self.redo.push(UndoAction::Removed(pos, removed));
                }
            }
            UndoAction::Removed(pos, node) => {
                let id = node.id;
                let idx = pos.min(self.nodes.len());
                self.nodes.insert(idx, node);
                self.redo.push(UndoAction::Added(id));
            }
        }
        self.generation = self.generation.saturating_add(1);
        true
    }

    /// Re-applies the most recently undone scene mutation.
    pub fn redo(&mut self) -> bool {
        let Some(action) = self.redo.pop() else {
            return false;
        };
        match action {
            UndoAction::Removed(pos, node) => {
                let id = node.id;
                let idx = pos.min(self.nodes.len());
                self.nodes.insert(idx, node);
                self.undo.push(UndoAction::Added(id));
            }
            UndoAction::Added(id) => {
                if let Some(pos) = self.nodes.iter().position(|n| n.id == id) {
                    let removed = self.nodes.remove(pos);
                    self.undo.push(UndoAction::Removed(pos, removed));
                }
            }
        }
        self.generation = self.generation.saturating_add(1);
        true
    }

    /// Returns the topmost node whose transformed path contains `point` (reverse painter's order).
    #[must_use]
    pub fn hit_test(&self, point: PathPoint) -> Option<CanvasNodeId> {
        for node in self.nodes.iter().rev() {
            let flat: Vec<PathPoint> = flatten_path(node.path.verbs(), 0.5)
                .into_iter()
                .map(|p| {
                    let (x, y) = node.transform.apply(*p.x(), *p.y());
                    PathPoint::new(x, y)
                })
                .collect();
            if contains_point(&flat, point, node.style.fill_rule()) {
                return Some(node.id);
            }
        }
        None
    }

    /// Returns all nodes in painter's order.
    #[must_use]
    pub fn nodes(&self) -> &[CanvasNode] {
        &self.nodes
    }

    /// Monotonic generation counter incremented on each scene change.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }
}
