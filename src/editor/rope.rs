//! Persistent chunked copy-on-write UTF-8 Rope with O(log n) byte and line indexing.

use std::ops::Range;
use std::sync::Arc;

use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete};

use crate::editor::error::EditorError;

const CHUNK_TARGET_BYTES: usize = 4096;
const CHUNK_MAX_BYTES: usize = 8192;

#[derive(Debug, Clone)]
struct Chunk {
    text: String,
    newlines: usize,
}

impl Chunk {
    fn new(text: String) -> Self {
        let newlines = text.bytes().filter(|&b| b == b'\n').count();
        Self { text, newlines }
    }
}

/// Persistent UTF-8 text buffer supporting million-line documents, O(1) structural snapshots,
/// copy-on-write edits, and logarithmic byte/line lookups.
#[derive(Debug, Clone)]
pub struct Rope {
    chunks: Arc<Vec<Arc<Chunk>>>,
    /// Prefix sum of byte offsets: `byte_prefix[i]` is the start byte of chunk `i`.
    byte_prefix: Arc<Vec<usize>>,
    /// Prefix sum of newline counts: `line_prefix[i]` is the newline count before chunk `i`.
    line_prefix: Arc<Vec<usize>>,
}

impl Default for Rope {
    fn default() -> Self {
        Self::from_str("")
    }
}

impl PartialEq for Rope {
    fn eq(&self, other: &Self) -> bool {
        if self.len_bytes() != other.len_bytes() || self.len_lines() != other.len_lines() {
            return false;
        }
        self.to_string_owned() == other.to_string_owned()
    }
}

impl Eq for Rope {}

impl Rope {
    /// Builds a chunked [`Rope`] from a UTF-8 string slice in linear time.
    #[must_use]
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(text: &str) -> Self {
        if text.is_empty() {
            return Self {
                chunks: Arc::new(Vec::new()),
                byte_prefix: Arc::new(vec![0]),
                line_prefix: Arc::new(vec![0]),
            };
        }
        let estimated = (text.len() / CHUNK_TARGET_BYTES).saturating_add(1);
        let mut chunks = Vec::with_capacity(estimated);
        let mut cursor = 0usize;
        while cursor < text.len() {
            let mut end = (cursor + CHUNK_TARGET_BYTES).min(text.len());
            while end < text.len() && !text.is_char_boundary(end) {
                end += 1;
            }
            chunks.push(Arc::new(Chunk::new(text[cursor..end].to_owned())));
            cursor = end;
        }
        Self::from_chunks(chunks)
    }

    fn from_chunks(chunks: Vec<Arc<Chunk>>) -> Self {
        let mut byte_prefix = Vec::with_capacity(chunks.len() + 1);
        let mut line_prefix = Vec::with_capacity(chunks.len() + 1);
        byte_prefix.push(0);
        line_prefix.push(0);
        let mut total_bytes = 0usize;
        let mut total_lines = 0usize;
        for chunk in &chunks {
            total_bytes += chunk.text.len();
            total_lines += chunk.newlines;
            byte_prefix.push(total_bytes);
            line_prefix.push(total_lines);
        }
        Self {
            chunks: Arc::new(chunks),
            byte_prefix: Arc::new(byte_prefix),
            line_prefix: Arc::new(line_prefix),
        }
    }

    /// Returns total document length in UTF-8 bytes.
    #[must_use]
    pub fn len_bytes(&self) -> usize {
        self.byte_prefix.last().copied().unwrap_or(0)
    }

    /// Returns whether the rope contains zero bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len_bytes() == 0
    }

    /// Returns total logical line count (always at least 1, even for an empty document).
    #[must_use]
    pub fn len_lines(&self) -> usize {
        self.line_prefix.last().copied().unwrap_or(0) + 1
    }

    /// Returns whether `offset` is a valid UTF-8 character boundary in `0..=len_bytes()`.
    #[must_use]
    pub fn is_char_boundary(&self, offset: usize) -> bool {
        if offset == 0 || offset == self.len_bytes() {
            return true;
        }
        if offset > self.len_bytes() {
            return false;
        }
        let chunk_idx = self.chunk_index_for_byte(offset);
        let local = offset - self.byte_prefix[chunk_idx];
        self.chunks[chunk_idx].text.is_char_boundary(local)
    }

    /// Finds the preceding or following Unicode grapheme boundary without flattening the rope.
    /// Returns `None` at the respective document edge or for an invalid UTF-8 cursor.
    #[must_use]
    pub fn adjacent_grapheme(&self, offset: usize, backward: bool) -> Option<usize> {
        let len = self.len_bytes();
        if !self.is_char_boundary(offset)
            || (backward && offset == 0)
            || (!backward && offset == len)
        {
            return None;
        }
        let index = self.chunk_index_for_byte(if backward { offset - 1 } else { offset });
        self.grapheme_query(offset, index, |cursor, chunk, start| {
            if backward {
                cursor.prev_boundary(chunk, start)
            } else {
                cursor.next_boundary(chunk, start)
            }
        })
    }

    /// Snaps a valid UTF-8 offset to the first byte of its Unicode grapheme.
    #[must_use]
    pub fn floor_grapheme_boundary(&self, offset: usize) -> Option<usize> {
        if !self.is_char_boundary(offset) {
            return None;
        }
        if offset == 0 || offset == self.len_bytes() {
            return Some(offset);
        }
        self.grapheme_query(
            offset,
            self.chunk_index_for_byte(offset),
            |cursor, chunk, start| {
                cursor
                    .is_boundary(chunk, start)
                    .map(|yes| yes.then_some(offset))
            },
        )
        .or_else(|| self.adjacent_grapheme(offset, true))
    }

    fn grapheme_query(
        &self,
        offset: usize,
        mut index: usize,
        mut query: impl FnMut(
            &mut GraphemeCursor,
            &str,
            usize,
        ) -> Result<Option<usize>, GraphemeIncomplete>,
    ) -> Option<usize> {
        let mut cursor = GraphemeCursor::new(offset, self.len_bytes(), true);
        loop {
            let chunk = &self.chunks[index].text;
            let start = self.byte_prefix[index];
            match query(&mut cursor, chunk, start) {
                Ok(boundary) => return boundary,
                Err(GraphemeIncomplete::PrevChunk) => index = index.checked_sub(1)?,
                Err(GraphemeIncomplete::NextChunk) => index += 1,
                Err(GraphemeIncomplete::PreContext(end)) => {
                    let i = self.chunk_index_for_byte(end.checked_sub(1)?);
                    let from = self.byte_prefix[i];
                    cursor.provide_context(self.chunks[i].text.get(..end - from)?, from);
                }
                Err(GraphemeIncomplete::InvalidOffset) => return None,
            }
        }
    }

    /// Counts Unicode scalar values in a checked UTF-8 range without copying it.
    #[must_use]
    pub fn char_count(&self, range: Range<usize>) -> Option<usize> {
        Some(
            self.text_fragments(range)?
                .map(|fragment| fragment.chars().count())
                .sum(),
        )
    }

    /// Locates a Unicode scalar column within a checked UTF-8 range, clamped to its end.
    #[must_use]
    pub fn byte_at_char(&self, range: Range<usize>, mut column: usize) -> Option<usize> {
        let mut byte = range.start;
        for fragment in self.text_fragments(range.clone())? {
            if let Some((offset, _)) = fragment.char_indices().nth(column) {
                return Some(byte + offset);
            }
            column -= fragment.chars().count();
            byte += fragment.len();
        }
        Some(range.end)
    }

    fn text_fragments(&self, range: Range<usize>) -> Option<impl Iterator<Item = &str>> {
        if range.start > range.end
            || !self.is_char_boundary(range.start)
            || !self.is_char_boundary(range.end)
        {
            return None;
        }
        let first = self.chunk_index_for_byte(range.start);
        let last = self.chunk_index_for_byte(range.end.saturating_sub(1)) + 1;
        let chunks = if range.is_empty() {
            &[]
        } else {
            &self.chunks[first..last]
        };
        Some(chunks.iter().enumerate().map(move |(index, chunk)| {
            let start = self.byte_prefix[first + index];
            &chunk.text
                [range.start.saturating_sub(start)..(range.end - start).min(chunk.text.len())]
        }))
    }

    /// Returns the zero-based line index containing `byte_offset`.
    ///
    /// # Errors
    /// Returns [`EditorError::InvalidOffset`] when `byte_offset > len_bytes()`.
    pub fn byte_to_line(&self, byte_offset: usize) -> Result<usize, EditorError> {
        let len = self.len_bytes();
        if byte_offset > len {
            return Err(EditorError::InvalidOffset {
                offset: byte_offset,
                doc_len: len,
            });
        }
        if len == 0 || byte_offset == 0 {
            return Ok(0);
        }
        if byte_offset == len {
            return Ok(self.len_lines() - 1);
        }
        let chunk_idx = self.chunk_index_for_byte(byte_offset);
        let local = byte_offset - self.byte_prefix[chunk_idx];
        let local_newlines = self.chunks[chunk_idx].text.as_bytes()[..local]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        Ok(self.line_prefix[chunk_idx] + local_newlines)
    }

    /// Returns the starting UTF-8 byte offset of zero-based `line`.
    ///
    /// # Errors
    /// Returns [`EditorError::LineOutOfBounds`] when `line >= len_lines()`.
    pub fn line_to_byte(&self, line: usize) -> Result<usize, EditorError> {
        let line_count = self.len_lines();
        if line >= line_count {
            return Err(EditorError::LineOutOfBounds { line, line_count });
        }
        if line == 0 {
            return Ok(0);
        }
        // Binary search the first chunk whose cumulative newline count reaches `line`.
        let chunk_idx = self
            .line_prefix
            .partition_point(|&nl| nl < line)
            .saturating_sub(1);
        let mut remaining = line - self.line_prefix[chunk_idx];
        let chunk_start = self.byte_prefix[chunk_idx];
        let bytes = self.chunks[chunk_idx].text.as_bytes();
        for (idx, &b) in bytes.iter().enumerate() {
            if b == b'\n' {
                remaining -= 1;
                if remaining == 0 {
                    return Ok(chunk_start + idx + 1);
                }
            }
        }
        Ok(self.len_bytes())
    }

    /// Extracts the UTF-8 contents of zero-based `line` (excluding trailing `\n`).
    ///
    /// # Errors
    /// Returns [`EditorError::LineOutOfBounds`] if `line >= len_lines()`.
    pub fn line_text(&self, line: usize) -> Result<String, EditorError> {
        let start = self.line_to_byte(line)?;
        let end = if line + 1 < self.len_lines() {
            self.line_to_byte(line + 1)?.saturating_sub(1)
        } else {
            self.len_bytes()
        };
        self.slice_to_string(start..end)
    }

    /// Copies the UTF-8 slice `range` into a newly allocated [`String`].
    ///
    /// # Errors
    /// Returns [`EditorError::InvalidRange`] on out-of-bounds or non-boundary byte indices.
    pub fn slice_to_string(&self, range: Range<usize>) -> Result<String, EditorError> {
        let len = self.len_bytes();
        if range.start > range.end
            || range.end > len
            || !self.is_char_boundary(range.start)
            || !self.is_char_boundary(range.end)
        {
            return Err(EditorError::InvalidRange {
                start: range.start,
                end: range.end,
                doc_len: len,
            });
        }
        if range.start == range.end {
            return Ok(String::new());
        }
        let mut out = String::with_capacity(range.end - range.start);
        let start_chunk = self.chunk_index_for_byte(range.start);
        let mut cursor = range.start;
        for chunk_idx in start_chunk..self.chunks.len() {
            let chunk_start = self.byte_prefix[chunk_idx];
            let chunk_end = self.byte_prefix[chunk_idx + 1];
            let lo = cursor.saturating_sub(chunk_start);
            let hi = range.end.min(chunk_end).saturating_sub(chunk_start);
            out.push_str(&self.chunks[chunk_idx].text[lo..hi]);
            cursor = range.end.min(chunk_end);
            if cursor >= range.end {
                break;
            }
        }
        Ok(out)
    }

    /// Returns a new [`Rope`] with `range` replaced by `replacement`, sharing all untouched chunks via `Arc`.
    ///
    /// # Errors
    /// Returns [`EditorError::InvalidRange`] when `range` is out of bounds or not on UTF-8 boundaries.
    pub fn replace(&self, range: Range<usize>, replacement: &str) -> Result<Self, EditorError> {
        let len = self.len_bytes();
        if range.start > range.end
            || range.end > len
            || !self.is_char_boundary(range.start)
            || !self.is_char_boundary(range.end)
        {
            return Err(EditorError::InvalidRange {
                start: range.start,
                end: range.end,
                doc_len: len,
            });
        }
        if self.chunks.is_empty() {
            return Ok(Self::from_str(replacement));
        }

        let start_chunk = if range.start == len {
            self.chunks.len() - 1
        } else {
            self.chunk_index_for_byte(range.start)
        };
        let end_chunk = if range.end == len {
            self.chunks.len() - 1
        } else {
            self.chunk_index_for_byte(range.end)
        };

        let mut next_chunks = Vec::with_capacity(self.chunks.len() + 2);
        for chunk in &self.chunks[..start_chunk] {
            next_chunks.push(Arc::clone(chunk));
        }

        let prefix_local = range.start - self.byte_prefix[start_chunk];
        let suffix_local = range.end - self.byte_prefix[end_chunk];
        let prefix = &self.chunks[start_chunk].text[..prefix_local];
        let suffix = &self.chunks[end_chunk].text[suffix_local..];

        let mut merged = String::with_capacity(prefix.len() + replacement.len() + suffix.len());
        merged.push_str(prefix);
        merged.push_str(replacement);
        merged.push_str(suffix);

        if merged.len() > CHUNK_MAX_BYTES {
            let mut pos = 0;
            while pos < merged.len() {
                let mut end = (pos + CHUNK_TARGET_BYTES).min(merged.len());
                while end < merged.len() && !merged.is_char_boundary(end) {
                    end += 1;
                }
                next_chunks.push(Arc::new(Chunk::new(merged[pos..end].to_owned())));
                pos = end;
            }
        } else if !merged.is_empty() {
            next_chunks.push(Arc::new(Chunk::new(merged)));
        }

        for chunk in &self.chunks[end_chunk + 1..] {
            next_chunks.push(Arc::clone(chunk));
        }

        Ok(Self::from_chunks(next_chunks))
    }

    /// Materializes the entire rope into an owned [`String`].
    #[must_use]
    pub fn to_string_owned(&self) -> String {
        let mut out = String::with_capacity(self.len_bytes());
        for chunk in self.chunks.iter() {
            out.push_str(&chunk.text);
        }
        out
    }

    fn chunk_index_for_byte(&self, byte_offset: usize) -> usize {
        let upper = self
            .byte_prefix
            .partition_point(|&start| start <= byte_offset);
        upper
            .saturating_sub(1)
            .min(self.chunks.len().saturating_sub(1))
    }
}
