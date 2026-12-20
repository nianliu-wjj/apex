//! Line-ending preservation (LF/CRLF), atomic find/replace ChangeSets, Rust syntax highlighting,
//! and Language Server Protocol (LSP) diagnostic & hover hooks.

use std::ops::Range;

use crate::editor::changeset::{Change, ChangeSet};
use crate::editor::decoration::{Decoration, DecorationKind, DecorationSet};
use crate::editor::error::EditorError;
use crate::editor::rope::Rope;

/// Detected line-ending convention preserved when loading and saving source files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnding {
    /// Unix line feed (`\n`).
    #[default]
    Lf,
    /// Windows carriage-return + line feed (`\r\n`).
    CrLf,
}

/// Detects whether `raw` primarily uses CRLF (`\r\n`) or LF (`\n`).
#[must_use]
pub fn detect_line_ending(raw: &str) -> LineEnding {
    if raw.contains("\r\n") {
        LineEnding::CrLf
    } else {
        LineEnding::Lf
    }
}

/// Normalizes `raw` to LF for consistent in-memory editing while recording its original [`LineEnding`].
#[must_use]
pub fn normalize_to_lf(raw: &str) -> (String, LineEnding) {
    let ending = detect_line_ending(raw);
    let normalized = match ending {
        LineEnding::Lf => raw.to_owned(),
        LineEnding::CrLf => raw.replace("\r\n", "\n"),
    };
    (normalized, ending)
}

/// Restores `lf_text` to the requested [`LineEnding`] prior to persisting on disk.
#[must_use]
pub fn restore_line_ending(lf_text: &str, ending: LineEnding) -> String {
    match ending {
        LineEnding::Lf => lf_text.to_owned(),
        LineEnding::CrLf => lf_text.replace('\n', "\r\n"),
    }
}

/// Single UTF-8 byte range returned by [`find_all`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindMatch {
    start: usize,
    end: usize,
}

impl FindMatch {
    /// Inclusive start byte offset in the document.
    #[must_use]
    pub const fn start(self) -> usize {
        self.start
    }

    /// Exclusive end byte offset in the document.
    #[must_use]
    pub const fn end(self) -> usize {
        self.end
    }
}

/// Searches `doc` for every non-overlapping occurrence of `query`.
#[must_use]
pub fn find_all(doc: &Rope, query: &str, case_sensitive: bool) -> Vec<FindMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let text = doc.to_string_owned();
    let mut matches = Vec::new();
    if case_sensitive {
        let mut offset = 0usize;
        while let Some(pos) = text[offset..].find(query) {
            let start = offset + pos;
            let end = start + query.len();
            matches.push(FindMatch { start, end });
            offset = end;
        }
    } else {
        // 仅在 ASCII 字符大小写不敏感匹配下按原始字节长度对齐，避免非 ASCII 折叠改变字节偏移。
        let hay_lower: Vec<u8> = text.bytes().map(|b| b.to_ascii_lowercase()).collect();
        let needle_lower: Vec<u8> = query.bytes().map(|b| b.to_ascii_lowercase()).collect();
        let mut i = 0usize;
        while i + needle_lower.len() <= hay_lower.len() {
            if &hay_lower[i..i + needle_lower.len()] == needle_lower.as_slice()
                && text.is_char_boundary(i)
                && text.is_char_boundary(i + needle_lower.len())
            {
                matches.push(FindMatch {
                    start: i,
                    end: i + needle_lower.len(),
                });
                i += needle_lower.len();
            } else {
                i += 1;
            }
        }
    }
    matches
}

/// Builds a single atomic reversible [`ChangeSet`] replacing every occurrence of `query` with `replacement`.
///
/// # Errors
/// Returns [`EditorError`] if constructing the validated change set fails.
pub fn replace_all_changeset(
    doc: &Rope,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
) -> Result<ChangeSet, EditorError> {
    let matches = find_all(doc, query, case_sensitive);
    let mut changes = Vec::with_capacity(matches.len());
    for hit in matches {
        changes.push(Change::new(hit.start, hit.end, replacement)?);
    }
    ChangeSet::new(doc.len_bytes(), changes)
}

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "Self", "self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];

/// Lexes Rust source text into syntax-highlighting [`Decoration`] ranges (keywords, strings,
/// line/block comments, and numeric literals).
#[must_use]
pub fn highlight_rust(text: &str) -> DecorationSet {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut items = Vec::new();
    let mut i = 0usize;

    while i < len {
        // 单行注释 `// ...`
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            items.push(Decoration::new(start, i, DecorationKind::Syntax, "comment"));
            continue;
        }
        // 块注释 `/* ... */`
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            items.push(Decoration::new(start, i, DecorationKind::Syntax, "comment"));
            continue;
        }
        // 字符串字面量 `"..."`
        if bytes[i] == b'"' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            items.push(Decoration::new(start, i, DecorationKind::Syntax, "string"));
            continue;
        }
        // 数值字面量
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            items.push(Decoration::new(start, i, DecorationKind::Syntax, "number"));
            continue;
        }
        // 标识符与关键字
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if let Some(word) = text.get(start..i)
                && RUST_KEYWORDS.contains(&word)
            {
                items.push(Decoration::new(start, i, DecorationKind::Syntax, "keyword"));
            }
            continue;
        }
        i += 1;
    }

    DecorationSet::from_items(items)
}

/// Severity level reported by a language server diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    /// Compile or syntax error.
    Error,
    /// Potential issue or lint warning.
    Warning,
    /// Informational note or hint.
    Info,
}

/// Diagnostic span produced by a [`LanguageClient`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspDiagnostic {
    start: usize,
    end: usize,
    severity: DiagnosticSeverity,
    message: String,
}

impl LspDiagnostic {
    /// Creates an LSP diagnostic covering `start..end`.
    #[must_use]
    pub fn new(
        start: usize,
        end: usize,
        severity: DiagnosticSeverity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            start: start.min(end),
            end: start.max(end),
            severity,
            message: message.into(),
        }
    }

    /// Inclusive start byte offset.
    #[must_use]
    pub const fn start(&self) -> usize {
        self.start
    }

    /// Exclusive end byte offset.
    #[must_use]
    pub const fn end(&self) -> usize {
        self.end
    }

    /// Diagnostic severity.
    #[must_use]
    pub const fn severity(&self) -> DiagnosticSeverity {
        self.severity
    }

    /// Human-readable diagnostic message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Hover documentation response produced by a [`LanguageClient`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspHover {
    range: Range<usize>,
    contents: String,
}

impl LspHover {
    /// Creates a hover payload anchored to `range`.
    #[must_use]
    pub fn new(range: Range<usize>, contents: impl Into<String>) -> Self {
        Self {
            range,
            contents: contents.into(),
        }
    }

    /// Document byte range described by this hover tooltip.
    #[must_use]
    pub const fn range(&self) -> &Range<usize> {
        &self.range
    }

    /// Markdown or plain-text hover body.
    #[must_use]
    pub fn contents(&self) -> &str {
        &self.contents
    }
}

/// Extension trait integrating external or in-process Language Server Protocol (LSP) analyzers.
pub trait LanguageClient {
    /// Computes diagnostics for `doc` at `doc_version`.
    fn diagnostics(&self, doc_version: u64, doc: &Rope) -> Vec<LspDiagnostic>;

    /// Resolves hover information at `byte_offset`, if available.
    fn hover(&self, doc: &Rope, byte_offset: usize) -> Option<LspHover>;
}

/// Converts [`LspDiagnostic`] records into mappable editor [`DecorationSet`] entries.
#[must_use]
pub fn diagnostics_to_decorations(diagnostics: &[LspDiagnostic]) -> DecorationSet {
    let items = diagnostics
        .iter()
        .map(|d| {
            let (kind, tag) = match d.severity {
                DiagnosticSeverity::Error => (
                    DecorationKind::DiagnosticError,
                    format!("error:{}", d.message),
                ),
                DiagnosticSeverity::Warning => (
                    DecorationKind::DiagnosticWarning,
                    format!("warning:{}", d.message),
                ),
                DiagnosticSeverity::Info => {
                    (DecorationKind::Annotation, format!("info:{}", d.message))
                }
            };
            Decoration::new(d.start, d.end, kind, tag)
        })
        .collect();
    DecorationSet::from_items(items)
}
