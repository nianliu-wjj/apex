//! Two-axis dynamic-size virtual grid (`DynamicSizeGrid`) and virtualized dropdown window helper,
//! completing the four-quadrant virtualization primitives (fixed/dynamic × list/grid).

use std::ops::Range;

use crate::r#virtual::{Anchor, SizeError, SizeTable};

/// Visible cell window computed by [`DynamicSizeGrid::visible_window`].
#[derive(Debug, Clone, PartialEq)]
pub struct DynamicGridWindow {
    rows: Range<usize>,
    cols: Range<usize>,
    offset_x: f64,
    offset_y: f64,
    total_width: f64,
    total_height: f64,
}

impl DynamicGridWindow {
    /// Visible row index range including overscan.
    #[must_use]
    pub fn rows(&self) -> Range<usize> {
        self.rows.clone()
    }

    /// Visible column index range including overscan.
    #[must_use]
    pub fn cols(&self) -> Range<usize> {
        self.cols.clone()
    }

    /// Leading horizontal pixel offset of `cols().start`.
    #[must_use]
    pub const fn offset_x(&self) -> f64 {
        self.offset_x
    }

    /// Leading vertical pixel offset of `rows().start`.
    #[must_use]
    pub const fn offset_y(&self) -> f64 {
        self.offset_y
    }

    /// Total scroll width across all columns.
    #[must_use]
    pub const fn total_width(&self) -> f64 {
        self.total_width
    }

    /// Total scroll height across all rows.
    #[must_use]
    pub const fn total_height(&self) -> f64 {
        self.total_height
    }

    /// Number of mounted cells in this window.
    #[must_use]
    pub fn cell_count(&self) -> usize {
        self.rows.len().saturating_mul(self.cols.len())
    }
}

/// Two-axis scroll anchor preserving both leading row and leading column across dynamic resizing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridAnchor {
    row: Anchor,
    col: Anchor,
}

impl GridAnchor {
    /// Leading vertical row anchor.
    #[must_use]
    pub const fn row(self) -> Anchor {
        self.row
    }

    /// Leading horizontal column anchor.
    #[must_use]
    pub const fn col(self) -> Anchor {
        self.col
    }
}

/// Virtualized 2D grid supporting independent per-row heights and per-column widths via two
/// logarithmic Fenwick [`SizeTable`] axes, with anchor-stable dynamic measurement updates.
pub struct DynamicSizeGrid {
    rows: SizeTable,
    cols: SizeTable,
}

impl DynamicSizeGrid {
    /// Creates a dynamic-size grid with `row_count × col_count` cells initialized to uniform estimates.
    ///
    /// # Errors
    /// Propagates [`SizeError`] if either axis exceeds the row limit or has invalid initial dimensions.
    pub fn new(
        row_count: usize,
        col_count: usize,
        row_estimate: f64,
        col_estimate: f64,
    ) -> Result<Self, SizeError> {
        let rows = SizeTable::new(row_count, row_estimate)?;
        let cols = SizeTable::new(col_count, col_estimate)?;
        Ok(Self { rows, cols })
    }

    /// Total logical row count.
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Total logical column count.
    #[must_use]
    pub fn col_count(&self) -> usize {
        self.cols.len()
    }

    /// Replaces the measured height of `row`. Returns `true` if the quantized height changed.
    ///
    /// # Errors
    /// Rejects out-of-bounds row indices or invalid heights.
    pub fn measure_row(&mut self, row: usize, height: f64) -> Result<bool, SizeError> {
        self.rows.measure(row, height)
    }

    /// Replaces the measured width of `col`. Returns `true` if the quantized width changed.
    ///
    /// # Errors
    /// Rejects out-of-bounds column indices or invalid widths.
    pub fn measure_col(&mut self, col: usize, width: f64) -> Result<bool, SizeError> {
        self.cols.measure(col, width)
    }

    /// Total vertical content extent.
    #[must_use]
    pub fn total_height(&self) -> f64 {
        self.rows.offset_of(self.rows.len()).unwrap_or(0.0)
    }

    /// Total horizontal content extent.
    #[must_use]
    pub fn total_width(&self) -> f64 {
        self.cols.offset_of(self.cols.len()).unwrap_or(0.0)
    }

    /// Pixel bounding rectangle `[x, y, width, height]` of cell `(row, col)`.
    #[must_use]
    pub fn cell_rect(&self, row: usize, col: usize) -> Option<[f64; 4]> {
        if row >= self.rows.len() || col >= self.cols.len() {
            return None;
        }
        let y0 = self.rows.offset_of(row)?;
        let y1 = self.rows.offset_of(row + 1)?;
        let x0 = self.cols.offset_of(col)?;
        let x1 = self.cols.offset_of(col + 1)?;
        Some([x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)])
    }

    /// Captures a 2D scroll anchor at `(scroll_x, scroll_y)` prior to measuring off-screen cells.
    #[must_use]
    pub fn anchor_at(&self, scroll_x: f64, scroll_y: f64) -> Option<GridAnchor> {
        let row = self.rows.anchor_at(scroll_y)?;
        let col = self.cols.anchor_at(scroll_x)?;
        Some(GridAnchor { row, col })
    }

    /// Restores `(scroll_x, scroll_y)` from a previously captured [`GridAnchor`] after resizing.
    #[must_use]
    pub fn offset_for(&self, anchor: GridAnchor) -> Option<(f64, f64)> {
        let x = self.cols.offset_for(anchor.col)?;
        let y = self.rows.offset_for(anchor.row)?;
        Some((x, y))
    }

    /// Computes the visible row/column ranges and leading pixel offsets for the viewport.
    #[must_use]
    pub fn visible_window(
        &self,
        scroll_x: f64,
        scroll_y: f64,
        viewport_width: f64,
        viewport_height: f64,
        overscan_rows: usize,
        overscan_cols: usize,
    ) -> DynamicGridWindow {
        let rows = self
            .rows
            .visible_range(scroll_y, viewport_height, overscan_rows);
        let cols = self
            .cols
            .visible_range(scroll_x, viewport_width, overscan_cols);
        let offset_x = self.cols.offset_of(cols.start).unwrap_or(0.0);
        let offset_y = self.rows.offset_of(rows.start).unwrap_or(0.0);
        DynamicGridWindow {
            rows,
            cols,
            offset_x,
            offset_y,
            total_width: self.total_width(),
            total_height: self.total_height(),
        }
    }
}

/// Lightweight virtualized dropdown list viewport window for large Select/Combobox option lists.
#[derive(Debug, Clone, PartialEq)]
pub struct VirtualDropdownWindow {
    item_count: usize,
    item_height: f64,
    max_visible_items: usize,
    overscan: usize,
}

impl VirtualDropdownWindow {
    /// Creates a virtualized dropdown window descriptor.
    #[must_use]
    pub fn new(item_count: usize, item_height: f64, max_visible_items: usize) -> Self {
        Self {
            item_count,
            item_height: if item_height.is_finite() && item_height > 0.0 {
                item_height
            } else {
                28.0
            },
            max_visible_items: max_visible_items.max(1),
            overscan: 2,
        }
    }

    /// Viewport height in logical pixels, capped by `max_visible_items`.
    #[must_use]
    pub fn viewport_height(&self) -> f64 {
        self.item_count.min(self.max_visible_items) as f64 * self.item_height
    }

    /// Total scrollable content height in logical pixels.
    #[must_use]
    pub fn total_height(&self) -> f64 {
        self.item_count as f64 * self.item_height
    }

    /// Computes visible option range `[start..end)` at `scroll_top`.
    #[must_use]
    pub fn visible_range(&self, scroll_top: f64) -> Range<usize> {
        if self.item_count == 0 || !scroll_top.is_finite() {
            return 0..0;
        }
        let scroll = scroll_top.clamp(0.0, (self.total_height() - self.viewport_height()).max(0.0));
        let first = (scroll / self.item_height).floor() as usize;
        let last = ((scroll + self.viewport_height()) / self.item_height).ceil() as usize;
        first.saturating_sub(self.overscan)..last.saturating_add(self.overscan).min(self.item_count)
    }

    /// Computes the scroll offset required to bring `active_index` into view.
    #[must_use]
    pub fn scroll_into_view(&self, current_scroll: f64, active_index: usize) -> f64 {
        if self.item_count == 0 {
            return 0.0;
        }
        let idx = active_index.min(self.item_count - 1);
        let item_top = idx as f64 * self.item_height;
        let item_bottom = item_top + self.item_height;
        let vp = self.viewport_height();
        let scroll = if current_scroll.is_finite() {
            current_scroll.max(0.0)
        } else {
            0.0
        };
        if item_top < scroll {
            item_top
        } else if item_bottom > scroll + vp {
            (item_bottom - vp).max(0.0)
        } else {
            scroll
        }
    }
}
