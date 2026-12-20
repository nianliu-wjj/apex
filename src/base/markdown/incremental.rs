//! Incremental block-level Markdown document with `data-source-line` mapping, dirty-range
//! reparsing/serialization, and LiveMD-style active-cursor syntax decoration visibility.

use std::ops::Range;

use crate::markdown::ast::Block;
use crate::markdown::parser::parse_markdown;

/// One top-level Markdown block mapped to its exact source line interval (`start_line..end_line`).
#[derive(Debug, Clone, PartialEq)]
pub struct SourceBlock {
    block_id: u64,
    start_line: usize,
    end_line: usize,
    raw: String,
    block: Block,
}

impl SourceBlock {
    /// Stable monotonic block identifier preserved across edits to unrelated blocks.
    #[must_use]
    pub const fn block_id(&self) -> u64 {
        self.block_id
    }

    /// Inclusive zero-based starting source line.
    #[must_use]
    pub const fn start_line(&self) -> usize {
        self.start_line
    }

    /// Exclusive zero-based ending source line.
    #[must_use]
    pub const fn end_line(&self) -> usize {
        self.end_line
    }

    /// Original raw Markdown slice for O(1) incremental re-serialization.
    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Parsed block AST node.
    #[must_use]
    pub const fn block(&self) -> &Block {
        &self.block
    }
}

/// Instant-render syntax marker decoration indicating whether raw Markdown tokens (`# `, `**`, `` ` ``)
/// on `line` should be revealed (active cursor block) or visually folded (inactive block).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxDecoration {
    line: usize,
    marker: String,
    revealed: bool,
}

impl SyntaxDecoration {
    /// Zero-based source line containing the Markdown syntax marker.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Raw syntax marker token (e.g. `"# "`, `"**"`, `"```"`).
    #[must_use]
    pub fn marker(&self) -> &str {
        &self.marker
    }

    /// `true` when the active cursor lies within this block so markers are displayed verbatim.
    #[must_use]
    pub const fn revealed(&self) -> bool {
        self.revealed
    }
}

/// Block-partitioned Markdown document supporting dirty-block incremental reparsing,
/// cached block serialization, and source-line cursor mapping without full-document scans.
#[derive(Debug, Default, Clone)]
pub struct IncrementalDocument {
    blocks: Vec<SourceBlock>,
    next_block_id: u64,
}

impl IncrementalDocument {
    /// Splits `src` into line-mapped top-level [`SourceBlock`] entries.
    #[must_use]
    pub fn from_source(src: &str) -> Self {
        let mut doc = Self {
            blocks: Vec::new(),
            next_block_id: 1,
        };
        let chunks = split_raw_blocks(src, 0);
        for (start_line, end_line, raw) in chunks {
            let parsed = parse_markdown(&raw);
            let block = parsed
                .into_iter()
                .next()
                .unwrap_or(Block::Paragraph(Vec::new()));
            let block_id = doc.alloc_id();
            doc.blocks.push(SourceBlock {
                block_id,
                start_line,
                end_line,
                raw,
                block,
            });
        }
        doc
    }

    /// Returns all line-mapped top-level blocks in document order.
    #[must_use]
    pub fn blocks(&self) -> &[SourceBlock] {
        &self.blocks
    }

    /// Looks up the [`SourceBlock`] covering zero-based `line`.
    #[must_use]
    pub fn block_at_line(&self, line: usize) -> Option<&SourceBlock> {
        self.blocks
            .iter()
            .find(|b| line >= b.start_line && line < b.end_line)
    }

    /// Incrementally replaces the source lines intersecting `start_line..end_line` with `replacement`.
    ///
    /// Untouched blocks before and after the dirty span keep their stable `block_id` and cached AST;
    /// only the intersecting dirty blocks are reparsed, returning their new block index range.
    pub fn patch_lines(
        &mut self,
        start_line: usize,
        end_line: usize,
        replacement: &str,
    ) -> Range<usize> {
        let first_dirty = self
            .blocks
            .iter()
            .position(|b| b.end_line > start_line)
            .unwrap_or(self.blocks.len());
        let last_dirty = self
            .blocks
            .iter()
            .rposition(|b| b.start_line < end_line.max(start_line + 1))
            .map_or(first_dirty, |idx| idx + 1)
            .max(first_dirty);

        let anchor_line = self
            .blocks
            .get(first_dirty)
            .map_or(start_line, |b| b.start_line);
        let old_end_line = if last_dirty > first_dirty {
            self.blocks[last_dirty - 1].end_line
        } else {
            end_line
        };

        let chunks = split_raw_blocks(replacement, anchor_line);
        let mut rebuilt = Vec::with_capacity(chunks.len());
        let mut new_end_line = anchor_line;
        for (s_line, e_line, raw) in chunks {
            let parsed = parse_markdown(&raw);
            let block = parsed
                .into_iter()
                .next()
                .unwrap_or(Block::Paragraph(Vec::new()));
            let block_id = self.alloc_id();
            new_end_line = e_line;
            rebuilt.push(SourceBlock {
                block_id,
                start_line: s_line,
                end_line: e_line,
                raw,
                block,
            });
        }

        let new_count = rebuilt.len();
        let line_delta: isize = new_end_line as isize - old_end_line as isize;
        self.blocks.splice(first_dirty..last_dirty, rebuilt);

        // 只平移受影响块之后的行号区间，无需重新解析后续块。
        if line_delta != 0 {
            for block in self.blocks.iter_mut().skip(first_dirty + new_count) {
                block.start_line = (block.start_line as isize + line_delta).max(0) as usize;
                block.end_line = (block.end_line as isize + line_delta).max(0) as usize;
            }
        }
        first_dirty..(first_dirty + new_count)
    }

    /// Reconstructs the full Markdown text by stitching per-block cached slices.
    #[must_use]
    pub fn serialize_markdown(&self) -> String {
        let mut out = String::new();
        for (idx, block) in self.blocks.iter().enumerate() {
            if idx > 0 {
                out.push_str("\n\n");
            }
            out.push_str(&block.raw);
        }
        out
    }

    /// Computes instant-render syntax marker decorations for every block, revealing raw markers
    /// only in the block containing `cursor_line`.
    #[must_use]
    pub fn active_syntax_decorations(&self, cursor_line: usize) -> Vec<SyntaxDecoration> {
        let mut out = Vec::new();
        for block in &self.blocks {
            let active = cursor_line >= block.start_line && cursor_line < block.end_line;
            for (rel_idx, line) in block.raw.lines().enumerate() {
                let abs_line = block.start_line + rel_idx;
                let trimmed = line.trim_start();
                if let Some(hashes) = trimmed.strip_prefix('#') {
                    let count = 1 + hashes.bytes().take_while(|&b| b == b'#').count();
                    out.push(SyntaxDecoration {
                        line: abs_line,
                        marker: format!("{} ", "#".repeat(count)),
                        revealed: active,
                    });
                }
                if line.contains("**") {
                    out.push(SyntaxDecoration {
                        line: abs_line,
                        marker: String::from("**"),
                        revealed: active,
                    });
                }
                if trimmed.starts_with("```") {
                    out.push(SyntaxDecoration {
                        line: abs_line,
                        marker: String::from("```"),
                        revealed: active,
                    });
                }
            }
        }
        out
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_block_id;
        self.next_block_id = self.next_block_id.saturating_add(1);
        id
    }
}

/// Splits raw Markdown text into `(start_line, end_line, raw_text)` top-level blocks,
/// keeping fenced code blocks (` ``` `) and math blocks (`$$`) intact across blank lines.
fn split_raw_blocks(src: &str, base_line: usize) -> Vec<(usize, usize, String)> {
    let lines: Vec<&str> = src.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        if lines[i].trim().is_empty() {
            i += 1;
            continue;
        }
        let start = i;
        let trimmed = lines[i].trim_start();
        if trimmed.starts_with("```") {
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
        } else if trimmed == "$$" {
            i += 1;
            while i < lines.len() && lines[i].trim() != "$$" {
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
        } else {
            while i < lines.len() && !lines[i].trim().is_empty() {
                i += 1;
            }
        }
        blocks.push((base_line + start, base_line + i, lines[start..i].join("\n")));
    }
    blocks
}
