//! Horizontal column metrics with pinned leading columns and O(log n) viewport windowing.

use std::ops::Range;

use crate::r#virtual::size_table::{SizeError, SizeTable};

/// Horizontal layout metrics supporting pinned leading columns and variable scrollable column widths.
pub struct ColumnLayout {
    pinned_count: usize,
    widths: SizeTable,
}

impl ColumnLayout {
    /// Creates a horizontal column model from authored widths and the count of leading pinned columns.
    ///
    /// # Errors
    /// Returns [`SizeError`] when widths are invalid or `pinned_count > widths.len()`.
    pub fn new(widths: &[f64], pinned_count: usize) -> Result<Self, SizeError> {
        if pinned_count > widths.len() {
            return Err(SizeError::MissingRow(pinned_count));
        }
        let mut table = SizeTable::new(widths.len(), 1.0)?;
        for (index, &width) in widths.iter().enumerate() {
            table.measure(index, width)?;
        }
        Ok(Self {
            pinned_count,
            widths: table,
        })
    }

    /// Total number of columns (pinned + scrollable).
    #[must_use]
    pub fn len(&self) -> usize {
        self.widths.len()
    }

    /// Returns whether there are no columns.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.widths.is_empty()
    }

    /// Number of leading pinned columns that remain stationary during horizontal scrolling.
    #[must_use]
    pub const fn pinned_count(&self) -> usize {
        self.pinned_count
    }

    /// Total logical width occupied by pinned columns.
    #[must_use]
    pub fn pinned_width(&self) -> f64 {
        self.widths.offset_of(self.pinned_count).unwrap_or(0.0)
    }

    /// Total logical width of all columns combined.
    #[must_use]
    pub fn total_width(&self) -> f64 {
        self.widths.offset_of(self.widths.len()).unwrap_or(0.0)
    }

    /// Scrollable logical width (excluding pinned columns).
    #[must_use]
    pub fn scrollable_width(&self) -> f64 {
        (self.total_width() - self.pinned_width()).max(0.0)
    }

    /// Maximum valid horizontal scroll offset for `viewport_width`.
    #[must_use]
    pub fn max_scroll_x(&self, viewport_width: f64) -> f64 {
        if !viewport_width.is_finite() || viewport_width <= 0.0 {
            return 0.0;
        }
        let available = (viewport_width - self.pinned_width()).max(0.0);
        (self.scrollable_width() - available).max(0.0)
    }

    /// Leading logical x-offset of column `index` within the full table.
    #[must_use]
    pub fn offset_of(&self, index: usize) -> Option<f64> {
        self.widths.offset_of(index)
    }

    /// Updates a single column's logical width in O(log n).
    ///
    /// # Errors
    /// Returns [`SizeError`] if `index` is out of range or `width` is invalid.
    pub fn set_width(&mut self, index: usize, width: f64) -> Result<bool, SizeError> {
        self.widths.measure(index, width)
    }

    /// Computes the half-open range of scrollable columns (indices `>= pinned_count`) visible
    /// at horizontal scroll offset `scroll_x` within `viewport_width`, expanded by `overscan`.
    #[must_use]
    pub fn visible_scrollable_range(
        &self,
        scroll_x: f64,
        viewport_width: f64,
        overscan: usize,
    ) -> Range<usize> {
        let total = self.widths.len();
        if self.pinned_count >= total || !viewport_width.is_finite() || viewport_width <= 0.0 {
            return self.pinned_count..self.pinned_count;
        }
        let pinned_w = self.pinned_width();
        let avail = (viewport_width - pinned_w).max(0.0);
        if avail <= 0.0 {
            return self.pinned_count..self.pinned_count;
        }
        let clamped_x = scroll_x.clamp(0.0, self.max_scroll_x(viewport_width));
        let abs_offset = pinned_w + clamped_x;
        let raw = self.widths.visible_range(abs_offset, avail, overscan);
        let start = raw.start.max(self.pinned_count);
        let end = raw.end.max(start).min(total);
        start..end
    }
}
