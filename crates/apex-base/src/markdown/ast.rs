//! Markdown block and inline abstract syntax tree types.

/// Top-level Markdown block node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// ATX heading (`#` .. `######`).
    Heading {
        /// Heading depth in `1..=6`.
        level: u8,
        /// Parsed inline spans.
        inlines: Vec<Inline>,
    },
    /// Paragraph composed of inline spans.
    Paragraph(Vec<Inline>),
    /// Fenced code block (` ```lang `).
    CodeBlock {
        /// Optional language info string (for example `"rust"` or `"mermaid"`).
        language: String,
        /// Raw verbatim code content.
        code: String,
    },
    /// Unordered or ordered list block.
    List {
        /// Whether items are numbered.
        ordered: bool,
        /// Parsed list item inline sequences.
        items: Vec<Vec<Inline>>,
    },
    /// Block quote containing inner text lines.
    BlockQuote(Vec<Inline>),
    /// Display math block delimited by `$$ ... $$`.
    MathBlock(String),
    /// Horizontal thematic break (`---`, `***`, `___`).
    ThematicBreak,
}

/// Inline Markdown span node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    /// Plain literal text.
    Text(String),
    /// Emphasized span (`*text*`).
    Emphasis(String),
    /// Strong span (`**text**`).
    Strong(String),
    /// Inline code span (`` `code` ``).
    Code(String),
    /// Inline math expression (`$expr$`).
    MathInline(String),
    /// Sanitized hyperlink `[label](url)`.
    Link {
        /// Visible anchor label.
        label: String,
        /// Sanitized destination URL.
        url: String,
    },
}

/// Incremental update emitted by [`crate::markdown::StreamParser::append`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockUpdate {
    /// A new block was appended at `index`.
    Append {
        /// Block slot index.
        index: usize,
        /// Newly added block.
        block: Block,
    },
    /// The existing open block at `index` was updated in place.
    Replace {
        /// Block slot index.
        index: usize,
        /// Updated block contents.
        block: Block,
    },
}
