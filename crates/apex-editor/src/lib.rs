//! High-performance document editor kernel: chunked COW [`Rope`], immutable [`EditorState`],
//! [`ChangeSet`] coordinate mapping, [`DecorationSet`], multi-cursor [`Selection`], undo/redo,
//! IME composition isolation, virtualized line viewports, search/replace, CRLF preservation,
//! Rust syntax highlighting, and LSP hooks.

mod changeset;
mod decoration;
mod error;
mod features;
mod rope;
mod state;

pub use changeset::{Change, ChangeSet, MapAssoc};
pub use decoration::{Decoration, DecorationKind, DecorationSet};
pub use error::EditorError;
pub use features::{
    DiagnosticSeverity, FindMatch, LanguageClient, LineEnding, LspDiagnostic, LspHover,
    detect_line_ending, diagnostics_to_decorations, find_all, highlight_rust, normalize_to_lf,
    replace_all_changeset, restore_line_ending,
};
pub use rope::Rope;
pub use state::{
    EditorState, EditorViewport, ImeComposition, Selection, SelectionRange, Transaction,
};
