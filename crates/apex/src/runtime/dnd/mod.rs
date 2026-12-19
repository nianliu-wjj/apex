//! Component drag-and-drop and optimistic sorting runtime (`docs/IMPLEMENTATION.md` §20.10).

mod activation;
mod collision;
mod cross_window;
mod feedback;
mod manager;
mod modifier;
mod operation;
mod registry;
mod sortable;

pub use activation::{Activation, ActivationDecision};
pub use collision::{Collision, CollisionKind, detect_collision, resolve_best_collision};
pub use cross_window::{CrossWindowDragCoordinator, CrossWindowDragSession, CrossWindowPayload};
pub use feedback::DragFeedback;
pub use manager::{DndManager, DropOutcome, FrameCommitBarrier, KeyboardDragKey};
pub use modifier::{DragModifier, apply_modifiers};
pub use operation::{DragOperation, DragPayload, DragStatus};
pub use registry::{Accept, DragRegistry, DragSource, DropTarget};
pub use sortable::SortPreview;
