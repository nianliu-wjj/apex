use std::ops::Range;

use thiserror::Error;

const MAX_ROWS: usize = 10_000_000;
const UNITS: f64 = 256.0;
const MIN_HEIGHT: f64 = 1.0 / UNITS;
const MAX_HEIGHT: f64 = 1_000_000.0;

/// Invalid dimensions or row identity for a virtualized axis.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
#[non_exhaustive]
pub enum SizeError {
    /// The requested row count exceeds the size-table memory budget.
    #[error("virtual row count {0} exceeds {MAX_ROWS}")]
    TooManyRows(usize),
    /// A row must have a positive, finite, representable height.
    #[error("virtual row height {0} is outside {MIN_HEIGHT}..={MAX_HEIGHT} logical pixels")]
    InvalidHeight(f64),
    /// No such row exists in the table.
    #[error("virtual row {0} is out of bounds")]
    MissingRow(usize),
    /// The allocator could not reserve memory for the rows.
    #[error("could not allocate a size table for {0} rows")]
    Allocation(usize),
}

/// The row and intra-row offset at the leading edge of a viewport.
/// Remap `index` by stable item key if the data is reordered before restoring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Zero-based source position before the data changes.
    pub index: usize,
    /// Distance from this row's leading edge, in logical pixels.
    pub within: f64,
}

/// Height estimates replaced by measurements as rows enter a virtual window.
/// Stores sizes at 1/256 logical pixel precision; updates and viewport queries are logarithmic.
///
/// ```
/// use apex_virtual::{SizeError, SizeTable};
/// # fn main() -> Result<(), SizeError> {
/// let mut sizes = SizeTable::new(100_000, 24.0)?;
/// let anchor = sizes.anchor_at(72_008.0).ok_or(SizeError::MissingRow(3000))?;
/// sizes.measure(5, 64.0)?;
/// let scroll = sizes.offset_for(anchor).ok_or(SizeError::MissingRow(anchor.index))?;
/// assert_eq!(scroll, 72_048.0);
/// assert_eq!(sizes.visible_range(scroll, 40.0, 1), 2999..3003);
/// # Ok(())
/// # }
/// ```
pub struct SizeTable {
    heights: Vec<u32>,
    // Fenwick tree: bucket i covers the last lowbit(i) rows ending at i.
    sums: Vec<u64>,
}

impl SizeTable {
    /// Assigns every row the same initial estimate.
    /// # Errors
    /// Rejects more than ten million rows, heights outside 1/256..=1,000,000
    /// logical pixels, and allocation failure.
    pub fn new(count: usize, estimate: f64) -> Result<Self, SizeError> {
        if count > MAX_ROWS {
            return Err(SizeError::TooManyRows(count));
        }
        let estimate = units(estimate)?;
        let mut heights = Vec::new();
        let mut sums = Vec::new();
        heights
            .try_reserve_exact(count)
            .map_err(|_| SizeError::Allocation(count))?;
        sums.try_reserve_exact(count + 1)
            .map_err(|_| SizeError::Allocation(count))?;
        heights.resize(count, estimate);
        sums.extend((0..=count).map(|i| u64::from(estimate) * lowbit(i) as u64));
        Ok(Self { heights, sums })
    }

    /// Number of source rows, including unmounted rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.heights.len()
    }

    /// Returns whether there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.heights.is_empty()
    }

    /// Replaces an estimate or previous measurement; returns whether the effective height changed.
    /// # Errors
    /// Rejects a missing row or an invalid height without changing the table.
    pub fn measure(&mut self, index: usize, height: f64) -> Result<bool, SizeError> {
        let height = units(height)?;
        let old = self
            .heights
            .get_mut(index)
            .ok_or(SizeError::MissingRow(index))?;
        if *old == height {
            return Ok(false);
        }
        let old = std::mem::replace(old, height);
        let mut bucket = index + 1;
        while let Some(sum) = self.sums.get_mut(bucket) {
            *sum = *sum - u64::from(old) + u64::from(height);
            bucket += lowbit(bucket);
        }
        Ok(true)
    }

    /// Offset of a row's leading edge. `index == len()` returns the content extent.
    #[must_use]
    pub fn offset_of(&self, mut index: usize) -> Option<f64> {
        if index > self.len() {
            return None;
        }
        let mut total = 0;
        while index > 0 {
            total += self.sums[index];
            index -= lowbit(index);
        }
        Some(total as f64 / UNITS)
    }

    /// Includes only rows intersecting the half-open viewport, plus up to `overscan` on each side.
    /// Returns an empty range if the viewport has no positive finite extent or does not intersect.
    #[must_use]
    pub fn visible_range(&self, offset: f64, viewport: f64, overscan: usize) -> Range<usize> {
        if !offset.is_finite() || !viewport.is_finite() || viewport <= 0.0 || self.is_empty() {
            return 0..0;
        }
        let end = offset + viewport;
        if end <= offset.max(0.0) {
            return 0..0;
        }
        let first = self.seek(offset.max(0.0) * UNITS);
        if first == self.len() {
            return first..first;
        }
        let last = self.seek((end * UNITS).ceil() - 1.0).saturating_add(1);
        first.saturating_sub(overscan)..last.saturating_add(overscan).min(self.len())
    }

    /// Captures the leading row for a finite offset, clamped to the content extent.
    #[must_use]
    pub fn anchor_at(&self, offset: f64) -> Option<Anchor> {
        if !offset.is_finite() || self.is_empty() {
            return None;
        }
        let offset = offset.clamp(0.0, self.offset_of(self.len())?);
        let index = self.seek(offset * UNITS).min(self.len() - 1);
        Some(Anchor {
            index,
            within: offset - self.offset_of(index)?,
        })
    }

    /// Restores the anchor to its row, clamping the intra-row offset if it shrank.
    /// Returns `None` for a missing row or a non-finite intra-row offset.
    #[must_use]
    pub fn offset_for(&self, anchor: Anchor) -> Option<f64> {
        let height = f64::from(*self.heights.get(anchor.index)?) / UNITS;
        anchor
            .within
            .is_finite()
            .then_some(self.offset_of(anchor.index)? + anchor.within.clamp(0.0, height))
    }

    fn seek(&self, limit: f64) -> usize {
        let mut index = 0;
        let mut prefix = 0;
        let mut step = self.len().checked_next_power_of_two().unwrap_or(1);
        while step != 0 {
            let candidate = index + step;
            if let Some(&sum) = self.sums.get(candidate)
                && (prefix + sum) as f64 <= limit
            {
                index = candidate;
                prefix += sum;
            }
            step >>= 1;
        }
        index
    }
}

fn units(height: f64) -> Result<u32, SizeError> {
    if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) {
        return Err(SizeError::InvalidHeight(height));
    }
    Ok((height * UNITS).round() as u32)
}

const fn lowbit(index: usize) -> usize {
    index & index.wrapping_neg()
}
