use std::path::Path;

use apex::core::{NodeId, Point};

use crate::components::{Element, Ui};

/// A notification from an external file drag. Paths are opaque, untrusted input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileDrag<'a> {
    /// One file is hovering over the target.
    Hovered(&'a Path),
    /// One file was dropped on the target.
    Dropped(&'a Path),
    /// Hover ended without a drop on this target.
    Left,
}

pub(crate) type FileHandler = Box<dyn Fn(FileDrag<'_>)>;

impl Element {
    /// Accepts external file drag notifications. No path is opened by Apex.
    /// Backends without a drag position deliver only to an opted-in view or active modal root.
    pub fn on_file_drag(mut self, handler: impl Fn(FileDrag<'_>) + 'static) -> Self {
        self.handlers.file_drag = Some(Box::new(handler));
        self
    }
}

impl Ui {
    /// Routes a file drag. With a position, the nearest enabled handler along the
    /// clipped hit path wins; without one, only the active root can receive the path.
    /// Returns whether a handler was called. A drop ends hover without a second `Left`.
    pub fn file_drag(&mut self, event: FileDrag<'_>, position: Option<Point>) -> bool {
        let target = if event == FileDrag::Left {
            None
        } else {
            self.file_drop_target(position)
        };
        let previous = self.file_hover.take();
        if matches!(event, FileDrag::Hovered(_)) {
            self.file_hover = target;
        }
        let left = previous != target && self.notify_file_drag(previous, FileDrag::Left);
        left | self.notify_file_drag(target, event)
    }

    fn file_drop_target(&self, position: Option<Point>) -> Option<NodeId> {
        let root = self.focus_trap().or_else(|| self.view())?;
        let mut current = match position {
            Some(point) => self.hit_test(point)?,
            None => root,
        };
        loop {
            let node = self.nodes.get(&current)?;
            if !node.disabled
                && node.handlers.file_drag.is_some()
                && self.visible_bounds(current).is_some()
            {
                return Some(current);
            }
            if current == root {
                return None;
            }
            current = node.parent?;
        }
    }

    fn notify_file_drag(&self, target: Option<NodeId>, event: FileDrag<'_>) -> bool {
        let Some(handler) = target
            .and_then(|id| self.nodes.get(&id))
            .and_then(|node| node.handlers.file_drag.as_ref())
        else {
            return false;
        };
        handler(event);
        true
    }
}
