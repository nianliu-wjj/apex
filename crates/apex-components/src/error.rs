use apex_core::NodeId;
use apex_layout::LayoutError;
use apex_scene::SceneError;
use apex_text::TextError;
use thiserror::Error;

/// A mounted UI operation could not be completed.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum UiError {
    /// A sibling key was used more than once under the same parent.
    #[error("Duplicate sibling key: {0}.")]
    DuplicateKey(String),
    /// The submitted tree exceeds the depth supported by the layout engine.
    #[error("The view exceeds its supported nesting depth.")]
    MaxDepth,
    /// One update scheduled more reactive effects than a single turn can run.
    #[error("The view reached its per-turn reactive callback limit.")]
    EffectBudget,
    /// The requested DPI scale is not finite and positive.
    #[error("Invalid UI scale: {0}.")]
    Scale(f64),
    /// A retained element identity is not available.
    #[error("Mounted element is absent: {0:?}.")]
    Missing(NodeId),
    /// The layout engine rejected a change.
    #[error(transparent)]
    Layout(#[from] LayoutError),
    /// The scene rejected a change.
    #[error(transparent)]
    Scene(#[from] SceneError),
    /// Paragraph shaping or rasterization failed.
    #[error(transparent)]
    Text(#[from] TextError),
}
