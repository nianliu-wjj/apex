//! Drag operation state machine (`Idle -> Pending -> Dragging -> Dropping`) and typed payloads.

use std::time::Instant;

use apex::core::{Point, Rect};

/// Lifecycle state of an in-flight drag-and-drop operation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DragStatus {
    /// No active or pending drag.
    #[default]
    Idle,
    /// Pointer pressed on a drag source; awaiting [`crate::runtime::dnd::Activation`] threshold.
    Pending,
    /// Active drag in progress; visual transform follows pointer/keyboard without relayout.
    Dragging,
    /// Drop committed; settling animation playing back to final destination.
    Dropping,
}

/// Typed drag payload paired with a semantic kind string for [`crate::runtime::dnd::Accept`] filtering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragPayload {
    kind: String,
    value: String,
}

impl DragPayload {
    /// Creates a payload with semantic `kind` (e.g. `"card"`, `"file"`) and string `value`.
    #[must_use]
    pub fn new(kind: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            value: value.into(),
        }
    }

    /// Semantic payload category checked against drop target `Accept` filters.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Opaque application payload value.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// Mutable state of the currently active drag session.
#[derive(Debug, Clone)]
pub struct DragOperation {
    status: DragStatus,
    source_id: Option<u64>,
    target_id: Option<u64>,
    origin: Point,
    position: Point,
    started_at: Option<Instant>,
    source_rect: Option<Rect>,
    payload: Option<DragPayload>,
}

impl Default for DragOperation {
    fn default() -> Self {
        Self {
            status: DragStatus::Idle,
            source_id: None,
            target_id: None,
            origin: Point::default(),
            position: Point::default(),
            started_at: None,
            source_rect: None,
            payload: None,
        }
    }
}

impl DragOperation {
    /// Current lifecycle state.
    #[must_use]
    pub const fn status(&self) -> DragStatus {
        self.status
    }

    /// Active drag source entity id, if any.
    #[must_use]
    pub const fn source(&self) -> Option<u64> {
        self.source_id
    }

    /// Currently hovered/colliding drop target entity id, if any.
    #[must_use]
    pub const fn target(&self) -> Option<u64> {
        self.target_id
    }

    /// Starting pointer/anchor coordinates.
    #[must_use]
    pub const fn origin(&self) -> Point {
        self.origin
    }

    /// Current pointer/keyboard coordinates.
    #[must_use]
    pub const fn position(&self) -> Point {
        self.position
    }

    /// Raw displacement `position - origin` before modifiers.
    #[must_use]
    pub fn delta(&self) -> Point {
        Point::new(
            *self.position.x() - *self.origin.x(),
            *self.position.y() - *self.origin.y(),
        )
    }

    /// Returns true while in `Dragging` or `Dropping`.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        matches!(self.status, DragStatus::Dragging | DragStatus::Dropping)
    }

    /// Original source bounding rectangle captured at drag start.
    #[must_use]
    pub const fn source_rect(&self) -> Option<Rect> {
        self.source_rect
    }

    /// Active drag payload, if any.
    #[must_use]
    pub const fn payload(&self) -> Option<&DragPayload> {
        self.payload.as_ref()
    }

    pub(crate) fn started_at(&self) -> Option<Instant> {
        self.started_at
    }

    pub(crate) fn begin_pending(
        &mut self,
        source_id: u64,
        source_rect: Rect,
        payload: DragPayload,
        origin: Point,
        now: Instant,
    ) {
        self.status = DragStatus::Pending;
        self.source_id = Some(source_id);
        self.target_id = None;
        self.origin = origin;
        self.position = origin;
        self.started_at = Some(now);
        self.source_rect = Some(source_rect);
        self.payload = Some(payload);
    }

    pub(crate) fn activate(&mut self) {
        self.status = DragStatus::Dragging;
    }

    pub(crate) fn set_position(&mut self, position: Point) {
        self.position = position;
    }

    pub(crate) fn set_target(&mut self, target_id: Option<u64>) {
        self.target_id = target_id;
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
#[path = "operation_tests.rs"]
mod tests;
