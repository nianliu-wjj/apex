//! Disk-backed segmented `LargeText`, BOM/EOL format preservation, multi-view `SharedDoc`,
//! code folding/minimap/multi-selection paste, and atomic multi-file two-phase CAS transactions.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::{Change, ChangeSet, EditorError, MapAssoc, Rope};

/// Size threshold (16 MiB) available to hosts choosing disk-backed [`LargeText`] over a [`Rope`].
pub const LARGE_FILE_THRESHOLD_BYTES: u64 = 16 * 1024 * 1024;
const INDEX_BLOCK_BYTES: usize = 64 * 1024;

/// Preserved file encoding and line-ending metadata enabling lossless open/save round-trips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFormatMeta {
    has_bom: bool,
    crlf: bool,
    trailing_newline: bool,
}

impl FileFormatMeta {
    /// Whether the original file began with a UTF-8 BOM (`0xEF 0xBB 0xBF`).
    #[must_use]
    pub const fn has_bom(self) -> bool {
        self.has_bom
    }

    /// Whether CRLF (`\r\n`) was the dominant line separator.
    #[must_use]
    pub const fn is_crlf(self) -> bool {
        self.crlf
    }

    /// Whether the original file terminated with a trailing newline.
    #[must_use]
    pub const fn trailing_newline(self) -> bool {
        self.trailing_newline
    }
}

/// Decodes raw bytes into LF-normalized UTF-8 text while recording BOM, CRLF, and trailing newline
/// metadata for exact lossless round-trip encoding.
#[must_use]
pub fn decode_with_format(raw: &[u8]) -> (String, FileFormatMeta) {
    let (has_bom, body) = if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (true, &raw[3..])
    } else {
        (false, raw)
    };
    let text = String::from_utf8_lossy(body);
    let crlf = text.contains("\r\n");
    let trailing_newline = text.ends_with('\n');
    let normalized = if crlf {
        text.replace("\r\n", "\n")
    } else {
        text.into_owned()
    };
    (
        normalized,
        FileFormatMeta {
            has_bom,
            crlf,
            trailing_newline,
        },
    )
}

/// Re-encodes LF-normalized text back into raw bytes preserving BOM, CRLF, and trailing newline.
#[must_use]
pub fn encode_with_format(lf_text: &str, meta: FileFormatMeta) -> Vec<u8> {
    let mut out = Vec::with_capacity(lf_text.len() + 16);
    if meta.has_bom {
        out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    let body = if meta.crlf {
        lf_text.replace('\n', "\r\n")
    } else {
        lf_text.to_string()
    };
    out.extend_from_slice(body.as_bytes());
    if meta.trailing_newline && !out.ends_with(b"\n") {
        if meta.crlf {
            out.extend_from_slice(b"\r\n");
        } else {
            out.push(b'\n');
        }
    }
    out
}

/// Read-only disk-backed text. The index stores one LF count per 64 KiB of source bytes,
/// independent of line density. Keep the source unchanged while the index is in use.
#[derive(Debug)]
pub struct LargeText {
    file: BufReader<File>,
    // Cumulative LF counts locate a line start even after a row spanning many blocks.
    lines_through_block: Vec<u64>,
    file_len: u64,
    line_count: usize,
}

impl LargeText {
    /// Opens `path` and scans the file in fixed-size blocks without buffering individual lines.
    ///
    /// # Errors
    /// Propagates any [`std::io::Error`] opening or reading the file, or an unrepresentable line count.
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let mut file = File::open(path)?;
        let file_len = file.metadata()?.len();
        let mut remaining = file_len;
        let mut buf = vec![0; 16 * INDEX_BLOCK_BYTES];
        let mut lines_through_block = Vec::new();
        let mut newlines = 0;
        let mut ended = true;
        while remaining > 0 {
            let size = remaining.min(buf.len() as u64) as usize;
            let source = &mut buf[..size];
            file.read_exact(source)?;
            for block in source.chunks(INDEX_BLOCK_BYTES) {
                newlines += memchr::memchr_iter(b'\n', block).count() as u64;
                lines_through_block.push(newlines);
            }
            ended = source.ends_with(b"\n");
            remaining -= size as u64;
        }
        let line_count =
            usize::try_from(newlines + u64::from(!ended)).map_err(std::io::Error::other)?;
        Ok(Self {
            file: BufReader::with_capacity(INDEX_BLOCK_BYTES, file),
            lines_through_block,
            file_len,
            line_count,
        })
    }

    /// Total indexed line count.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.line_count
    }

    /// Locates line `index` in its start block and reads just that line (stripping trailing `\r`/`\n`).
    /// Memory for the returned text is proportional to the requested line's length.
    ///
    /// # Errors
    /// Returns [`std::io::Error`] if `index` is out of bounds or disk I/O fails.
    pub fn read_line(&mut self, index: usize) -> std::io::Result<String> {
        use std::io::{Error, ErrorKind};
        if index >= self.line_count {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "line index out of bounds",
            ));
        }
        let index = index as u64;
        let block = self
            .lines_through_block
            .partition_point(|&lines| lines < index);
        let prior_lines = if block == 0 {
            0
        } else {
            self.lines_through_block[block - 1]
        };
        let offset = block as u64 * INDEX_BLOCK_BYTES as u64;
        self.file.seek(SeekFrom::Start(offset))?;
        let mut input = self.file.by_ref().take(self.file_len - offset);
        for _ in prior_lines..index {
            if input.skip_until(b'\n')? == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
        }
        let mut buf = Vec::new();
        if input.read_until(b'\n', &mut buf)? == 0 || (!buf.ends_with(b"\n") && input.limit() > 0) {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        while buf.last().is_some_and(|&b| b == b'\n' || b == b'\r') {
            buf.pop();
        }
        Ok(String::from_utf8(buf)
            .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned()))
    }
}

/// Shared backing document supporting multiple linked split views with independent cursors and
/// synchronized history/coordinate mapping.
#[derive(Debug, Clone)]
pub struct SharedDoc {
    rope: Rope,
    revision: u64,
    views: HashMap<u64, usize>,
    next_view_id: u64,
}

impl SharedDoc {
    /// Creates a shared document initialized with `text`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
            revision: 0,
            views: HashMap::new(),
            next_view_id: 1,
        }
    }

    /// Attaches an independent linked view cursor at `byte_offset` and returns its view id.
    pub fn attach_view(&mut self, byte_offset: usize) -> u64 {
        let id = self.next_view_id;
        self.next_view_id = self.next_view_id.wrapping_add(1);
        self.views
            .insert(id, byte_offset.min(self.rope.len_bytes()));
        id
    }

    /// Inserts `inserted` at `view_id`'s cursor and maps every linked view cursor across the change.
    ///
    /// # Errors
    /// Propagates [`EditorError`] if the edit violates UTF-8 boundaries.
    pub fn insert_from_view(&mut self, view_id: u64, inserted: &str) -> Result<(), EditorError> {
        let cursor = self
            .views
            .get(&view_id)
            .copied()
            .ok_or(EditorError::InvalidOffset {
                offset: 0,
                doc_len: self.rope.len_bytes(),
            })?;
        let cs = ChangeSet::new(
            self.rope.len_bytes(),
            vec![Change::new(cursor, cursor, inserted.to_string())?],
        )?;
        self.rope = cs.apply(&self.rope)?;
        self.revision = self.revision.wrapping_add(1);
        for pos in self.views.values_mut() {
            *pos = cs.map_pos(*pos, MapAssoc::After);
        }
        Ok(())
    }

    /// Current cursor byte offset of `view_id`.
    #[must_use]
    pub fn view_cursor(&self, view_id: u64) -> Option<usize> {
        self.views.get(&view_id).copied()
    }

    /// Current shared document text.
    #[must_use]
    pub fn text(&self) -> String {
        self.rope.to_string_owned()
    }

    /// Monotonic document revision.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }
}

/// Inclusive collapsed code-folding line range `(start_line..=end_line)` hiding lines after `start_line`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldRange {
    start_line: usize,
    end_line: usize,
}

impl FoldRange {
    /// Creates a fold range hiding `(start_line + 1)..=end_line`.
    #[must_use]
    pub const fn new(start_line: usize, end_line: usize) -> Self {
        if start_line <= end_line {
            Self {
                start_line,
                end_line,
            }
        } else {
            Self {
                start_line: end_line,
                end_line: start_line,
            }
        }
    }

    /// Visible header line of the fold.
    #[must_use]
    pub const fn start_line(self) -> usize {
        self.start_line
    }

    /// Last hidden line inside the fold.
    #[must_use]
    pub const fn end_line(self) -> usize {
        self.end_line
    }
}

/// Manages active collapsed ranges and maps visible viewport row indices to document line numbers.
#[derive(Debug, Default, Clone)]
pub struct FoldState {
    ranges: Vec<FoldRange>,
}

impl FoldState {
    /// Creates an empty fold state (all lines visible).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Toggles `range` collapsed or expanded.
    pub fn toggle_fold(&mut self, range: FoldRange) {
        if let Some(pos) = self.ranges.iter().position(|r| *r == range) {
            self.ranges.remove(pos);
        } else {
            self.ranges.push(range);
            self.ranges.sort_by_key(|r| r.start_line);
        }
    }

    /// Maps a 0-based visible row index to its underlying 0-based document line index.
    #[must_use]
    pub fn visible_to_doc_line(&self, visible_row: usize) -> usize {
        let mut doc_line = visible_row;
        for fold in &self.ranges {
            if doc_line > fold.start_line {
                doc_line += fold.end_line.saturating_sub(fold.start_line);
            }
        }
        doc_line
    }
}

/// Lightweight minimap line-density projection sampled in O(lines).
#[derive(Debug, Clone)]
pub struct MinimapProjection {
    line_densities: Vec<f32>,
}

impl MinimapProjection {
    /// Samples per-line non-whitespace fill density (`0.0..=1.0`) up to `max_lines`.
    #[must_use]
    pub fn sample(text: &str, max_lines: usize) -> Self {
        let densities = text
            .lines()
            .take(max_lines.max(1))
            .map(|line| {
                let non_ws = line.chars().filter(|c| !c.is_whitespace()).count();
                (non_ws as f32 / 80.0).clamp(0.0, 1.0)
            })
            .collect();
        Self {
            line_densities: densities,
        }
    }

    /// Per-line normalized visual density.
    #[must_use]
    pub fn line_densities(&self) -> &[f32] {
        &self.line_densities
    }
}

/// Distributes clipboard lines across multiple non-overlapping selections (1-to-1 when line count
/// matches selection count, otherwise broadcasting the full clipboard text to every selection).
///
/// # Errors
/// Returns [`EditorError`] if selections overlap or fall outside `document`.
pub fn multi_selection_paste(
    document: &str,
    selections: &[Range<usize>],
    clipboard: &str,
) -> Result<String, EditorError> {
    let lines: Vec<&str> = clipboard.lines().collect();
    let per_cursor = lines.len() == selections.len() && !selections.is_empty();
    let mut changes = Vec::with_capacity(selections.len());
    for (idx, sel) in selections.iter().enumerate() {
        let text = if per_cursor { lines[idx] } else { clipboard };
        changes.push(Change::new(sel.start, sel.end, text.to_string())?);
    }
    let rope = Rope::from_str(document);
    let cs = ChangeSet::new(rope.len_bytes(), changes)?;
    let updated = cs.apply(&rope)?;
    Ok(updated.to_string_owned())
}

struct StagedFileEdit {
    path: PathBuf,
    expected_bytes: Vec<u8>,
    new_bytes: Vec<u8>,
}

/// Two-phase atomic multi-file CAS transaction with syntax-gate validation and reverse rollback on
/// any failure.
#[derive(Default)]
pub struct MultiFileCasTransaction {
    edits: Vec<StagedFileEdit>,
}

impl MultiFileCasTransaction {
    /// Creates an empty multi-file CAS transaction.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stages a compare-and-swap edit replacing `expected_bytes` at `path` with `new_bytes`.
    ///
    /// # Errors
    /// Returns an error if `path` is empty.
    pub fn stage(
        &mut self,
        path: &Path,
        expected_bytes: &[u8],
        new_bytes: &[u8],
    ) -> Result<(), String> {
        if path.as_os_str().is_empty() {
            return Err(String::from("empty file path in CAS transaction"));
        }
        self.edits.push(StagedFileEdit {
            path: path.to_path_buf(),
            expected_bytes: expected_bytes.to_vec(),
            new_bytes: new_bytes.to_vec(),
        });
        Ok(())
    }

    /// Validates all CAS preconditions and `syntax_gate` before writing; rolls back in reverse order
    /// if any stage fails so no partial multi-file mutation escapes.
    ///
    /// # Errors
    /// Returns a descriptive error string on CAS mismatch, syntax gate failure, or I/O error.
    pub fn commit(
        &self,
        mut syntax_gate: impl FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        // 第一阶段：全部预检（当前磁盘内容 CAS 匹配 + 语法闸门验证），未通过前绝不修改任何文件。
        for edit in &self.edits {
            let current = fs::read(&edit.path)
                .map_err(|e| format!("failed reading {}: {e}", edit.path.display()))?;
            if current != edit.expected_bytes {
                return Err(format!("CAS mismatch for {}", edit.path.display()));
            }
            syntax_gate(&edit.new_bytes)?;
        }

        // 第二阶段：顺序落盘，若中途发生 I/O 失败则逆序恢复已写文件。
        let mut applied: Vec<(&PathBuf, &Vec<u8>)> = Vec::with_capacity(self.edits.len());
        for edit in &self.edits {
            if let Err(err) = fs::write(&edit.path, &edit.new_bytes) {
                for (path, original) in applied.into_iter().rev() {
                    let _ = fs::write(path, original);
                }
                return Err(format!("write failed for {}: {err}", edit.path.display()));
            }
            applied.push((&edit.path, &edit.expected_bytes));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{INDEX_BLOCK_BYTES, LargeText};
    use std::{fs, io};

    #[test]
    fn large_text_index_is_bounded_by_bytes_and_reads_across_blocks() -> io::Result<()> {
        let path =
            std::env::temp_dir().join(format!("apex-large-text-blocks-{}", std::process::id()));
        let block = INDEX_BLOCK_BYTES;
        let split = 16;
        let size = (split + 1) * block + 7;
        fs::write(&path, vec![b'\n'; size])?;
        {
            let mut dense = LargeText::open(&path)?;
            assert_eq!(dense.line_count(), size);
            assert_eq!(dense.lines_through_block.len(), split + 2);
            for i in [size - 1, 0, block - 1, block, block + 1] {
                assert_eq!(dense.read_line(i)?, "");
            }
        }
        let mut bytes = vec![b'x'; size];
        bytes[block - 1..block + 1].copy_from_slice(b"\r\n");
        bytes[split * block + 2..split * block + 6].copy_from_slice(b"\xff\r\n\n");
        bytes[size - 1] = b'\r';
        fs::write(&path, bytes)?;
        {
            let mut sparse = LargeText::open(&path)?;
            assert_eq!(sparse.line_count(), 4);
            assert_eq!(sparse.lines_through_block.len(), split + 2);
            assert_eq!(sparse.read_line(2)?, "");
            assert_eq!(sparse.read_line(0)?, "x".repeat(block - 1));
            assert_eq!(sparse.read_line(3)?, "x".repeat(block));
            assert_eq!(
                sparse.read_line(1)?,
                "x".repeat((split - 1) * block + 1) + "\u{fffd}"
            );
            assert!(
                matches!(sparse.read_line(4), Err(error) if error.kind() == io::ErrorKind::InvalidInput)
            );
            fs::OpenOptions::new()
                .write(true)
                .open(&path)?
                .set_len(size as u64 - 1)?;
            assert!(
                matches!(sparse.read_line(3), Err(error) if error.kind() == io::ErrorKind::UnexpectedEof)
            );
        }
        fs::write(&path, [])?;
        {
            let mut empty = LargeText::open(&path)?;
            assert_eq!(empty.line_count(), 0);
            assert!(empty.lines_through_block.is_empty());
            assert!(
                matches!(empty.read_line(0), Err(error) if error.kind() == io::ErrorKind::InvalidInput)
            );
        }
        fs::remove_file(path)
    }
}
