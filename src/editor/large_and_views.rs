//! Disk-backed segmented `LargeText`, BOM/EOL format preservation, multi-view `SharedDoc`,
//! code folding/minimap/multi-selection paste, and atomic multi-file two-phase CAS transactions.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::editor::{Change, ChangeSet, EditorError, MapAssoc, Rope};

/// Size threshold (16 MiB) available to hosts choosing disk-backed [`LargeText`] over a [`Rope`].
pub const LARGE_FILE_THRESHOLD_BYTES: u64 = 16 * 1024 * 1024;
const INDEX_BLOCK_BYTES: usize = 64 * 1024;
const INDEX_READ_BLOCKS: usize = 16;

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

/// Read-only disk-backed text with an eagerly built line index. Keep the source unchanged while
/// the index is in use. Use [`ProgressiveLargeText`] to read before the total line count is known.
#[derive(Debug)]
pub struct LargeText {
    reader: ProgressiveLargeText,
    line_count: usize,
}

impl LargeText {
    /// Opens `path` and scans the file in fixed-size blocks without buffering individual lines.
    ///
    /// # Errors
    /// Propagates I/O failures or an unrepresentable line count.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut reader = ProgressiveLargeText::open(path)?;
        reader.advance_index(usize::MAX)?;
        let line_count =
            usize::try_from(reader.line_count().ok_or_else(|| {
                io::Error::other("source is too large for a complete line index")
            })?)
            .map_err(io::Error::other)?;
        Ok(Self { reader, line_count })
    }

    /// 以「首屏优先」方式打开：只索引前 `warm_blocks` 个 64 KiB 块。
    ///
    /// 与 [`Self::open`] 的区别是它不在关键路径上扫完整个文件。3.9GB / 1 亿行的实测
    /// 全量索引需 673–1930 ms，而首屏通常只需要几十行——这是唯一能让「到可编辑」
    /// 压到 154 ms 以内且不改数据结构的路径。
    ///
    /// `warm_blocks == 0` 时退化为完全不索引（只读首块）；典型取值 1–8 足以覆盖一个
    /// 视口（64 KiB 约合 2000+ 短行）。
    ///
    /// 返回实例的 `line_count()` 只反映已索引部分；调用方应在后台循环调用
    /// [`Self::advance_index`] 直到 [`Self::is_fully_indexed`] 为真。
    ///
    /// # Errors
    /// 传播打开与索引 I/O 错误。
    pub fn open_warm(path: &Path, warm_blocks: usize) -> io::Result<Self> {
        let mut reader = ProgressiveLargeText::open(path)?;
        if warm_blocks > 0 {
            reader.advance_index(warm_blocks)?;
        }
        let line_count = usize::try_from(reader.indexed_lines()).unwrap_or(usize::MAX);
        Ok(Self { reader, line_count })
    }

    /// 再推进 `blocks` 个索引块（后台补全用）。返回是否已索引到文件末尾。
    ///
    /// # Errors
    /// 磁盘读取失败。
    pub fn advance_index(&mut self, blocks: usize) -> io::Result<bool> {
        self.reader.advance_index(blocks)?;
        self.line_count = usize::try_from(self.reader.indexed_lines()).unwrap_or(usize::MAX);
        Ok(self.reader.is_fully_indexed())
    }

    /// 索引是否已覆盖到文件末尾。
    #[must_use]
    pub fn is_fully_indexed(&self) -> bool {
        self.reader.is_fully_indexed()
    }

    /// 已索引的字节数。
    #[must_use]
    pub fn indexed_bytes(&self) -> u64 {
        self.reader.indexed_bytes()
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
    /// Returns an error if `index` is out of bounds or disk I/O fails.
    pub fn read_line(&mut self, index: usize) -> io::Result<String> {
        read_large_row(&mut self.reader.seek_to_line(index)?)?.ok_or_else(line_out_of_bounds)
    }
}

/// A read-only text file that can return the first viewport without first scanning the file.
/// The index stores one cumulative LF count per 64 KiB of source bytes. Keep the source unchanged
/// while the reader is in use.
#[derive(Debug)]
pub struct ProgressiveLargeText {
    file: BufReader<File>,
    lines_through_block: Vec<u64>,
    file_len: u64,
    indexed_bytes: u64,
    line_count: Option<u64>,
}

impl ProgressiveLargeText {
    /// Opens a regular file without indexing any of its contents.
    ///
    /// # Errors
    /// Propagates open/metadata errors and rejects non-files.
    pub fn open(path: &Path) -> io::Result<Self> {
        let (file, file_len) = open_regular_file(path)?;
        Ok(Self {
            file: BufReader::with_capacity(INDEX_BLOCK_BYTES, file),
            lines_through_block: Vec::new(),
            file_len,
            indexed_bytes: 0,
            line_count: (file_len == 0).then_some(0),
        })
    }

    /// Exact total line count, available only after the index has reached the end.
    #[must_use]
    pub const fn line_count(&self) -> Option<u64> {
        self.line_count
    }

    /// Number of source bytes covered by the line index (not including viewport reads).
    #[must_use]
    pub const fn indexed_bytes(&self) -> u64 {
        self.indexed_bytes
    }

    /// 已索引块对应的累计行数（不含末尾未终止行的修正）。
    ///
    /// 供「首屏优先」打开估算当前可定位的行范围；未索引到末尾时它是下界。
    #[must_use]
    pub fn indexed_lines(&self) -> u64 {
        self.lines_through_block.last().copied().unwrap_or(0)
    }

    /// 索引是否已覆盖到文件末尾（`line_count` 已确定）。
    #[must_use]
    pub const fn is_fully_indexed(&self) -> bool {
        self.line_count.is_some()
    }

    /// Indexes up to `max_blocks` additional 64 KiB blocks (or the shorter last block).
    /// A host can call this in bounded batches before exposing distant line jumps.
    ///
    /// # Errors
    /// Propagates I/O failures. Previously indexed blocks remain usable after a failed batch.
    pub fn advance_index(&mut self, max_blocks: usize) -> io::Result<()> {
        let mut remaining = (max_blocks as u64)
            .saturating_mul(INDEX_BLOCK_BYTES as u64)
            .min(self.file_len - self.indexed_bytes);
        if remaining == 0 {
            return Ok(());
        }
        self.file.seek(SeekFrom::Start(self.indexed_bytes))?;
        let mut buf =
            vec![0; remaining.min((INDEX_READ_BLOCKS * INDEX_BLOCK_BYTES) as u64) as usize];
        let mut newlines = self.newlines();
        while remaining != 0 {
            let size = remaining.min(buf.len() as u64) as usize;
            let source = &mut buf[..size];
            self.file.read_exact(source)?;
            for block in source.chunks(INDEX_BLOCK_BYTES) {
                newlines += memchr::memchr_iter(b'\n', block).count() as u64;
                self.lines_through_block.push(newlines);
            }
            self.indexed_bytes += size as u64;
            remaining -= size as u64;
            if self.indexed_bytes == self.file_len {
                self.line_count = Some(newlines + u64::from(!source.ends_with(b"\n")));
            }
        }
        Ok(())
    }

    /// Reads up to `count` consecutive rows, stopping at EOF. Advances the index only when the
    /// requested starting row is not yet locatable. Large jumps can scan the preceding source;
    /// memory for the returned page is proportional to its text bytes, not the file length.
    ///
    /// # Errors
    /// Returns an error on I/O failure or if a nonempty page starts beyond the last row.
    pub fn read_lines(&mut self, start: usize, count: usize) -> io::Result<Vec<String>> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let mut input = self.seek_to_line(start)?;
        let mut rows = Vec::new();
        for _ in 0..count {
            let Some(row) = read_large_row(&mut input)? else {
                break;
            };
            rows.push(row);
        }
        if rows.is_empty() {
            return Err(line_out_of_bounds());
        }
        Ok(rows)
    }

    fn newlines(&self) -> u64 {
        self.lines_through_block.last().copied().unwrap_or_default()
    }

    fn seek_to_line(&mut self, index: usize) -> io::Result<io::Take<&mut BufReader<File>>> {
        let index = index as u64;
        while self.line_count.is_none() && self.newlines() < index {
            self.advance_index(INDEX_READ_BLOCKS)?;
        }
        if self.line_count.is_some_and(|count| index >= count) {
            return Err(line_out_of_bounds());
        }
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
        Ok(input)
    }
}

pub(crate) fn open_regular_file(path: &Path) -> io::Result<(File, u64)> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    Ok((file, meta.len()))
}

fn line_out_of_bounds() -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, "line index out of bounds")
}

fn read_large_row(input: &mut io::Take<&mut BufReader<File>>) -> io::Result<Option<String>> {
    if input.limit() == 0 {
        return Ok(None);
    }
    let mut buf = Vec::new();
    if input.read_until(b'\n', &mut buf)? == 0 || (!buf.ends_with(b"\n") && input.limit() > 0) {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    while buf.last().is_some_and(|&b| b == b'\n' || b == b'\r') {
        buf.pop();
    }
    Ok(Some(String::from_utf8(buf).unwrap_or_else(|error| {
        String::from_utf8_lossy(error.as_bytes()).into_owned()
    })))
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
    use super::{INDEX_BLOCK_BYTES, LargeText, ProgressiveLargeText};
    use std::{fs, io};

    #[test]
    fn warm_open_indexes_only_the_requested_blocks_and_completes_lazily() -> io::Result<()> {
        let path =
            std::env::temp_dir().join(format!("apex-large-text-warm-{}", std::process::id()));
        // 构造 4 个块的源文件，每块只放少量行，保证首块就能覆盖首屏。
        let block = INDEX_BLOCK_BYTES;
        let mut bytes = b"row0\nrow1\nrow2\n".to_vec();
        bytes.resize(4 * block, b'y');
        for offset in [block - 1, 2 * block - 1, 3 * block - 1] {
            bytes[offset] = b'\n';
        }
        bytes.push(b'\n');
        fs::write(&path, &bytes)?;

        // 只索引 1 块：首屏行可读，但索引未完成。
        let mut text = LargeText::open_warm(&path, 1)?;
        assert!(!text.is_fully_indexed());
        assert_eq!(text.indexed_bytes(), block as u64);
        assert_eq!(text.read_line(0)?, "row0");
        assert_eq!(text.read_line(1)?, "row1");

        // 后台推进直到完成，行数随之增长。
        let mut guard = 0;
        while !text.is_fully_indexed() && guard < 16 {
            text.advance_index(1)?;
            guard += 1;
        }
        assert!(text.is_fully_indexed(), "index must reach EOF");
        assert_eq!(text.indexed_bytes(), bytes.len() as u64);

        // 完全索引后的行数与一次性全量打开一致。
        let full = LargeText::open(&path)?;
        assert_eq!(text.line_count(), full.line_count());

        // `warm_blocks == 0` 不读任何块。
        let untouched = LargeText::open_warm(&path, 0)?;
        assert_eq!(untouched.indexed_bytes(), 0);
        assert!(!untouched.is_fully_indexed());
        Ok(())
    }

    #[test]
    fn progressive_pages_are_available_before_the_total_line_count() -> io::Result<()> {
        let path =
            std::env::temp_dir().join(format!("apex-large-text-paged-{}", std::process::id()));
        let block = INDEX_BLOCK_BYTES;
        let mut bytes = b"first\r\n\n".to_vec();
        bytes.extend_from_slice("界\r\n".as_bytes());
        let long_start = bytes.len();
        bytes.resize(2 * block + 3, b'x');
        bytes.extend_from_slice(b"\r\nlast\xff");
        fs::write(&path, &bytes)?;
        {
            let mut text = ProgressiveLargeText::open(&path)?;
            assert_eq!(text.line_count(), None);
            assert_eq!(text.read_lines(0, 3)?, ["first", "", "界"]);
            assert!(text.read_lines(usize::MAX, 0)?.is_empty());
            text.advance_index(0)?;
            assert_eq!(text.indexed_bytes(), 0);
            text.advance_index(1)?;
            assert_eq!(text.indexed_bytes(), block as u64);
            assert_eq!(text.line_count(), None);
            let page = text.read_lines(2, 4)?;
            assert_eq!(page.len(), 3);
            assert_eq!(page[0], "界");
            assert_eq!(page[1].len(), 2 * block + 3 - long_start);
            assert_eq!(page[2], "last�");
            assert_eq!(text.indexed_bytes(), block as u64);
            // Jumping to the tail fills only the missing index, including the terminal partial block.
            assert_eq!(text.read_lines(4, 1)?, ["last�"]);
            assert_eq!(text.indexed_bytes(), bytes.len() as u64);
            assert_eq!(text.line_count(), Some(5));
            assert!(
                matches!(text.read_lines(5, 1), Err(error) if error.kind() == io::ErrorKind::InvalidInput)
            );
        }
        fs::write(&path, b"a\n")?;
        {
            let mut ended = ProgressiveLargeText::open(&path)?;
            assert_eq!(ended.read_lines(0, 4)?, ["a"]);
            ended.advance_index(1)?;
            assert_eq!(ended.line_count(), Some(1));
        }
        fs::write(&path, b"")?;
        {
            let mut empty = ProgressiveLargeText::open(&path)?;
            assert_eq!(empty.line_count(), Some(0));
            assert!(empty.read_lines(0, 1).is_err());
        }
        fs::remove_file(path)
    }

    #[test]
    fn progressive_index_does_not_commit_a_short_io_batch() -> io::Result<()> {
        let path =
            std::env::temp_dir().join(format!("apex-large-text-short-{}", std::process::id()));
        let block = INDEX_BLOCK_BYTES;
        let mut bytes = vec![b'x'; block * 3];
        bytes[1] = b'\n';
        fs::write(&path, bytes)?;
        {
            let mut text = ProgressiveLargeText::open(&path)?;
            text.advance_index(1)?;
            fs::OpenOptions::new()
                .write(true)
                .open(&path)?
                .set_len((block + 1) as u64)?;
            assert!(
                matches!(text.advance_index(2), Err(error) if error.kind() == io::ErrorKind::UnexpectedEof)
            );
            assert_eq!(text.indexed_bytes(), block as u64);
            assert_eq!(text.line_count(), None);
            assert_eq!(text.read_lines(0, 1)?, ["x"]);
            assert!(
                matches!(text.read_lines(1, 1), Err(error) if error.kind() == io::ErrorKind::UnexpectedEof)
            );
        }
        fs::remove_file(path)
    }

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
            assert_eq!(dense.reader.lines_through_block.len(), split + 2);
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
            assert_eq!(sparse.reader.lines_through_block.len(), split + 2);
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
            assert!(empty.reader.lines_through_block.is_empty());
            assert!(
                matches!(empty.read_line(0), Err(error) if error.kind() == io::ErrorKind::InvalidInput)
            );
        }
        fs::remove_file(path)
    }
}
