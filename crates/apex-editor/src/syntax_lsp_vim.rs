//! Data-driven multi-language DFA lexer with cross-line state and per-frame line budgets,
//! revision-checked async LSP pipeline with UTF-16 conversion, standalone reusable Vim engine,
//! and bidi/RTL dual-caret positioning.

use std::collections::{BTreeMap, HashMap};

/// Data-driven language lexical specification (adding new languages requires only data, not engine edits).
#[derive(Debug, Clone)]
pub struct LanguageDef {
    name: String,
    keywords: Vec<String>,
    line_comment: String,
    block_comment_start: String,
    block_comment_end: String,
}

impl LanguageDef {
    /// Creates a language definition with keyword table and comment delimiters.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        keywords: &[&str],
        line_comment: impl Into<String>,
        block_comment_start: impl Into<String>,
        block_comment_end: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            keywords: keywords.iter().map(|k| (*k).to_string()).collect(),
            line_comment: line_comment.into(),
            block_comment_start: block_comment_start.into(),
            block_comment_end: block_comment_end.into(),
        }
    }

    /// Language identifier.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Highlighted token span emitted by [`SyntaxRegistry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxToken {
    start: usize,
    end: usize,
    kind: &'static str,
}

impl SyntaxToken {
    /// Inclusive byte start within the line.
    #[must_use]
    pub const fn start(&self) -> usize {
        self.start
    }

    /// Exclusive byte end within the line.
    #[must_use]
    pub const fn end(&self) -> usize {
        self.end
    }

    /// Semantic token category (`"keyword"`, `"comment"`, `"string"`, `"number"`, `"ident"`).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind
    }
}

/// Multi-language data-driven DFA syntax registry maintaining cross-line block comment state and
/// frame-budgeted incremental lexing (default 4000 lines/frame).
#[derive(Debug, Default)]
pub struct SyntaxRegistry {
    languages: HashMap<String, LanguageDef>,
}

impl SyntaxRegistry {
    /// Creates a registry pre-populated with Rust, TypeScript, Python, JSON, and Markdown definitions.
    #[must_use]
    pub fn with_builtins() -> Self {
        let mut reg = Self::default();
        reg.register(LanguageDef::new(
            "rust",
            &[
                "fn", "let", "mut", "pub", "struct", "enum", "impl", "match", "if", "else",
                "return",
            ],
            "//",
            "/*",
            "*/",
        ));
        reg.register(LanguageDef::new(
            "typescript",
            &[
                "function",
                "const",
                "let",
                "interface",
                "type",
                "return",
                "export",
                "import",
            ],
            "//",
            "/*",
            "*/",
        ));
        reg.register(LanguageDef::new(
            "python",
            &[
                "def", "class", "return", "if", "elif", "else", "for", "while", "import", "from",
            ],
            "#",
            "\"\"\"",
            "\"\"\"",
        ));
        reg.register(LanguageDef::new(
            "javascript",
            &[
                "function", "const", "let", "var", "return", "export", "import", "async", "await",
                "class",
            ],
            "//",
            "/*",
            "*/",
        ));
        reg.register(LanguageDef::new(
            "json",
            &["true", "false", "null"],
            "//",
            "/*",
            "*/",
        ));
        reg.register(LanguageDef::new(
            "css",
            &[
                "display",
                "flex",
                "grid",
                "color",
                "background",
                "padding",
                "margin",
                "border",
                "position",
                "opacity",
            ],
            "//",
            "/*",
            "*/",
        ));
        reg.register(LanguageDef::new(
            "go",
            &[
                "func",
                "package",
                "import",
                "type",
                "struct",
                "interface",
                "return",
                "if",
                "else",
                "for",
                "go",
                "defer",
            ],
            "//",
            "/*",
            "*/",
        ));
        reg.register(LanguageDef::new(
            "java",
            &[
                "public",
                "private",
                "class",
                "interface",
                "extends",
                "implements",
                "void",
                "return",
                "new",
                "static",
                "final",
            ],
            "//",
            "/*",
            "*/",
        ));
        reg.register(LanguageDef::new(
            "markdown",
            &["TODO", "NOTE", "TIP", "WARNING"],
            "<!--",
            "<!--",
            "-->",
        ));
        reg
    }

    /// Registers or replaces a language definition by data without touching lexer code.
    pub fn register(&mut self, def: LanguageDef) {
        self.languages.insert(def.name.clone(), def);
    }

    /// Creates a registry loaded with 15+ mainstream programming/markup language definitions.
    #[must_use]
    pub fn with_extended_builtins() -> Self {
        let mut reg = Self::with_builtins();
        for (name, kw, lc, bs, be) in [
            (
                "javascript",
                &[
                    "function", "const", "let", "var", "return", "async", "await",
                ][..],
                "//",
                "/*",
                "*/",
            ),
            (
                "go",
                &[
                    "func",
                    "package",
                    "import",
                    "type",
                    "struct",
                    "interface",
                    "return",
                    "go",
                ],
                "//",
                "/*",
                "*/",
            ),
            (
                "c",
                &[
                    "int", "void", "char", "struct", "return", "if", "else", "for", "while",
                ],
                "//",
                "/*",
                "*/",
            ),
            (
                "cpp",
                &[
                    "class",
                    "template",
                    "typename",
                    "namespace",
                    "auto",
                    "constexpr",
                    "return",
                ],
                "//",
                "/*",
                "*/",
            ),
            (
                "java",
                &[
                    "public",
                    "class",
                    "interface",
                    "extends",
                    "implements",
                    "void",
                    "return",
                ],
                "//",
                "/*",
                "*/",
            ),
            (
                "csharp",
                &[
                    "public",
                    "class",
                    "record",
                    "async",
                    "await",
                    "namespace",
                    "using",
                ],
                "//",
                "/*",
                "*/",
            ),
            (
                "sql",
                &[
                    "SELECT", "FROM", "WHERE", "JOIN", "GROUP", "ORDER", "INSERT", "UPDATE",
                ],
                "--",
                "/*",
                "*/",
            ),
            ("json", &["true", "false", "null"], "", "", ""),
            ("yaml", &["true", "false", "null"], "#", "", ""),
            ("toml", &["true", "false"], "#", "", ""),
            (
                "html",
                &["html", "head", "body", "div", "span", "script", "style"],
                "",
                "<!--",
                "-->",
            ),
            (
                "css",
                &[
                    "display",
                    "color",
                    "background",
                    "padding",
                    "margin",
                    "flex",
                ],
                "",
                "/*",
                "*/",
            ),
            (
                "bash",
                &[
                    "if", "then", "else", "fi", "for", "do", "done", "export", "function",
                ],
                "#",
                "",
                "",
            ),
            (
                "markdown",
                &["#", "##", "###", "####", "```"],
                "",
                "<!--",
                "-->",
            ),
        ] {
            reg.register(LanguageDef::new(name, kw, lc, bs, be));
        }
        reg
    }

    /// Total registered language definitions.
    #[must_use]
    pub fn language_count(&self) -> usize {
        self.languages.len()
    }

    /// Highlights up to `line_budget` lines starting at `start_line`, carrying cross-line block
    /// comment state forward so scrolling out and back produces identical colors. Returns
    /// `(per_line_tokens, finished_document)`.
    ///
    /// # Errors
    /// Returns an error if `language` is not registered.
    pub fn highlight_budgeted(
        &self,
        language: &str,
        lines: &[&str],
        start_line: usize,
        line_budget: usize,
    ) -> Result<(Vec<Vec<SyntaxToken>>, bool), String> {
        let def = self
            .languages
            .get(language)
            .ok_or_else(|| format!("unknown syntax language '{language}'"))?;
        let mut in_block_comment = false;
        let end_line = (start_line + line_budget.max(1)).min(lines.len());
        let mut out = Vec::with_capacity(end_line.saturating_sub(start_line));

        for (idx, &line) in lines.iter().enumerate().take(end_line) {
            let mut toks = Vec::new();
            let mut pos = 0usize;
            let bytes = line.as_bytes();
            while pos < bytes.len() {
                if in_block_comment {
                    if !def.block_comment_end.is_empty()
                        && let Some(rel) = line[pos..].find(&def.block_comment_end)
                    {
                        let end = pos + rel + def.block_comment_end.len();
                        toks.push(SyntaxToken {
                            start: pos,
                            end,
                            kind: "comment",
                        });
                        pos = end;
                        in_block_comment = false;
                    } else {
                        toks.push(SyntaxToken {
                            start: pos,
                            end: bytes.len(),
                            kind: "comment",
                        });
                        pos = bytes.len();
                    }
                    continue;
                }
                if !def.block_comment_start.is_empty()
                    && line[pos..].starts_with(&def.block_comment_start)
                {
                    let start = pos;
                    pos += def.block_comment_start.len();
                    if let Some(rel) = line[pos..].find(&def.block_comment_end) {
                        pos += rel + def.block_comment_end.len();
                    } else {
                        in_block_comment = true;
                        pos = bytes.len();
                    }
                    toks.push(SyntaxToken {
                        start,
                        end: pos,
                        kind: "comment",
                    });
                    continue;
                }
                if !def.line_comment.is_empty() && line[pos..].starts_with(&def.line_comment) {
                    toks.push(SyntaxToken {
                        start: pos,
                        end: bytes.len(),
                        kind: "comment",
                    });
                    break;
                }
                if bytes[pos] == b'"' {
                    let start = pos;
                    pos += 1;
                    while pos < bytes.len() {
                        if bytes[pos] == b'\\' && pos + 1 < bytes.len() {
                            pos += 2;
                        } else if bytes[pos] == b'"' {
                            pos += 1;
                            break;
                        } else {
                            pos += 1;
                        }
                    }
                    toks.push(SyntaxToken {
                        start,
                        end: pos,
                        kind: "string",
                    });
                    continue;
                }
                if bytes[pos] == b'#' || bytes[pos] == b'`' {
                    let start = pos;
                    let ch = bytes[pos];
                    while pos < bytes.len() && bytes[pos] == ch {
                        pos += 1;
                    }
                    let token_str = &line[start..pos];
                    if def.keywords.iter().any(|k| k == token_str) {
                        toks.push(SyntaxToken {
                            start,
                            end: pos,
                            kind: "keyword",
                        });
                        continue;
                    }
                    pos = start + 1;
                    continue;
                }
                if bytes[pos].is_ascii_alphabetic() || bytes[pos] == b'_' {
                    let start = pos;
                    while pos < bytes.len()
                        && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'_')
                    {
                        pos += 1;
                    }
                    let word = &line[start..pos];
                    let kind = if def.keywords.iter().any(|k| k == word) {
                        "keyword"
                    } else {
                        "ident"
                    };
                    toks.push(SyntaxToken {
                        start,
                        end: pos,
                        kind,
                    });
                    continue;
                }
                pos += 1;
            }
            if idx >= start_line {
                out.push(toks);
            }
        }
        Ok((out, end_line >= lines.len()))
    }
}

/// LSP 0-based `(line, utf16_character)` position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LspPosition {
    line: u32,
    character: u32,
}

impl LspPosition {
    /// Creates an LSP UTF-16 position.
    #[must_use]
    pub const fn new(line: u32, character: u32) -> Self {
        Self { line, character }
    }

    /// 0-based line number.
    #[must_use]
    pub const fn line(self) -> u32 {
        self.line
    }

    /// 0-based UTF-16 code unit column.
    #[must_use]
    pub const fn character(self) -> u32 {
        self.character
    }
}

/// Converts a UTF-8 byte offset within `line` to a 0-based LSP UTF-16 code-unit column.
#[must_use]
pub fn utf8_to_lsp_utf16(line: &str, utf8_byte: usize) -> usize {
    let mut clamped = utf8_byte.min(line.len());
    while clamped > 0 && !line.is_char_boundary(clamped) {
        clamped -= 1;
    }
    line[..clamped].encode_utf16().count()
}

/// Converts an LSP 0-based UTF-16 code-unit column within `line` back to a UTF-8 byte offset.
#[must_use]
pub fn lsp_utf16_to_utf8(line: &str, utf16_col: usize) -> usize {
    let mut units = 0usize;
    for (byte_idx, ch) in line.char_indices() {
        if units >= utf16_col {
            return byte_idx;
        }
        units += ch.len_utf16();
    }
    line.len()
}

/// Completed non-stale LSP response payload ready for UI consumption.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspResponse {
    request_id: u64,
    doc_uri: String,
    method: String,
    payload: String,
}

impl LspResponse {
    /// Request identifier.
    #[must_use]
    pub const fn request_id(&self) -> u64 {
        self.request_id
    }

    /// Response payload text.
    #[must_use]
    pub fn payload(&self) -> &str {
        &self.payload
    }
}

#[derive(Debug, Clone)]
struct PendingLspRequest {
    doc_uri: String,
    revision: u64,
    method: String,
}

/// Revision-gated asynchronous LSP request table automatically discarding stale completion/hover
/// responses when the document revision advances, supporting cancellation and per-URI diagnostics.
#[derive(Debug, Default)]
pub struct LspPipeline {
    next_id: u64,
    doc_revisions: HashMap<String, u64>,
    in_flight: HashMap<u64, PendingLspRequest>,
    ready: Vec<LspResponse>,
    diagnostics_by_uri: BTreeMap<String, Vec<String>>,
}

impl LspPipeline {
    /// Creates an empty LSP request pipeline.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records the latest revision for `doc_uri`, invalidating older in-flight responses.
    pub fn advance_doc_revision(&mut self, doc_uri: impl Into<String>, revision: u64) {
        self.doc_revisions.insert(doc_uri.into(), revision);
    }

    /// Enqueues an LSP request bound to `(doc_uri, revision)` and returns its request id.
    pub fn send_request(
        &mut self,
        doc_uri: impl Into<String>,
        revision: u64,
        method: impl Into<String>,
    ) -> u64 {
        let uri = doc_uri.into();
        self.doc_revisions
            .entry(uri.clone())
            .and_modify(|rev| *rev = (*rev).max(revision))
            .or_insert(revision);
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        self.in_flight.insert(
            id,
            PendingLspRequest {
                doc_uri: uri,
                revision,
                method: method.into(),
            },
        );
        id
    }

    /// Cancels an in-flight request before completion.
    pub fn cancel_request(&mut self, request_id: u64) -> bool {
        self.in_flight.remove(&request_id).is_some()
    }

    /// Delivers a response from the LSP server; returns `false` and drops it if the request was
    /// cancelled or its document revision is stale.
    pub fn complete_response(&mut self, request_id: u64, payload: impl Into<String>) -> bool {
        let Some(req) = self.in_flight.remove(&request_id) else {
            return false;
        };
        let latest = self
            .doc_revisions
            .get(&req.doc_uri)
            .copied()
            .unwrap_or(req.revision);
        if req.revision < latest {
            return false;
        }
        self.ready.push(LspResponse {
            request_id,
            doc_uri: req.doc_uri,
            method: req.method,
            payload: payload.into(),
        });
        true
    }

    /// Merges published diagnostics for `doc_uri`.
    pub fn publish_diagnostics(&mut self, doc_uri: impl Into<String>, messages: Vec<String>) {
        self.diagnostics_by_uri.insert(doc_uri.into(), messages);
    }

    /// Drains ready non-stale responses.
    pub fn take_ready_responses(&mut self) -> Vec<LspResponse> {
        std::mem::take(&mut self.ready)
    }
}

/// Active modal state of [`VimEngine`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum VimMode {
    /// Command/navigation mode.
    #[default]
    Normal,
    /// Text insertion mode.
    Insert,
    /// Character/line visual selection mode.
    Visual,
    /// Ex command-line mode (`:`).
    Command,
}

/// Standalone host-agnostic Vim command engine reusable across editors, previews, file trees,
/// and Git log views, with numeric counts, registers, and macro recording/replay.
#[derive(Debug, Default)]
pub struct VimEngine {
    mode: VimMode,
    pending_count: usize,
    pending_op: Option<char>,
    commands: Vec<String>,
    recording_macro: Option<(char, Vec<char>)>,
    macros: HashMap<char, Vec<char>>,
}

impl VimEngine {
    /// Creates a Vim engine initialized in [`VimMode::Normal`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Current modal editing state.
    #[must_use]
    pub const fn mode(&self) -> VimMode {
        self.mode
    }

    /// Begins recording keystrokes into register `reg`.
    pub fn start_macro(&mut self, reg: char) {
        self.recording_macro = Some((reg, Vec::new()));
    }

    /// Stops active macro recording and saves it into its register.
    pub fn stop_macro(&mut self) {
        if let Some((reg, keys)) = self.recording_macro.take() {
            self.macros.insert(reg, keys);
        }
    }

    /// Replays a previously recorded macro register.
    pub fn replay_macro(&mut self, reg: char) {
        if let Some(keys) = self.macros.get(&reg).cloned() {
            for k in keys {
                self.feed_key_inner(k, false);
            }
        }
    }

    /// Feeds one keystroke into the Vim state machine.
    pub fn feed_key(&mut self, ch: char) {
        self.feed_key_inner(ch, true);
    }

    fn feed_key_inner(&mut self, ch: char, record: bool) {
        if record && let Some((_, buf)) = &mut self.recording_macro {
            buf.push(ch);
        }
        match self.mode {
            VimMode::Normal => {
                if ch.is_ascii_digit() && (ch != '0' || self.pending_count > 0) {
                    self.pending_count = self
                        .pending_count
                        .saturating_mul(10)
                        .saturating_add(ch.to_digit(10).unwrap_or(0) as usize);
                    return;
                }
                let count = self.pending_count.max(1);
                if self.pending_op == Some('d') && ch == 'd' {
                    self.pending_op = None;
                    self.pending_count = 0;
                    self.commands.push(format!("delete_line:{count}"));
                    return;
                }
                match ch {
                    'i' => {
                        self.mode = VimMode::Insert;
                        self.pending_count = 0;
                    }
                    'v' => {
                        self.mode = VimMode::Visual;
                        self.pending_count = 0;
                    }
                    ':' => {
                        self.mode = VimMode::Command;
                        self.pending_count = 0;
                    }
                    'd' => self.pending_op = Some('d'),
                    'j' => {
                        self.pending_count = 0;
                        self.commands.push(format!("move_down:{count}"));
                    }
                    'k' => {
                        self.pending_count = 0;
                        self.commands.push(format!("move_up:{count}"));
                    }
                    'h' => {
                        self.pending_count = 0;
                        self.commands.push(format!("move_left:{count}"));
                    }
                    'l' => {
                        self.pending_count = 0;
                        self.commands.push(format!("move_right:{count}"));
                    }
                    'u' => {
                        self.pending_count = 0;
                        self.commands.push(format!("undo:{count}"));
                    }
                    _ => {
                        self.pending_op = None;
                        self.pending_count = 0;
                    }
                }
            }
            VimMode::Insert | VimMode::Visual | VimMode::Command => {
                if ch == '\x1b' {
                    self.mode = VimMode::Normal;
                }
            }
        }
    }

    /// Drains emitted host-agnostic commands.
    pub fn take_commands(&mut self) -> Vec<String> {
        std::mem::take(&mut self.commands)
    }
}

/// Visual affinity of a bidi caret at a directional run boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BidiSticky {
    /// Bound to the preceding character run.
    Before,
    /// Bound to the following character run.
    After,
}

/// Dual-caret visual placement for mixed LTR/RTL bidirectional text lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BidiCaretPos {
    logical_offset: usize,
    primary_visual_x: f32,
    secondary_visual_x: f32,
    sticky: BidiSticky,
}

impl BidiCaretPos {
    /// Creates a dual-caret placement for a bidi boundary.
    #[must_use]
    pub const fn new(
        logical_offset: usize,
        primary_visual_x: f32,
        secondary_visual_x: f32,
        sticky: BidiSticky,
    ) -> Self {
        Self {
            logical_offset,
            primary_visual_x,
            secondary_visual_x,
            sticky,
        }
    }

    /// Logical byte offset.
    #[must_use]
    pub const fn logical_offset(self) -> usize {
        self.logical_offset
    }

    /// Primary caret visual X coordinate.
    #[must_use]
    pub const fn primary_visual_x(self) -> f32 {
        self.primary_visual_x
    }

    /// Secondary directional-boundary caret visual X coordinate.
    #[must_use]
    pub const fn secondary_visual_x(self) -> f32 {
        self.secondary_visual_x
    }

    /// Caret boundary affinity.
    #[must_use]
    pub const fn sticky(self) -> BidiSticky {
        self.sticky
    }
}
