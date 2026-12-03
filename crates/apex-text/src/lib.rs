//! Text shaping, hit mapping and glyph atlases for Apex.

mod atlas;
mod shape;

pub use shape::{ShapedText, TextCacheStats, TextError, TextStyle, TextSystem};
