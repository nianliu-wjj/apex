//! Text shaping, hit mapping and glyph atlases for Apex.

mod atlas;
mod kinsoku;
mod shape;

pub use kinsoku::{
    AtlasDirtyRect, ExtendedGlyphKey, LineLayoutCache, MonoCellMetrics, RichLineLayout,
    RichTextSpan, SplitGranularity, SplitTextResult, TextPiece, WrappedLine, split_text,
    wrap_lines_kinsoku,
};
pub use shape::{
    MAX_TEXT_BYTES, ShapedText, TextCacheStats, TextDecoration, TextError, TextStyle, TextSystem,
};
