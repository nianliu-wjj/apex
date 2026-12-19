//! V3 professional editor utilities: completion list popup state, auto-indent & bracket matching,
//! search/replace UI model, symbol jump index, rich HTML clipboard round-trip, and keymap presets.

/// Semantic category of an autocomplete entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    /// Function or free procedure.
    Function,
    /// Struct or trait method.
    Method,
    /// Macro invocation.
    Macro,
    /// Struct/enum/type name.
    Type,
    /// Local variable or field.
    Variable,
    /// Language keyword.
    Keyword,
}

/// Single autocomplete candidate inside [`CompletionList`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    label: String,
    kind: CompletionKind,
    insert_text: String,
    detail: Option<String>,
}

impl CompletionItem {
    /// Creates an autocomplete item.
    #[must_use]
    pub fn new(
        label: impl Into<String>,
        kind: CompletionKind,
        insert_text: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            kind,
            insert_text: insert_text.into(),
            detail: None,
        }
    }

    /// Display label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Candidate kind.
    #[must_use]
    pub const fn kind(&self) -> CompletionKind {
        self.kind
    }

    /// Snippet/text inserted on accept.
    #[must_use]
    pub fn insert_text(&self) -> &str {
        &self.insert_text
    }
}

/// Filterable, keyboard-navigable completion popup state.
#[derive(Debug, Clone)]
pub struct CompletionList {
    all_items: Vec<CompletionItem>,
    filtered_indices: Vec<usize>,
    selected: usize,
}

impl CompletionList {
    /// Creates a completion list showing all `items`.
    #[must_use]
    pub fn new(items: Vec<CompletionItem>) -> Self {
        let filtered_indices = (0..items.len()).collect();
        Self {
            all_items: items,
            filtered_indices,
            selected: 0,
        }
    }

    /// Filters candidates case-insensitively by prefix `query` and resets selection to 0.
    pub fn filter(&mut self, query: &str) {
        let q = query.to_ascii_lowercase();
        self.filtered_indices = self
            .all_items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.label.to_ascii_lowercase().starts_with(&q))
            .map(|(i, _)| i)
            .collect();
        self.selected = 0;
    }

    /// Visible filtered candidates.
    #[must_use]
    pub fn visible_items(&self) -> Vec<&CompletionItem> {
        self.filtered_indices
            .iter()
            .filter_map(|&i| self.all_items.get(i))
            .collect()
    }

    /// Moves selection downward with wrap-around.
    pub fn select_next(&mut self) {
        if !self.filtered_indices.is_empty() {
            self.selected = (self.selected + 1) % self.filtered_indices.len();
        }
    }

    /// Moves selection upward with wrap-around.
    pub fn select_prev(&mut self) {
        if !self.filtered_indices.is_empty() {
            self.selected =
                (self.selected + self.filtered_indices.len() - 1) % self.filtered_indices.len();
        }
    }

    /// Currently highlighted completion item.
    #[must_use]
    pub fn selected_item(&self) -> Option<&CompletionItem> {
        let &idx = self.filtered_indices.get(self.selected)?;
        self.all_items.get(idx)
    }
}

/// Auto-indent, bracket matching, and auto-closing pair engine.
#[derive(Debug, Clone, Copy)]
pub struct IndentEngine {
    indent_width: usize,
    use_tabs: bool,
}

impl IndentEngine {
    /// Creates a space-based indentation engine of `width` spaces per level.
    #[must_use]
    pub fn spaces(width: usize) -> Self {
        Self {
            indent_width: width.clamp(1, 8),
            use_tabs: false,
        }
    }

    /// Creates a tab-based indentation engine with display tab stop `width`.
    #[must_use]
    pub fn tabs(width: usize) -> Self {
        Self {
            indent_width: width.clamp(1, 8),
            use_tabs: true,
        }
    }

    /// Computes leading whitespace for the new line following `previous_line`, indenting one extra
    /// level after `{`, `(`, `[`, or `:`.
    #[must_use]
    pub fn auto_indent_after_newline(&self, previous_line: &str) -> String {
        let leading: String = previous_line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        let trimmed = previous_line.trim_end();
        let opens_block = trimmed.ends_with('{')
            || trimmed.ends_with('(')
            || trimmed.ends_with('[')
            || trimmed.ends_with(':');
        if opens_block {
            let step = if self.use_tabs {
                String::from("\t")
            } else {
                " ".repeat(self.indent_width)
            };
            format!("{leading}{step}")
        } else {
            leading
        }
    }

    /// Returns the matching closing delimiter for auto-close insertion.
    #[must_use]
    pub const fn auto_close_pair(self, ch: char) -> Option<char> {
        match ch {
            '(' => Some(')'),
            '[' => Some(']'),
            '{' => Some('}'),
            '"' => Some('"'),
            '\'' => Some('\''),
            _ => None,
        }
    }

    /// Finds the byte index of the matching bracket paired with the delimiter at `byte_pos`.
    #[must_use]
    pub fn find_matching_bracket(&self, text: &str, byte_pos: usize) -> Option<usize> {
        let bytes = text.as_bytes();
        let ch = *bytes.get(byte_pos)?;
        let (target, forward) = match ch {
            b'(' => (b')', true),
            b'[' => (b']', true),
            b'{' => (b'}', true),
            b')' => (b'(', false),
            b']' => (b'[', false),
            b'}' => (b'{', false),
            _ => return None,
        };
        let mut depth = 0usize;
        if forward {
            for (idx, &b) in bytes.iter().enumerate().skip(byte_pos) {
                if b == ch {
                    depth += 1;
                } else if b == target {
                    depth -= 1;
                    if depth == 0 {
                        return Some(idx);
                    }
                }
            }
        } else {
            for idx in (0..=byte_pos).rev() {
                let b = bytes[idx];
                if b == ch {
                    depth += 1;
                } else if b == target {
                    depth -= 1;
                    if depth == 0 {
                        return Some(idx);
                    }
                }
            }
        }
        None
    }
}

/// Interactive search-and-replace panel state model.
#[derive(Debug, Clone)]
pub struct SearchReplaceState {
    query: String,
    replacement: String,
    matches: Vec<usize>,
    active: usize,
}

impl SearchReplaceState {
    /// Creates a search/replace state for `(query, replacement)`.
    #[must_use]
    pub fn new(query: impl Into<String>, replacement: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            replacement: replacement.into(),
            matches: Vec::new(),
            active: 0,
        }
    }

    /// Recomputes match byte offsets across `document`.
    pub fn refresh(&mut self, document: &str) {
        self.matches.clear();
        if self.query.is_empty() {
            return;
        }
        let mut offset = 0usize;
        while let Some(rel) = document[offset..].find(&self.query) {
            let abs = offset + rel;
            self.matches.push(abs);
            offset = abs + self.query.len();
        }
        self.active = 0;
    }

    /// Total match count.
    #[must_use]
    pub fn match_count(&self) -> usize {
        self.matches.len()
    }

    /// Advances to the next match with wrap-around.
    pub fn next_match(&mut self) {
        if !self.matches.is_empty() {
            self.active = (self.active + 1) % self.matches.len();
        }
    }

    /// Active match index.
    #[must_use]
    pub const fn active_index(&self) -> usize {
        self.active
    }

    /// Replaces all matches in `document`.
    #[must_use]
    pub fn replace_all(&self, document: &str) -> String {
        if self.query.is_empty() {
            document.to_string()
        } else {
            document.replace(&self.query, &self.replacement)
        }
    }
}

/// Indexed source symbol location for Go-To-Symbol navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolEntry {
    name: String,
    kind: &'static str,
    line: usize,
}

impl SymbolEntry {
    /// Symbol name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 0-based definition line number.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Symbol kind (`"fn"`, `"struct"`, `"enum"`, `"class"`, `"def"`).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind
    }
}

/// Fast single-pass symbol outline index supporting Go-To-Symbol filtering.
#[derive(Debug, Default, Clone)]
pub struct SymbolIndex {
    entries: Vec<SymbolEntry>,
}

impl SymbolIndex {
    /// Scans `source` for function, struct, enum, class, and method declarations.
    #[must_use]
    pub fn scan(source: &str) -> Self {
        let mut entries = Vec::new();
        for (line_idx, raw) in source.lines().enumerate() {
            let trimmed = raw.trim_start();
            for (prefix, kind) in [
                ("pub fn ", "fn"),
                ("fn ", "fn"),
                ("pub struct ", "struct"),
                ("struct ", "struct"),
                ("pub enum ", "enum"),
                ("enum ", "enum"),
                ("class ", "class"),
                ("def ", "def"),
            ] {
                if let Some(rest) = trimmed.strip_prefix(prefix) {
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if !name.is_empty() {
                        entries.push(SymbolEntry {
                            name,
                            kind,
                            line: line_idx,
                        });
                    }
                    break;
                }
            }
        }
        Self { entries }
    }

    /// Case-insensitive substring symbol lookup.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<&SymbolEntry> {
        let q = query.to_ascii_lowercase();
        self.entries
            .iter()
            .filter(|e| e.name.to_ascii_lowercase().contains(&q))
            .collect()
    }
}

/// Clipboard HTML round-trip serializer/deserializer for rich document paragraphs.
#[derive(Debug, Default)]
pub struct RichHtmlCodec;

impl RichHtmlCodec {
    /// Serializes paragraphs into HTML-entity-escaped `<p>…</p>` clipboard markup.
    #[must_use]
    pub fn paragraphs_to_html(paragraphs: &[&str]) -> String {
        paragraphs
            .iter()
            .map(|p| format!("<p>{}</p>", escape_html_entities(p)))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Parses `<p>…</p>` HTML fragments back into plain text paragraphs, stripping inline tags
    /// and unescaping standard HTML entities.
    #[must_use]
    pub fn html_to_paragraphs(html: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = html;
        while let Some(start) = rest.find("<p>") {
            let after = &rest[start + 3..];
            if let Some(end) = after.find("</p>") {
                out.push(unescape_html_entities(&strip_html_tags(&after[..end])));
                rest = &after[end + 4..];
            } else {
                break;
            }
        }
        if out.is_empty() && !html.trim().is_empty() {
            out.push(unescape_html_entities(&strip_html_tags(html)));
        }
        out
    }
}

fn escape_html_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_html_entities(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Built-in editor keybinding presets (Vim / Emacs / Sublime).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKeymapPreset {
    /// Modal Vim bindings.
    Vim,
    /// Chorded Emacs bindings.
    Emacs,
    /// Multi-cursor Sublime/VSCode bindings.
    Sublime,
}

impl EditorKeymapPreset {
    /// All three built-in keymap presets.
    pub const ALL: [Self; 3] = [Self::Vim, Self::Emacs, Self::Sublime];
}
