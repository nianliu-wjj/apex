//! Central [`DndManager`] coordinating pointer & keyboard sensors, activation constraints,
//! modifiers, collision detection, visual feedback, and once-only drop commits.

use std::time::Instant;

use apex::core::{Point, Rect};

use crate::runtime::dnd::activation::ActivationDecision;
use crate::runtime::dnd::collision::{detect_collision, resolve_best_collision};
use crate::runtime::dnd::feedback::DragFeedback;
use crate::runtime::dnd::modifier::{DragModifier, apply_modifiers};
use crate::runtime::dnd::operation::{DragOperation, DragPayload, DragStatus};
use crate::runtime::dnd::registry::DragRegistry;

const KEYBOARD_STEP_PX: f64 = 10.0;

/// Keyboard control actions driving accessible mouse-free drag-and-drop (`docs/IMPLEMENTATION.md` §20.10.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardDragKey {
    /// `Space` or `Enter`: starts dragging the focused source, or drops onto current target.
    StartOrDrop,
    /// `Escape`: cancels the active drag and returns to origin.
    Cancel,
    /// Move upward by one keyboard step (default 10 px).
    Up,
    /// Move downward by one keyboard step (default 10 px).
    Down,
    /// Move left by one keyboard step (default 10 px).
    Left,
    /// Move right by one keyboard step (default 10 px).
    Right,
}

/// Atomic drop transaction returned exactly once when a drag lands on an accepting target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropOutcome {
    source_id: u64,
    target_id: u64,
    payload: DragPayload,
}

impl DropOutcome {
    /// Dragged source entity identifier.
    #[must_use]
    pub const fn source_id(&self) -> u64 {
        self.source_id
    }

    /// Accepting drop target entity identifier.
    #[must_use]
    pub const fn target_id(&self) -> u64 {
        self.target_id
    }

    /// Transferred drag payload.
    #[must_use]
    pub const fn payload(&self) -> &DragPayload {
        &self.payload
    }
}

/// Frame-commit synchronization barrier ensuring drop animations and measurements run only after
/// the pending layout frame has been committed, eliminating drop/layout races.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FrameCommitBarrier {
    pending_layout: bool,
    committed_frames: u64,
}

impl FrameCommitBarrier {
    /// Creates an initially settled commit barrier.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending_layout: false,
            committed_frames: 0,
        }
    }

    /// Marks that a layout mutation is awaiting the next rendered frame commit.
    pub fn mark_pending_layout(&mut self) {
        self.pending_layout = true;
    }

    /// Signals that the layout frame has been committed to the renderer.
    pub fn commit_frame(&mut self) {
        self.pending_layout = false;
        self.committed_frames = self.committed_frames.wrapping_add(1);
    }

    /// Returns whether drop animations may safely sample target geometry without racing layout.
    #[must_use]
    pub const fn is_ready_for_drop_animation(&self) -> bool {
        !self.pending_layout
    }

    /// Total committed frames observed by this barrier.
    #[must_use]
    pub const fn committed_frames(&self) -> u64 {
        self.committed_frames
    }
}

/// Top-level drag-and-drop manager integrating registry, sensors, modifiers, collisions,
/// default-on accessibility announcements, and feedback.
#[derive(Default)]
pub struct DndManager {
    registry: DragRegistry,
    operation: DragOperation,
    modifiers: Vec<DragModifier>,
    feedback: DragFeedback,
    announcements: Vec<String>,
    commit_barrier: FrameCommitBarrier,
}

impl DndManager {
    /// Creates an idle drag-and-drop manager.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a displacement constraint modifier (axis lock, grid snap, container restriction).
    pub fn add_modifier(&mut self, modifier: DragModifier) {
        self.modifiers.push(modifier);
    }

    /// Read-only access to the entity registry.
    #[must_use]
    pub const fn registry(&self) -> &DragRegistry {
        &self.registry
    }

    /// Mutable access to register/unregister drag sources and drop targets.
    pub fn registry_mut(&mut self) -> &mut DragRegistry {
        &mut self.registry
    }

    /// Current drag operation state.
    #[must_use]
    pub const fn operation(&self) -> &DragOperation {
        &self.operation
    }

    /// Current visual transform, highlight, badge, and accessibility announcement state.
    #[must_use]
    pub const fn feedback(&self) -> &DragFeedback {
        &self.feedback
    }

    /// Mutable access to tick drop/cancel settling animations.
    pub fn feedback_mut(&mut self) -> &mut DragFeedback {
        &mut self.feedback
    }

    /// Handles a primary pointer press on candidate `source_id` at `point` and `now`.
    /// Returns `true` if a pending or immediate drag started; returns `false` if disabled or absent.
    pub fn pointer_down(&mut self, source_id: u64, point: Point, now: Instant) -> bool {
        let Some(source) = self.registry.source(source_id).cloned() else {
            return false;
        };
        if source.is_disabled() {
            return false;
        }
        if let Some(handle) = source.handle_bounds() {
            let [l, t, r, b] = handle.edges();
            let (px, py) = (*point.x() as f32, *point.y() as f32);
            if px < l || px > r || py < t || py > b {
                return false;
            }
        }
        self.operation.begin_pending(
            source_id,
            source.bounds(),
            source.payload().clone(),
            point,
            now,
        );
        if matches!(
            source.activation().evaluate(point, now, point, now),
            ActivationDecision::Activate
        ) {
            self.activate_current(&source);
        }
        true
    }

    /// Handles pointer motion at `point` and `now`, evaluating pending activation or updating
    /// active drag transform and target collisions.
    pub fn pointer_move(&mut self, point: Point, now: Instant) {
        let Some(source_id) = self.operation.source() else {
            return;
        };
        let Some(source) = self.registry.source(source_id).cloned() else {
            self.operation.reset();
            return;
        };
        match self.operation.status() {
            DragStatus::Pending => {
                let started_at = self.operation.started_at().unwrap_or(now);
                match source
                    .activation()
                    .evaluate(self.operation.origin(), started_at, point, now)
                {
                    ActivationDecision::Wait => {}
                    ActivationDecision::Cancel => {
                        self.operation.reset();
                    }
                    ActivationDecision::Activate => {
                        self.activate_current(&source);
                        self.update_drag_position(&source, point);
                    }
                }
            }
            DragStatus::Dragging => {
                self.update_drag_position(&source, point);
            }
            DragStatus::Idle | DragStatus::Dropping => {}
        }
    }

    /// Completes a pointer drag on release, returning [`DropOutcome`] at most once if an accepting
    /// drop target was hit, or cancelling back to origin otherwise.
    pub fn pointer_up(&mut self, now: Instant, reduced_motion: bool) -> Option<DropOutcome> {
        match self.operation.status() {
            DragStatus::Dragging => self.commit_or_cancel(now, reduced_motion),
            DragStatus::Pending => {
                self.operation.reset();
                None
            }
            DragStatus::Idle | DragStatus::Dropping => None,
        }
    }

    /// Cancels any pending or active drag immediately, resetting transform back to origin.
    pub fn cancel(&mut self, now: Instant, reduced_motion: bool) {
        if self.operation.status() != DragStatus::Idle {
            self.operation.reset();
            self.feedback.finish_cancel(now, reduced_motion);
        }
    }

    /// Drives keyboard-accessible dragging (`Space`/`Enter` start/drop, arrow keys move 10 px, `Esc` cancel).
    pub fn keyboard_event(
        &mut self,
        focused_source_id: u64,
        key: KeyboardDragKey,
        now: Instant,
        reduced_motion: bool,
    ) -> Option<DropOutcome> {
        match key {
            KeyboardDragKey::StartOrDrop => {
                if self.operation.status() == DragStatus::Dragging {
                    return self.commit_or_cancel(now, reduced_motion);
                }
                let source = self.registry.source(focused_source_id).cloned()?;
                if source.is_disabled() {
                    return None;
                }
                let [l, t, r, b] = source.bounds().edges();
                let center = Point::new(f64::from((l + r) * 0.5), f64::from((t + b) * 0.5));
                self.operation.begin_pending(
                    focused_source_id,
                    source.bounds(),
                    source.payload().clone(),
                    center,
                    now,
                );
                self.activate_current(&source);
                self.update_drag_position(&source, center);
                None
            }
            KeyboardDragKey::Cancel => {
                self.cancel(now, reduced_motion);
                None
            }
            KeyboardDragKey::Up
            | KeyboardDragKey::Down
            | KeyboardDragKey::Left
            | KeyboardDragKey::Right => {
                if self.operation.status() != DragStatus::Dragging {
                    return None;
                }
                let source_id = self.operation.source()?;
                let source = self.registry.source(source_id).cloned()?;
                let mut pos = self.operation.position();
                match key {
                    KeyboardDragKey::Up => pos.set_y(*pos.y() - KEYBOARD_STEP_PX),
                    KeyboardDragKey::Down => pos.set_y(*pos.y() + KEYBOARD_STEP_PX),
                    KeyboardDragKey::Left => pos.set_x(*pos.x() - KEYBOARD_STEP_PX),
                    KeyboardDragKey::Right => pos.set_x(*pos.x() + KEYBOARD_STEP_PX),
                    _ => {}
                }
                self.update_drag_position(&source, pos);
                None
            }
        }
    }

    fn activate_current(&mut self, source: &crate::runtime::dnd::registry::DragSource) {
        self.operation.activate();
        self.feedback
            .begin(source.id(), source.bounds(), source.payload().value());
        // 无障碍拖拽播报默认开启，无需外部手动挂载插件。
        self.announcements.push(format!(
            "Picked up draggable item {}",
            source.payload().value()
        ));
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.dnd",
            source_id = source.id(),
            kind = source.payload().kind(),
            "drag operation activated"
        );
    }

    /// Drains pending default-on screen-reader announcements emitted by drag transitions.
    #[must_use]
    pub fn take_announcements(&mut self) -> Vec<String> {
        std::mem::take(&mut self.announcements)
    }

    /// Mutable access to the next-frame layout commit barrier.
    pub fn commit_barrier_mut(&mut self) -> &mut FrameCommitBarrier {
        &mut self.commit_barrier
    }

    fn update_drag_position(
        &mut self,
        source: &crate::runtime::dnd::registry::DragSource,
        point: Point,
    ) {
        self.operation.set_position(point);
        let raw_delta = self.operation.delta();
        let delta = apply_modifiers(raw_delta, source.bounds(), &self.modifiers);
        let [l, t, r, b] = source.bounds().edges();
        let moved_rect = Rect::from_edges(
            l + *delta.x() as f32,
            t + *delta.y() as f32,
            r + *delta.x() as f32,
            b + *delta.y() as f32,
        )
        .unwrap_or_else(|| source.bounds());

        let collisions = self
            .registry
            .targets_accepting(source)
            .filter_map(|target| detect_collision(moved_rect, point, target));
        let best = resolve_best_collision(collisions).map(|c| c.target_id());
        self.operation.set_target(best);
        self.feedback.update(delta, best);
    }

    fn commit_or_cancel(&mut self, now: Instant, reduced_motion: bool) -> Option<DropOutcome> {
        let source_id = self.operation.source();
        let target_id = self.operation.target();
        let payload = self.operation.payload().cloned();
        self.operation.reset();

        if let (Some(source_id), Some(target_id), Some(payload)) = (source_id, target_id, payload) {
            self.feedback.finish_drop(target_id, now, reduced_motion);
            self.announcements.push(format!(
                "Dropped {} onto target {}",
                payload.value(),
                target_id
            ));
            #[cfg(feature = "logging")]
            apex::log::info!(
                target: "apex.dnd",
                source_id = source_id,
                target_id = target_id,
                "drag drop committed"
            );
            Some(DropOutcome {
                source_id,
                target_id,
                payload,
            })
        } else {
            self.feedback.finish_cancel(now, reduced_motion);
            self.announcements.push(String::from("Dragging cancelled"));
            None
        }
    }
}
