use apex::core::NodeId;
use apex::layout::LayoutError;
use apex::reactive::ReactiveError;
use apex::scene::SceneError;
use apex::text::TextError;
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
    /// A component changed the number or type of hooks at this zero-based slot.
    #[error("Component hook order or type changed at slot {0}.")]
    HookOrder(usize),
    /// A text field value is too large or contains prohibited control or line-separator characters.
    #[error("Text input value must be one line of at most {limit} UTF-8 bytes.", limit = apex::text::MAX_TEXT_BYTES)]
    TextInputValue,
    /// A virtual list has invalid dimensions or too many source rows.
    #[error("Invalid virtual list dimensions: {count} rows at {row_height} pixels.")]
    VirtualDimensions {
        /// Number of logical rows.
        count: usize,
        /// Authored height in logical pixels.
        row_height: f32,
    },
    /// The column count or fixed column width of a virtual grid is invalid.
    #[error("Invalid virtual grid dimensions: {columns} columns of width {column_width}.")]
    GridColumns {
        /// Number of logical columns.
        columns: usize,
        /// Width in logical pixels.
        column_width: f32,
    },
    /// The virtual height index rejected a dimension or allocation.
    #[error(transparent)]
    VirtualSize(#[from] apex::r#virtual::SizeError),
    /// A preorder tree source is larger than the supported row count.
    #[error("Tree source exceeds the entry limit: {0} entries.")]
    TreeSize(usize),
    /// A forest root or descendant was declared at an invalid level.
    #[error("Invalid preorder tree level {level} at index {index}.")]
    TreeLevel {
        /// Zero-based source index of the malformed entry.
        index: usize,
        /// Declared nesting level.
        level: usize,
    },
    /// A table's columns exceed supported counts or dimensions.
    #[error("A table needs 1..=64 named columns with widths in 1..=1,000,000 logical pixels.")]
    TableColumns,
    /// A virtual viewport would mount too many rows or cells.
    #[error("Virtual viewport exceeds its mounted row or cell limit.")]
    VirtualWindowLimit,
    /// A virtual list did not stabilize within the bounded layout passes.
    #[error("Virtual list layout did not converge.")]
    VirtualLayoutBudget,
    /// The requested DPI scale is not finite and positive.
    #[error("Invalid UI scale: {0}.")]
    Scale(f64),
    /// A retained element identity is not available.
    #[error("Mounted element is absent: {0:?}.")]
    Missing(NodeId),
    /// The layout engine rejected a change.
    #[error(transparent)]
    Layout(#[from] LayoutError),
    /// A computed value could not be evaluated.
    #[error(transparent)]
    Reactive(#[from] ReactiveError),
    /// The scene rejected a change.
    #[error(transparent)]
    Scene(#[from] SceneError),
    /// Paragraph shaping or rasterization failed.
    #[error(transparent)]
    Text(#[from] TextError),
}
