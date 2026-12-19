//! Structured error types for document editing operations.

use thiserror::Error;

/// Errors returned by [`crate::editor::Rope`], [`crate::editor::ChangeSet`], and [`crate::editor::EditorState`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum EditorError {
    /// A byte offset exceeded document length or fell inside a UTF-8 codepoint.
    #[error("invalid UTF-8 byte offset {offset} for document length {doc_len}")]
    InvalidOffset {
        /// Requested byte offset.
        offset: usize,
        /// Current document byte length.
        doc_len: usize,
    },
    /// A range had `start > end` or exceeded document length.
    #[error("invalid range {start}..{end} for document length {doc_len}")]
    InvalidRange {
        /// Range start byte.
        start: usize,
        /// Range end byte.
        end: usize,
        /// Current document byte length.
        doc_len: usize,
    },
    /// Overlapping or unsorted change ranges were supplied to a [`crate::editor::ChangeSet`].
    #[error("changes must be strictly sorted and non-overlapping")]
    OverlappingChanges,
    /// A requested line index was out of range.
    #[error("line index {line} out of range (total lines: {line_count})")]
    LineOutOfBounds {
        /// Requested zero-based line index.
        line: usize,
        /// Current document line count.
        line_count: usize,
    },
}
