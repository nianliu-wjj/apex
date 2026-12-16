//! Text shaping, hit mapping and glyph atlases for Apex.

mod atlas;
mod backend;
mod kinsoku;
mod outline;
mod perf_v5;
mod punctuation;
mod shape;
mod typography_ext;

pub use backend::{
    BackendParityReport, FontMetrics, HybridTextSystem, ParleyBackend, PlatformTextEngine,
    SystemFontBackend, TextBackend, TextBackendId, TextMode, is_headless_or_ci,
    is_headless_or_ci_env, select_primary_backend,
};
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
pub use typography_ext::{
    AtlasFillPolicy, FontVariationAxis, GlyphOutlineCache, OpenTypeFeature, OutlineCacheKey,
    RubyAnnotation, TabExpansion, TextCombineUpright, WritingMode, expand_tabs, hyphenate_word,
    truncate_with_ellipsis,
};
