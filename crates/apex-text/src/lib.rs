//! Text shaping, hit mapping and glyph atlases for Apex.

mod atlas;
mod kinsoku;
mod outline;
mod perf_v5;
mod punctuation;
mod shape;

pub use kinsoku::{
    AtlasDirtyRect, ExtendedGlyphKey, LineLayoutCache, MonoCellMetrics, RichLineLayout,
    RichTextSpan, SplitGranularity, SplitTextResult, TextPiece, WrappedLine, split_text,
    wrap_lines_kinsoku,
};
pub use outline::{GlyphOutline, OutlineCommand};
pub use perf_v5::{
    AvailableExtentKey, CachedMeasurement, MeasureCacheKey, MeasurementCache, ParagraphSegment,
    SegmentedDocumentShaper,
};
pub use punctuation::{PunctuationSqueeze, squeeze_advances, squeeze_positions};
pub use shape::{
    FirstLetterStyle, LineAlignment, MAX_TEXT_BYTES, ShapedText, TextCacheStats, TextDecoration,
    TextError, TextLineHeight, TextStyle, TextSystem,
};
