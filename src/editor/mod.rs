//! High-performance document editor kernel: chunked COW [`Rope`], immutable [`EditorState`],
//! [`ChangeSet`] coordinate mapping, [`DecorationSet`], multi-cursor [`Selection`], undo/redo,
//! IME composition isolation, virtualized line viewports, search/replace, CRLF preservation,
//! Rust syntax highlighting, and LSP hooks.

mod changeset;
mod commands;
mod decoration;
mod editor_ext;
mod error;
mod features;
mod large_and_views;
mod large_text_edit;
mod lsp_stdio;
mod pro_v3;
mod rich_doc;
mod rope;
mod state;
mod syntax_lsp_vim;

pub use changeset::{Change, ChangeSet, MapAssoc};
pub use commands::{
    DispatchOutcome, EditCommand, EditingRouter, EditorChord, KeyMod, execute_command,
};
pub use decoration::{Decoration, DecorationKind, DecorationSet};
pub use editor_ext::{
    LspFramingDecoder, PhantomKind, PhantomText, PhantomTextLayer, VisualLine, VisualLineMap,
    encode_lsp_frame, rich_doc_to_html, sanitize_pasted_html_to_plain,
};
pub use error::EditorError;
pub use features::{
    DiagnosticSeverity, FindMatch, LanguageClient, LineEnding, LspDiagnostic, LspHover,
    detect_line_ending, diagnostics_to_decorations, find_all, highlight_rust, normalize_to_lf,
    replace_all_changeset, restore_line_ending,
};
pub use large_and_views::{
    FileFormatMeta, FoldRange, FoldState, LARGE_FILE_THRESHOLD_BYTES, LargeText, MinimapProjection,
    MultiFileCasTransaction, ProgressiveLargeText, SharedDoc, decode_with_format,
    encode_with_format, multi_selection_paste,
};
pub use large_text_edit::LargeTextEdit;
pub use lsp_stdio::StdioLspClient;
pub use pro_v3::{
    CompletionItem, CompletionKind, CompletionList, EditorKeymapPreset, IndentEngine,
    RichHtmlCodec, SearchReplaceState, SymbolEntry, SymbolIndex,
};
pub use rich_doc::{
    NodeSpec, RichDecoration, RichNode, RichSchema, RichStep, SchemaError, StepMap, rebase_steps,
};
pub use rope::Rope;
pub use state::{
    EditorState, EditorViewport, ImeComposition, Selection, SelectionRange, Transaction,
};
pub use syntax_lsp_vim::{
    BidiCaretPos, BidiSticky, LanguageDef, LspPipeline, LspPosition, LspResponse, SyntaxRegistry,
    SyntaxToken, VimEngine, VimMode, lsp_utf16_to_utf8, utf8_to_lsp_utf16,
};
