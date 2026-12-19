//! Semantic mouse cursor styles shared by components and platform windows.

/// Semantic cursor requested by a UI node under the pointer.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CursorStyle {
    /// Platform arrow.
    #[default]
    Default,
    /// Clickable control (hand).
    Pointer,
    /// Editable text (I-beam).
    Text,
    /// Precise target selection.
    Crosshair,
    /// Movable surface.
    Move,
    /// Forbidden action.
    NotAllowed,
    /// Busy/wait.
    Wait,
    /// Draggable item at rest.
    Grab,
    /// Draggable item while held.
    Grabbing,
    /// Horizontal resize.
    ResizeHorizontal,
    /// Vertical resize.
    ResizeVertical,
    /// Diagonal resize (north-west/south-east).
    ResizeNwse,
    /// Diagonal resize (north-east/south-west).
    ResizeNesw,
}
