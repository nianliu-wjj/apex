//! Terminal viewport grid, stable buffer line IDs, dirty-row coalescing, sparse side table,
//! image anchors, scrollback search, and IME preedit overlay.

use std::collections::HashMap;
use std::ops::Range;

use crate::terminal::cell::{Cell, ExtendedCell};
use crate::terminal::circular::CircularList;

/// Stable monotonic identifier assigned to every terminal buffer line so selections, search hits,
/// and inline image anchors remain accurate even as lines scroll into scrollback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BufferLineId(u64);

impl BufferLineId {
    /// Constructs a line identifier from a raw monotonic sequence number.
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Underlying monotonic sequence number.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Inline terminal image placement anchored to a stable [`BufferLineId`] rather than a fragile viewport row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageAnchor {
    id: u64,
    line_id: BufferLineId,
    col: usize,
    width_cells: usize,
    height_cells: usize,
    asset_id: u64,
}

impl ImageAnchor {
    /// Unique anchor identifier.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.id
    }

    /// Stable buffer line where the top edge of this image is anchored.
    #[must_use]
    pub const fn line_id(self) -> BufferLineId {
        self.line_id
    }

    /// Zero-based starting column.
    #[must_use]
    pub const fn col(self) -> usize {
        self.col
    }

    /// Width in terminal cells.
    #[must_use]
    pub const fn width_cells(self) -> usize {
        self.width_cells
    }

    /// Height in terminal cells.
    #[must_use]
    pub const fn height_cells(self) -> usize {
        self.height_cells
    }

    /// Backing image asset handle id.
    #[must_use]
    pub const fn asset_id(self) -> u64 {
        self.asset_id
    }
}

/// One search match across either scrollback history or the visible viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    line_id: BufferLineId,
    col_start: usize,
    col_end: usize,
}

impl SearchMatch {
    /// Stable line identifier containing this match.
    #[must_use]
    pub const fn line_id(self) -> BufferLineId {
        self.line_id
    }

    /// Inclusive starting column index.
    #[must_use]
    pub const fn col_start(self) -> usize {
        self.col_start
    }

    /// Exclusive ending column index.
    #[must_use]
    pub const fn col_end(self) -> usize {
        self.col_end
    }
}

/// Tracks the coalesced `[min_row..=max_row]` dirty range for incremental terminal rendering.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DirtyRows {
    min_row: Option<usize>,
    max_row: Option<usize>,
}

impl DirtyRows {
    /// Marks `row` dirty, expanding the coalesced dirty span.
    pub fn mark(&mut self, row: usize) {
        self.min_row = Some(self.min_row.map_or(row, |m| m.min(row)));
        self.max_row = Some(self.max_row.map_or(row, |m| m.max(row)));
    }

    /// Marks the entire `[0..rows)` viewport dirty.
    pub fn mark_all(&mut self, rows: usize) {
        if rows > 0 {
            self.min_row = Some(0);
            self.max_row = Some(rows - 1);
        }
    }

    /// Consumes and resets the dirty span, returning `Some((min, max))` if any row changed.
    pub fn take(&mut self) -> Option<(usize, usize)> {
        let range = self.min_row.zip(self.max_row);
        self.min_row = None;
        self.max_row = None;
        range
    }

    /// Returns true if any row is currently marked dirty.
    #[must_use]
    pub const fn is_dirty(&self) -> bool {
        self.min_row.is_some()
    }
}

/// Uncommitted IME preedit overlay rendered at the active cursor position without modifying cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalImeOverlay {
    row: usize,
    col: usize,
    preedit: String,
}

impl TerminalImeOverlay {
    /// Creates an IME overlay at `(row, col)`.
    #[must_use]
    pub fn new(row: usize, col: usize, preedit: impl Into<String>) -> Self {
        Self {
            row,
            col,
            preedit: preedit.into(),
        }
    }

    /// Cursor row.
    #[must_use]
    pub const fn row(&self) -> usize {
        self.row
    }

    /// Cursor column.
    #[must_use]
    pub const fn col(&self) -> usize {
        self.col
    }

    /// Preedit string.
    #[must_use]
    pub fn preedit(&self) -> &str {
        &self.preedit
    }

    /// Updates cursor `(row, col)` so the native IME candidate window follows cursor movement.
    pub fn set_cursor(&mut self, row: usize, col: usize) {
        self.row = row;
        self.col = col;
    }

    /// Computes logical `[x, y]` anchor coordinates given monospace cell dimensions.
    #[must_use]
    pub fn pixel_anchor(&self, cell_width: f32, cell_height: f32) -> [f32; 2] {
        [self.col as f32 * cell_width, self.row as f32 * cell_height]
    }
}

pub(crate) enum LineShift {
    Scroll,
    Insert(usize),
    Delete(usize),
}

/// Active screen cell matrix paired with bounded scrollback ring buffer, stable line IDs,
/// sparse extended side table, and inline image anchors.
#[derive(Debug, Clone)]
pub struct Grid {
    rows: usize,
    cols: usize,
    screen: Vec<Vec<Cell>>,
    screen_ids: Vec<BufferLineId>,
    scrollback: CircularList<(BufferLineId, Vec<Cell>)>,
    next_line_id: u64,
    extended: HashMap<(BufferLineId, usize), ExtendedCell>,
    image_anchors: Vec<ImageAnchor>,
    next_anchor_id: u64,
    dirty: DirtyRows,
    default_fg: u32,
    default_bg: u32,
}

impl Grid {
    /// Creates a `rows x cols` terminal grid with `scrollback_limit` retained history lines.
    #[must_use]
    pub fn new(rows: usize, cols: usize, scrollback_limit: usize) -> Self {
        let rows = rows.max(1);
        let cols = cols.max(1);
        let default_fg = 0xE6ED_F3FF;
        let default_bg = 0x0D11_17FF;
        let blank = Cell::blank(default_fg, default_bg);
        let screen = vec![vec![blank; cols]; rows];
        let screen_ids: Vec<BufferLineId> = (1..=rows as u64).map(BufferLineId).collect();
        let mut dirty = DirtyRows::default();
        dirty.mark_all(rows);
        Self {
            rows,
            cols,
            screen,
            screen_ids,
            scrollback: CircularList::with_capacity(scrollback_limit),
            next_line_id: rows as u64 + 1,
            extended: HashMap::new(),
            image_anchors: Vec::new(),
            next_anchor_id: 1,
            dirty,
            default_fg,
            default_bg,
        }
    }

    /// Viewport row count.
    #[must_use]
    pub const fn rows(&self) -> usize {
        self.rows
    }

    /// Viewport column count.
    #[must_use]
    pub const fn cols(&self) -> usize {
        self.cols
    }

    /// Returns the stable [`BufferLineId`] for visible viewport `row`.
    #[must_use]
    pub fn line_id(&self, row: usize) -> Option<BufferLineId> {
        self.screen_ids.get(row).copied()
    }

    /// Returns the stable [`BufferLineId`] for historical scrollback line `index`.
    #[must_use]
    pub fn scrollback_line_id(&self, index: usize) -> Option<BufferLineId> {
        self.scrollback.get(index).map(|(id, _)| *id)
    }

    /// Resolves a stable [`BufferLineId`] back to its current visible viewport row, if still visible.
    #[must_use]
    pub fn row_for_line_id(&self, id: BufferLineId) -> Option<usize> {
        self.screen_ids
            .iter()
            .position(|&candidate| candidate == id)
    }

    /// Returns the cell at `(row, col)` if in bounds.
    #[must_use]
    pub fn cell(&self, row: usize, col: usize) -> Option<Cell> {
        self.screen.get(row)?.get(col).copied()
    }

    /// Writes `cell`, keeping wide characters and their continuation cells together.
    /// A zero-width cell can only update an existing continuation.
    pub fn set_cell(&mut self, row: usize, col: usize, mut cell: Cell) {
        let Some(old) = self.cell(row, col) else {
            return;
        };
        if cell.width() == 0 {
            if old.width() == 0 {
                self.write_cell(row, col, cell);
            }
            return;
        }
        let width = cell.width().min(if col + 1 == self.cols { 1 } else { 2 });
        if width != cell.width() {
            cell = Cell::from_char(cell.ch(), width, cell.flags(), *cell.fg(), *cell.bg());
        }
        let end = col + usize::from(cell.width());
        let blank = Cell::blank(self.default_fg, self.default_bg);
        if old.width() == 0 && col > 0 {
            self.write_cell(row, col - 1, blank);
        }
        if self.screen[row][end - 1].width() == 2 {
            self.write_cell(row, end, blank);
        }
        self.write_cell(row, col, cell);
        if cell.width() == 2 {
            let continuation = Cell::from_char(' ', 0, cell.flags(), *cell.fg(), *cell.bg());
            self.write_cell(row, col + 1, continuation);
        }
    }

    fn write_cell(&mut self, row: usize, col: usize, cell: Cell) {
        let slot = &mut self.screen[row][col];
        if *slot != cell {
            *slot = cell;
            self.dirty.mark(row);
        }
        if !cell.has_extended() {
            self.extended.remove(&(self.screen_ids[row], col));
        }
    }

    /// Associates a sparse [`ExtendedCell`] entry with `(row, col)`.
    pub fn set_extended(&mut self, row: usize, col: usize, ext: ExtendedCell) {
        if let Some(cell) = self.cell(row, col) {
            self.write_cell(row, col, cell.with_extended());
            let key = (self.screen_ids[row], col);
            if self.extended.get(&key) != Some(&ext) {
                self.extended.insert(key, ext);
                self.dirty.mark(row);
            }
        }
    }

    /// Looks up sparse extended data for `(row, col)`.
    #[must_use]
    pub fn extended(&self, row: usize, col: usize) -> Option<&ExtendedCell> {
        self.extended.get(&(self.line_id(row)?, col))
    }

    /// Anchors an inline terminal image to the stable [`BufferLineId`] at `(row, col)`.
    pub fn attach_image(
        &mut self,
        row: usize,
        col: usize,
        asset_id: u64,
        width_cells: usize,
        height_cells: usize,
    ) -> Option<u64> {
        let line_id = self.line_id(row)?;
        let id = self.next_anchor_id;
        self.next_anchor_id = self.next_anchor_id.saturating_add(1);
        self.image_anchors.push(ImageAnchor {
            id,
            line_id,
            col,
            width_cells: width_cells.max(1),
            height_cells: height_cells.max(1),
            asset_id,
        });
        self.dirty.mark(row);
        Some(id)
    }

    /// Returns all live inline image anchors still retained within scrollback or viewport.
    #[must_use]
    pub fn image_anchors(&self) -> &[ImageAnchor] {
        &self.image_anchors
    }

    /// Scrolls the viewport up by one line into bounded scrollback.
    pub fn scroll_up(&mut self) {
        self.shift_lines(0..self.rows, LineShift::Scroll, self.default_bg);
    }

    pub(crate) fn shift_lines(&mut self, rows: Range<usize>, shift: LineShift, bg: u32) {
        let (insert, count) = match shift {
            LineShift::Scroll => (false, 1),
            LineShift::Insert(count) => (true, count),
            LineShift::Delete(count) => (false, count),
        };
        let count = count.min(rows.len());
        if count == 0 {
            return;
        }
        let cleared = if insert {
            self.screen[rows.clone()].rotate_right(count);
            self.screen_ids[rows.clone()].rotate_right(count);
            rows.start..rows.start + count
        } else {
            self.screen[rows.clone()].rotate_left(count);
            self.screen_ids[rows.clone()].rotate_left(count);
            rows.end - count..rows.end
        };
        if matches!(shift, LineShift::Scroll) && rows == (0..self.rows) {
            let row = cleared.start;
            let mut line = Vec::new();
            if let Some((id, evicted)) = self
                .scrollback
                .push((self.screen_ids[row], std::mem::take(&mut self.screen[row])))
            {
                for (col, cell) in evicted.iter().enumerate() {
                    if cell.has_extended() {
                        self.extended.remove(&(id, col));
                    }
                }
                self.image_anchors.retain(|anchor| anchor.line_id != id);
                line = evicted;
            }
            let blank = Cell::blank(self.default_fg, bg);
            line.fill(blank);
            line.resize(self.cols, blank);
            self.screen[row] = line;
            self.screen_ids[row] = self.next_id();
        } else {
            for row in cleared {
                self.erase_line(row, 0..self.cols, bg);
                self.screen_ids[row] = self.next_id();
            }
        }
        self.dirty.mark(rows.start);
        self.dirty.mark(rows.end - 1);
    }

    fn next_id(&mut self) -> BufferLineId {
        let id = BufferLineId(self.next_line_id);
        self.next_line_id = self.next_line_id.saturating_add(1);
        id
    }

    /// Clears all cells in `row` from `start_col..cols`, including any intersecting wide cell.
    pub fn clear_line_from(&mut self, row: usize, start_col: usize) {
        self.erase_line(row, start_col..self.cols, self.default_bg);
    }

    pub(crate) fn erase_line(&mut self, row: usize, mut cols: Range<usize>, bg: u32) {
        let Some(line) = self.screen.get_mut(row) else {
            return;
        };
        if cols.is_empty() {
            return;
        }
        if line[cols.start].width() == 0 {
            cols.start = cols.start.saturating_sub(1);
        }
        if line[cols.end - 1].width() == 2 {
            cols.end += 1;
        }
        let id = self.screen_ids[row];
        let blank = Cell::blank(self.default_fg, bg);
        for col in cols.clone() {
            if line[col].has_extended() {
                self.extended.remove(&(id, col));
            }
            line[col] = blank;
        }
        self.image_anchors.retain(|anchor| {
            anchor.line_id != id
                || anchor.col >= cols.end
                || anchor.col.saturating_add(anchor.width_cells) <= cols.start
        });
        self.dirty.mark(row);
    }

    pub(crate) fn erase_rows(&mut self, rows: Range<usize>, bg: u32) {
        for row in rows {
            self.erase_line(row, 0..self.cols, bg);
        }
    }

    pub(crate) fn invalidate(&mut self) {
        self.dirty.mark_all(self.rows);
    }

    /// Clears the entire viewport screen, leaving scrollback untouched.
    pub fn clear_screen(&mut self) {
        self.erase_rows(0..self.rows, self.default_bg);
    }

    /// Extracts trimmed UTF-8 text for visible `row`, including combining graphemes from the
    /// sparse extended side table.
    #[must_use]
    pub fn row_text(&self, row: usize) -> String {
        let Some(cells) = self.screen.get(row) else {
            return String::new();
        };
        let mut out = String::with_capacity(cells.len());
        for (col, &cell) in cells.iter().enumerate() {
            if cell.width() > 0 {
                if cell.has_extended()
                    && let Some(ext) = self.extended(row, col)
                    && !ext.grapheme().is_empty()
                {
                    out.push_str(ext.grapheme());
                } else {
                    out.push(cell.ch());
                }
            }
        }
        out.trim_end().to_owned()
    }

    /// Extracts selected plain text between `(start_row, start_col)` and `(end_row, end_col)`
    /// (inclusive of start, exclusive of end column on the final row) for clipboard copy.
    #[must_use]
    pub fn select_text(&self, start: (usize, usize), end: (usize, usize)) -> String {
        let (s, e) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        let mut lines = Vec::new();
        for row in s.0..=e.0.min(self.rows.saturating_sub(1)) {
            let Some(cells) = self.screen.get(row) else {
                continue;
            };
            let c0 = if row == s.0 { s.1 } else { 0 };
            let c1 = if row == e.0 {
                e.1.min(cells.len())
            } else {
                cells.len()
            };
            let mut buf = String::new();
            for (col, &cell) in cells.iter().enumerate().take(c1).skip(c0) {
                if cell.width() > 0 {
                    if cell.has_extended()
                        && let Some(ext) = self.extended(row, col)
                        && !ext.grapheme().is_empty()
                    {
                        buf.push_str(ext.grapheme());
                    } else {
                        buf.push(cell.ch());
                    }
                }
            }
            lines.push(buf.trim_end().to_owned());
        }
        lines.join("\n")
    }

    /// Searches across both retained scrollback history and visible viewport rows for `needle`.
    #[must_use]
    pub fn search(&self, needle: &str, case_sensitive: bool) -> Vec<SearchMatch> {
        if needle.is_empty() {
            return Vec::new();
        }
        let target = if case_sensitive {
            needle.to_owned()
        } else {
            needle.to_lowercase()
        };
        let mut matches = Vec::new();
        for idx in 0..self.scrollback.len() {
            if let Some((line_id, cells)) = self.scrollback.get(idx) {
                search_line(*line_id, cells, &target, case_sensitive, &mut matches);
            }
        }
        for (&line_id, cells) in self.screen_ids.iter().zip(&self.screen) {
            search_line(line_id, cells, &target, case_sensitive, &mut matches);
        }
        matches
    }

    /// Returns the number of historical lines stored in the bounded scrollback buffer.
    #[must_use]
    pub fn scrollback_len(&self) -> usize {
        self.scrollback.len()
    }

    /// Reads a historical line from the scrollback ring (`0` is oldest retained).
    #[must_use]
    pub fn scrollback_line(&self, index: usize) -> Option<&[Cell]> {
        self.scrollback
            .get(index)
            .map(|(_, cells)| cells.as_slice())
    }

    /// Consumes and resets the coalesced dirty-row range.
    pub fn take_dirty_rows(&mut self) -> Option<(usize, usize)> {
        self.dirty.take()
    }
}

fn search_line(
    line_id: BufferLineId,
    cells: &[Cell],
    needle: &str,
    case_sensitive: bool,
    out: &mut Vec<SearchMatch>,
) {
    // 为每个非延续单元格建立字符偏移到列索引的映射表，确保宽字符列号准确。
    let mut text = String::with_capacity(cells.len());
    let mut byte_to_col = Vec::with_capacity(cells.len());
    for (col, &cell) in cells.iter().enumerate() {
        if cell.width() > 0 {
            let ch = cell.ch();
            let piece = if case_sensitive {
                ch.to_string()
            } else {
                ch.to_lowercase().to_string()
            };
            for _ in 0..piece.len() {
                byte_to_col.push((col, usize::from(cell.width())));
            }
            text.push_str(&piece);
        }
    }
    let mut offset = 0usize;
    while let Some(pos) = text[offset..].find(needle) {
        let abs_start = offset + pos;
        let abs_end = abs_start + needle.len();
        if let (Some(&(col_start, _)), Some(&(last_col, last_w))) = (
            byte_to_col.get(abs_start),
            byte_to_col.get(abs_end.saturating_sub(1)),
        ) {
            out.push(SearchMatch {
                line_id,
                col_start,
                col_end: last_col + last_w,
            });
        }
        offset = abs_end;
    }
}
