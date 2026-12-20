//! Incremental streaming Markdown parser guaranteeing `incremental(chunks) == parse_markdown(full)`.

use crate::markdown::ast::{Block, BlockUpdate, Inline};
use crate::markdown::sanitize::sanitize_url;

/// Parses a complete Markdown document into a list of [`Block`] nodes.
#[must_use]
pub fn parse_markdown(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let lines: Vec<&str> = source
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block: ```lang
        if let Some(rest) = trimmed.strip_prefix("```") {
            let language = rest.trim().to_owned();
            let mut code_lines = Vec::new();
            i += 1;
            while i < lines.len() {
                if lines[i].trim().starts_with("```") {
                    i += 1;
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            blocks.push(Block::CodeBlock {
                language,
                code: code_lines.join("\n"),
            });
            continue;
        }

        // Display math block: $$
        if trimmed == "$$" {
            let mut expr_lines = Vec::new();
            i += 1;
            while i < lines.len() {
                if lines[i].trim() == "$$" {
                    i += 1;
                    break;
                }
                expr_lines.push(lines[i]);
                i += 1;
            }
            blocks.push(Block::MathBlock(expr_lines.join("\n")));
            continue;
        }

        // Thematic break
        if is_thematic_break(trimmed) {
            blocks.push(Block::ThematicBreak);
            i += 1;
            continue;
        }

        // ATX Heading
        if let Some((level, content)) = parse_heading_line(trimmed) {
            blocks.push(Block::Heading {
                level,
                inlines: parse_inlines(content),
            });
            i += 1;
            continue;
        }

        // Block quote
        if trimmed.starts_with('>') {
            let mut quote_lines = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some(stripped) = t.strip_prefix('>') {
                    quote_lines.push(stripped.trim_start());
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::BlockQuote(parse_inlines(&quote_lines.join(" "))));
            continue;
        }

        // Unordered or ordered list
        if let Some((ordered, _)) = parse_list_item(trimmed) {
            let mut items = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some((item_ordered, text)) = parse_list_item(t)
                    && item_ordered == ordered
                {
                    items.push(parse_inlines(text));
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::List { ordered, items });
            continue;
        }

        // Paragraph: collect contiguous plain lines until blank or block starter.
        let mut para_lines = Vec::new();
        while i < lines.len() {
            let t = lines[i].trim();
            if t.is_empty()
                || t.starts_with("```")
                || t == "$$"
                || is_thematic_break(t)
                || parse_heading_line(t).is_some()
                || t.starts_with('>')
                || parse_list_item(t).is_some()
            {
                break;
            }
            para_lines.push(t);
            i += 1;
        }
        blocks.push(Block::Paragraph(parse_inlines(&para_lines.join(" "))));
    }

    blocks
}

fn is_thematic_break(trimmed: &str) -> bool {
    if trimmed.len() < 3 {
        return false;
    }
    let mut chars = trimmed.chars().filter(|c| !c.is_whitespace());
    let Some(first) = chars.next() else {
        return false;
    };
    if !matches!(first, '-' | '*' | '_') {
        return false;
    }
    let count = 1 + chars.take_while(|&c| c == first).count();
    let total_non_ws = trimmed.chars().filter(|c| !c.is_whitespace()).count();
    count >= 3 && count == total_non_ws
}

fn parse_heading_line(trimmed: &str) -> Option<(u8, &str)> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t') {
        Some((hashes as u8, rest.trim()))
    } else {
        None
    }
}

fn parse_list_item(trimmed: &str) -> Option<(bool, &str)> {
    for prefix in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return Some((false, rest.trim()));
        }
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0
        && let Some(after) = trimmed[digits..].strip_prefix(". ")
    {
        return Some((true, after.trim()));
    }
    None
}

/// Parses inline Markdown formatting (`**strong**`, `*em*`, `` `code` ``, `$math$`, `[label](url)`).
#[must_use]
pub fn parse_inlines(input: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        // Inline code: `...`
        if bytes[i] == b'`'
            && let Some(end_rel) = input[i + 1..].find('`')
        {
            flush_plain(&mut plain, &mut out);
            let inner = &input[i + 1..i + 1 + end_rel];
            out.push(Inline::Code(inner.to_owned()));
            i += 2 + end_rel;
            continue;
        }

        // Inline math: $...$ (non-empty)
        if bytes[i] == b'$'
            && i + 1 < bytes.len()
            && bytes[i + 1] != b'$'
            && let Some(end_rel) = input[i + 1..].find('$')
            && end_rel > 0
        {
            flush_plain(&mut plain, &mut out);
            let inner = &input[i + 1..i + 1 + end_rel];
            out.push(Inline::MathInline(inner.to_owned()));
            i += 2 + end_rel;
            continue;
        }

        // Strong: **...**
        if input[i..].starts_with("**")
            && let Some(end_rel) = input[i + 2..].find("**")
            && end_rel > 0
        {
            flush_plain(&mut plain, &mut out);
            out.push(Inline::Strong(input[i + 2..i + 2 + end_rel].to_owned()));
            i += 4 + end_rel;
            continue;
        }

        // Emphasis: *...*
        if bytes[i] == b'*'
            && let Some(end_rel) = input[i + 1..].find('*')
            && end_rel > 0
        {
            flush_plain(&mut plain, &mut out);
            out.push(Inline::Emphasis(input[i + 1..i + 1 + end_rel].to_owned()));
            i += 2 + end_rel;
            continue;
        }

        // Link: [label](url)
        if bytes[i] == b'['
            && let Some(close_bracket) = input[i + 1..].find("](")
        {
            let url_start = i + 1 + close_bracket + 2;
            if let Some(close_paren) = input[url_start..].find(')') {
                flush_plain(&mut plain, &mut out);
                let label = &input[i + 1..i + 1 + close_bracket];
                let raw_url = &input[url_start..url_start + close_paren];
                let safe_url = sanitize_url(raw_url).unwrap_or_default();
                out.push(Inline::Link {
                    label: label.to_owned(),
                    url: safe_url,
                });
                i = url_start + close_paren + 1;
                continue;
            }
        }

        let Some(ch) = input[i..].chars().next() else {
            break;
        };
        plain.push(ch);
        i += ch.len_utf8();
    }

    flush_plain(&mut plain, &mut out);
    out
}

fn flush_plain(plain: &mut String, out: &mut Vec<Inline>) {
    if !plain.is_empty() {
        out.push(Inline::Text(std::mem::take(plain)));
    }
}

/// Incremental streaming Markdown parser that emits minimal [`BlockUpdate`] diffs per chunk
/// while strictly guaranteeing equivalence with [`parse_markdown`] on the full buffer.
#[derive(Debug, Default, Clone)]
pub struct StreamParser {
    buffer: String,
    blocks: Vec<Block>,
}

impl StreamParser {
    /// Creates an empty streaming parser.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a UTF-8 stream chunk (even partial tokens or single bytes across UTF-8 chars)
    /// and returns incremental block diffs against the previous state.
    pub fn append(&mut self, chunk: &str) -> Vec<BlockUpdate> {
        if chunk.is_empty() {
            return Vec::new();
        }
        self.buffer.push_str(chunk);
        let parsed = parse_markdown(&self.buffer);
        let mut updates = Vec::new();
        let common = self.blocks.len().min(parsed.len());
        for (idx, block) in parsed.iter().enumerate().take(common) {
            if self.blocks[idx] != *block {
                updates.push(BlockUpdate::Replace {
                    index: idx,
                    block: block.clone(),
                });
            }
        }
        for (idx, block) in parsed.iter().enumerate().skip(common) {
            updates.push(BlockUpdate::Append {
                index: idx,
                block: block.clone(),
            });
        }
        #[cfg(feature = "logging")]
        crate::log::trace!(
            target: "apex.markdown",
            chunk_len = chunk.len(),
            updates = updates.len(),
            "markdown stream chunk processed"
        );
        self.blocks = parsed;
        updates
    }

    /// Returns the current parsed blocks.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Returns the accumulated raw Markdown source.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.buffer
    }
}
