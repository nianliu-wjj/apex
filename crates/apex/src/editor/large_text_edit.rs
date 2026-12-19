//! Byte-addressed editing over an unchanged disk source and in-memory insertions.

use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use crate::editor::large_and_views::open_regular_file;

/// A disk-backed text buffer in current-document byte coordinates. Opening it does not read or
/// index the source. Edits retain untouched ranges on disk; reads are bounded by the caller's
/// buffer. The original file is never written by the editor and must not change while in use.
/// This is a byte buffer: BOM, line endings and invalid UTF-8 are not normalized or decoded.
#[derive(Debug)]
pub struct LargeTextEdit {
    file: File,
    pieces: Vec<Piece>,
    len: u64,
}

#[derive(Debug, Clone)]
enum Source {
    File,
    Insert(Arc<str>),
}

#[derive(Debug)]
struct Piece {
    source: Source,
    range: Range<u64>,
}

impl Piece {
    fn len(&self) -> u64 {
        self.range.end - self.range.start
    }

    fn slice(&self, range: Range<u64>) -> Self {
        Self {
            source: self.source.clone(),
            range: self.range.start + range.start..self.range.start + range.end,
        }
    }
}

impl LargeTextEdit {
    /// Opens a read-only file handle without scanning its contents. Only the file handle, length and initial
    /// source span are retained.
    ///
    /// # Errors
    /// Propagates open/metadata errors and rejects non-files.
    pub fn open(path: &Path) -> io::Result<Self> {
        let (file, len) = open_regular_file(path)?;
        let pieces = if len == 0 {
            Vec::new()
        } else {
            vec![Piece {
                source: Source::File,
                range: 0..len,
            }]
        };
        Ok(Self { file, pieces, len })
    }

    /// Length in bytes after in-memory edits.
    #[must_use]
    pub const fn len_bytes(&self) -> u64 {
        self.len
    }

    /// Whether the edited buffer contains no bytes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Fills up to `buf.len()` bytes at `offset`, stopping at document end. No UTF-8 alignment is
    /// required; callers can use this for bounded windows, including slices of very long lines.
    ///
    /// # Errors
    /// Rejects offsets beyond the end and propagates I/O errors, including a short source read.
    pub fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        if offset > self.len {
            return Err(invalid_range());
        }
        let (first, mut skip) = self.locate(offset);
        let mut filled = 0;
        for piece in &self.pieces[first..] {
            let count = (piece.len() - skip).min((buf.len() - filled) as u64) as usize;
            if count == 0 {
                break;
            }
            let start = piece.range.start + skip;
            let out = &mut buf[filled..filled + count];
            match &piece.source {
                Source::File => {
                    self.file.seek(SeekFrom::Start(start))?;
                    self.file.read_exact(out)?;
                }
                Source::Insert(text) => {
                    let start = start as usize;
                    out.copy_from_slice(&text.as_bytes()[start..start + count]);
                }
            }
            filled += count;
            skip = 0;
        }
        Ok(filled)
    }

    /// Reads a bounded UTF-8 window starting at a scalar boundary. When the buffer cuts a
    /// scalar before document end, returns the complete prefix without consuming that scalar.
    /// Use a buffer of at least four bytes to ensure progress on valid UTF-8.
    ///
    /// # Errors
    /// Propagates read errors and rejects malformed UTF-8, including an incomplete scalar
    /// at document end. A nonempty read from the middle of a scalar is invalid data.
    pub fn read_utf8_at<'a>(&mut self, offset: u64, buf: &'a mut [u8]) -> io::Result<&'a str> {
        let count = self.read_at(offset, buf)?;
        let bytes = &buf[..count];
        match std::str::from_utf8(bytes) {
            Ok(text) => Ok(text),
            Err(error) if error.error_len().is_none() && (count as u64) < self.len - offset => {
                std::str::from_utf8(&bytes[..error.valid_up_to()])
                    .map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
            }
            Err(error) => Err(io::Error::new(ErrorKind::InvalidData, error)),
        }
    }

    /// Replaces a current-document byte range with UTF-8 text without reading the replaced span.
    /// Edit boundaries must not fall on a UTF-8 continuation byte (except at document start/end).
    ///
    /// # Errors
    /// Rejects invalid ranges, split codepoints or length overflow; propagates source read errors.
    /// On an error the piece table is unchanged.
    pub fn replace(&mut self, range: Range<u64>, text: &str) -> io::Result<()> {
        if range.start > range.end || range.end > self.len {
            return Err(invalid_range());
        }
        let new_len = (self.len - (range.end - range.start))
            .checked_add(text.len() as u64)
            .ok_or_else(invalid_range)?;
        self.check_boundary(range.start)?;
        if range.end != range.start {
            self.check_boundary(range.end)?;
        } else if text.is_empty() {
            return Ok(());
        }
        let (first, left) = self.locate(range.start);
        let (last, right) = self.locate(range.end);
        let prefix = (left != 0).then(|| self.pieces[first].slice(0..left));
        let insert = (!text.is_empty()).then(|| Piece {
            source: Source::Insert(Arc::from(text)),
            range: 0..text.len() as u64,
        });
        let suffix = (right != 0).then(|| self.pieces[last].slice(right..self.pieces[last].len()));
        let end = last + usize::from(suffix.is_some());
        self.pieces
            .splice(first..end, [prefix, insert, suffix].into_iter().flatten());
        self.len = new_len;
        Ok(())
    }

    /// Streams the edited bytes into a separate writer with bounded working memory.
    /// The caller must not write to the source (including aliases). For a durable save, stage to
    /// a new file and publish it only after success and any required conflict/flush checks.
    ///
    /// # Errors
    /// Propagates read/write failures, including truncated source ranges, leaving the writer
    /// potentially partial. This method does not flush, commit, or rename any destination.
    pub fn write_to(&mut self, output: &mut impl Write) -> io::Result<()> {
        for piece in &self.pieces {
            match &piece.source {
                Source::File => {
                    self.file.seek(SeekFrom::Start(piece.range.start))?;
                    let mut slice = (&mut self.file).take(piece.len());
                    if io::copy(&mut slice, output)? != piece.len() {
                        return Err(ErrorKind::UnexpectedEof.into());
                    }
                }
                Source::Insert(text) => {
                    output.write_all(
                        &text.as_bytes()[piece.range.start as usize..piece.range.end as usize],
                    )?;
                }
            }
        }
        Ok(())
    }

    fn check_boundary(&mut self, offset: u64) -> io::Result<()> {
        if offset != 0 && offset != self.len {
            let mut byte = [0];
            self.read_at(offset, &mut byte)?;
            if byte[0] & 0xc0 == 0x80 {
                return Err(io::Error::new(
                    ErrorKind::InvalidInput,
                    "split UTF-8 codepoint",
                ));
            }
        }
        Ok(())
    }

    fn locate(&self, mut offset: u64) -> (usize, u64) {
        // shortcut: linear in pieces, not source bytes; use a weighted index if long edit traces make this hot.
        for (index, piece) in self.pieces.iter().enumerate() {
            if offset < piece.len() {
                return (index, offset);
            }
            offset -= piece.len();
        }
        (self.pieces.len(), 0)
    }
}

fn invalid_range() -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, "byte range out of bounds")
}
