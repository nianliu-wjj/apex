//! Drag source and drop target entity registry with typed `Accept` constraints.

use std::collections::BTreeMap;
use std::sync::Arc;

use apex::core::Rect;

use crate::runtime::dnd::activation::Activation;
use crate::runtime::dnd::collision::CollisionKind;
use crate::runtime::dnd::operation::DragPayload;

/// Predicate deciding whether a [`DropTarget`] accepts a given [`DragSource`].
#[derive(Clone, Default)]
pub enum Accept {
    /// Accepts every drag source regardless of payload kind.
    #[default]
    Any,
    /// Accepts sources whose `payload.kind()` matches one of the listed types.
    Types(Vec<String>),
    /// Custom acceptance predicate evaluated against the candidate source.
    Predicate(Arc<dyn Fn(&DragSource) -> bool + Send + Sync>),
}

impl Accept {
    /// Evaluates whether `source` is accepted.
    #[must_use]
    pub fn matches(&self, source: &DragSource) -> bool {
        match self {
            Self::Any => true,
            Self::Types(allowed) => allowed.iter().any(|t| t == source.payload().kind()),
            Self::Predicate(pred) => pred(source),
        }
    }
}

/// Registered draggable component entity.
#[derive(Debug, Clone)]
pub struct DragSource {
    id: u64,
    bounds: Rect,
    handle_bounds: Option<Rect>,
    payload: DragPayload,
    activation: Activation,
    disabled: bool,
}

impl DragSource {
    /// Registers a draggable entity identified by `id` with its logical `bounds` and `payload`.
    #[must_use]
    pub const fn new(id: u64, bounds: Rect, payload: DragPayload) -> Self {
        Self {
            id,
            bounds,
            handle_bounds: None,
            payload,
            activation: Activation::Distance(4.0),
            disabled: false,
        }
    }

    /// Restricts pointer activation to an explicit drag handle region.
    #[must_use]
    pub const fn with_handle(mut self, handle_bounds: Rect) -> Self {
        self.handle_bounds = Some(handle_bounds);
        self
    }

    /// Sets the activation constraint (distance, delay, or immediate).
    #[must_use]
    pub const fn with_activation(mut self, activation: Activation) -> Self {
        self.activation = activation;
        self
    }

    /// Disables or enables dragging for this source.
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Entity identifier.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Source bounding rectangle in logical coordinates.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Optional restricted handle rectangle.
    #[must_use]
    pub const fn handle_bounds(&self) -> Option<Rect> {
        self.handle_bounds
    }

    /// Typed payload attached to this drag source.
    #[must_use]
    pub const fn payload(&self) -> &DragPayload {
        &self.payload
    }

    /// Configured activation constraint.
    #[must_use]
    pub const fn activation(&self) -> Activation {
        self.activation
    }

    /// True if dragging is disabled for this source.
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// Registered drop target entity with acceptance filter, collision strategy, and priority.
#[derive(Clone)]
pub struct DropTarget {
    id: u64,
    bounds: Rect,
    accept: Accept,
    collision: CollisionKind,
    priority: i32,
    disabled: bool,
}

impl DropTarget {
    /// Creates a drop target covering `bounds` with `Accept::Any` and `PointerHit` detection.
    #[must_use]
    pub const fn new(id: u64, bounds: Rect) -> Self {
        Self {
            id,
            bounds,
            accept: Accept::Any,
            collision: CollisionKind::PointerHit,
            priority: 0,
            disabled: false,
        }
    }

    /// Configures the acceptance constraint for this drop target.
    #[must_use]
    pub fn with_accept(mut self, accept: Accept) -> Self {
        self.accept = accept;
        self
    }

    /// Selects the collision detection strategy for this target.
    #[must_use]
    pub const fn with_collision(mut self, collision: CollisionKind) -> Self {
        self.collision = collision;
        self
    }

    /// Sets collision tie-breaking priority (higher wins).
    #[must_use]
    pub const fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    /// Disables or enables drop targeting.
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Entity identifier.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Target bounding rectangle in logical coordinates.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Collision detection strategy.
    #[must_use]
    pub const fn collision(&self) -> CollisionKind {
        self.collision
    }

    /// Priority weight.
    #[must_use]
    pub const fn priority(&self) -> i32 {
        self.priority
    }

    /// True when this target is disabled.
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Returns true if enabled and `accept` matches `source`.
    #[must_use]
    pub fn accepts(&self, source: &DragSource) -> bool {
        !self.disabled && self.accept.matches(source)
    }
}

/// Central entity registry holding all active [`DragSource`] and [`DropTarget`] records.
#[derive(Default)]
pub struct DragRegistry {
    sources: BTreeMap<u64, DragSource>,
    targets: BTreeMap<u64, DropTarget>,
}

impl DragRegistry {
    /// Registers or updates a draggable source.
    pub fn register_source(&mut self, source: DragSource) {
        self.sources.insert(source.id(), source);
    }

    /// Removes a draggable source by id.
    pub fn unregister_source(&mut self, id: u64) -> Option<DragSource> {
        self.sources.remove(&id)
    }

    /// Registers or updates a drop target.
    pub fn register_target(&mut self, target: DropTarget) {
        self.targets.insert(target.id(), target);
    }

    /// Removes a drop target by id.
    pub fn unregister_target(&mut self, id: u64) -> Option<DropTarget> {
        self.targets.remove(&id)
    }

    /// Looks up a source by entity id.
    #[must_use]
    pub fn source(&self, id: u64) -> Option<&DragSource> {
        self.sources.get(&id)
    }

    /// Looks up a target by entity id.
    #[must_use]
    pub fn target(&self, id: u64) -> Option<&DropTarget> {
        self.targets.get(&id)
    }

    /// Iterates over every enabled drop target that accepts `source`.
    pub fn targets_accepting<'a>(
        &'a self,
        source: &'a DragSource,
    ) -> impl Iterator<Item = &'a DropTarget> {
        self.targets
            .values()
            .filter(move |target| target.accepts(source))
    }
}
