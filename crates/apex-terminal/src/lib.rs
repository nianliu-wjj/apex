//! High-density terminal emulator kernel: 12-byte [`Cell`] + sparse extended side table,
//! bounded [`CircularList`] scrollback, alt-screen buffer, table-driven VT/ANSI [`TerminalModel`],
//! dirty-row coalescing, input encoders, and IME preedit overlay.

mod cell;
mod circular;
mod grid;
mod input;
mod parser;

pub use cell::{Cell, CellFlags, ExtendedCell};
pub use circular::CircularList;
pub use grid::{DirtyRows, Grid, TerminalImeOverlay};
pub use input::{MouseButtonCode, TerminalKey, encode_key, encode_mouse_sgr};
pub use parser::TerminalModel;
