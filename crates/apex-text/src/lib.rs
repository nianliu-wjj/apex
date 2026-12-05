//! Text shaping, hit mapping and glyph atlases for Apex.

mod atlas;
mod shape;

pub use shape::{
    MAX_TEXT_BYTES, ShapedText, TextCacheStats, TextDecoration, TextError, TextStyle, TextSystem,
};
