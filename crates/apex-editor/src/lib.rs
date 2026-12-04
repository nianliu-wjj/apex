//! High-performance document editor kernel: chunked COW [`Rope`], immutable [`EditorState`],
//! [`ChangeSet`] coordinate mapping, [`DecorationSet`], multi-cursor [`Selection`], undo/redo,
//! IME composition isolation, and virtualized line viewports.

mod changeset;
mod decoration;
mod error;
mod rope;
mod state;

pub use changeset::{Change, ChangeSet, MapAssoc};
pub use decoration::{Decoration, DecorationKind, DecorationSet};
pub use error::EditorError;
pub use rope::Rope;
pub use state::{
    EditorState, EditorViewport, ImeComposition, Selection, SelectionRange, Transaction,
};
