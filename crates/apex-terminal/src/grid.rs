//! Terminal viewport grid, dirty-row coalescing, sparse side table, and IME preedit overlay.

use std::collections::HashMap;

use crate::cell::{Cell, ExtendedCell};
use crate::circular::CircularList;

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
}

/// Active screen cell matrix paired with bounded scrollback ring buffer and sparse extended side table.
#[derive(Debug, Clone)]
pub struct Grid {
    rows: usize,
    cols: usize,
    screen: Vec<Vec<Cell>>,
    scrollback: CircularList<Vec<Cell>>,
    extended: HashMap<(usize, usize), ExtendedCell>,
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
        let mut dirty = DirtyRows::default();
        dirty.mark_all(rows);
        Self {
            rows,
            cols,
            screen,
            scrollback: CircularList::with_capacity(scrollback_limit),
            extended: HashMap::new(),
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

    /// Returns the cell at `(row, col)` if in bounds.
    #[must_use]
    pub fn cell(&self, row: usize, col: usize) -> Option<Cell> {
        self.screen.get(row)?.get(col).copied()
    }

    /// Writes `cell` at `(row, col)` and marks `row` dirty.
    pub fn set_cell(&mut self, row: usize, col: usize, cell: Cell) {
        if let Some(slot) = self.screen.get_mut(row).and_then(|line| line.get_mut(col)) {
            if *slot != cell {
                *slot = cell;
                self.dirty.mark(row);
            }
            if !cell.has_extended() {
                self.extended.remove(&(row, col));
            }
        }
    }

    /// Associates a sparse [`ExtendedCell`] entry with `(row, col)`.
    pub fn set_extended(&mut self, row: usize, col: usize, ext: ExtendedCell) {
        if let Some(cell) = self.cell(row, col) {
            self.set_cell(row, col, cell.with_extended());
            self.extended.insert((row, col), ext);
        }
    }

    /// Looks up sparse extended data for `(row, col)`.
    #[must_use]
    pub fn extended(&self, row: usize, col: usize) -> Option<&ExtendedCell> {
        self.extended.get(&(row, col))
    }

    /// Scrolls the viewport up by one line, pushing the top line into bounded scrollback.
    pub fn scroll_up(&mut self) {
        if self.screen.is_empty() {
            return;
        }
        let evicted = self.screen.remove(0);
        self.scrollback.push(evicted);
        self.screen.push(vec![
            Cell::blank(self.default_fg, self.default_bg);
            self.cols
        ]);
        self.extended.clear();
        self.dirty.mark_all(self.rows);
    }

    /// Clears all cells in `row` from `start_col..cols`.
    pub fn clear_line_from(&mut self, row: usize, start_col: usize) {
        if let Some(line) = self.screen.get_mut(row) {
            let blank = Cell::blank(self.default_fg, self.default_bg);
            for cell in line.iter_mut().skip(start_col) {
                *cell = blank;
            }
            self.dirty.mark(row);
        }
    }

    /// Clears the entire viewport screen.
    pub fn clear_screen(&mut self) {
        let blank = Cell::blank(self.default_fg, self.default_bg);
        for row in &mut self.screen {
            row.fill(blank);
        }
        self.extended.clear();
        self.dirty.mark_all(self.rows);
    }

    /// Extracts trimmed UTF-8 text for visible `row`.
    #[must_use]
    pub fn row_text(&self, row: usize) -> String {
        let Some(cells) = self.screen.get(row) else {
            return String::new();
        };
        let mut out = String::with_capacity(cells.len());
        for &cell in cells {
            if cell.width() > 0 {
                out.push(cell.ch());
            }
        }
        out.trim_end().to_owned()
    }

    /// Returns the number of historical lines stored in the bounded scrollback buffer.
    #[must_use]
    pub fn scrollback_len(&self) -> usize {
        self.scrollback.len()
    }

    /// Reads a historical line from the scrollback ring (`0` is oldest retained).
    #[must_use]
    pub fn scrollback_line(&self, index: usize) -> Option<&[Cell]> {
        self.scrollback.get(index).map(Vec::as_slice)
    }

    /// Consumes and resets the coalesced dirty-row range.
    pub fn take_dirty_rows(&mut self) -> Option<(usize, usize)> {
        self.dirty.take()
    }
}
