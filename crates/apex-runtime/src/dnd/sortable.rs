//! Optimistic transform-only [`SortPreview`] shifting sibling items during drag without
//! mutating the model or re-running layout (`docs/IMPLEMENTATION.md` §20.10.11).

/// Preview of a pending reorder from `from` to `to` within an optional container `group`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortPreview {
    from: usize,
    to: usize,
    group: Option<String>,
}

impl SortPreview {
    /// Creates an optimistic sort preview moving index `from` toward `to`.
    #[must_use]
    pub fn new(from: usize, to: usize, group: Option<&str>) -> Self {
        Self {
            from,
            to,
            group: group.map(str::to_owned),
        }
    }

    /// Original index of the dragged item.
    #[must_use]
    pub const fn from(&self) -> usize {
        self.from
    }

    /// Current preview target index.
    #[must_use]
    pub const fn to(&self) -> usize {
        self.to
    }

    /// Optional container group name (for multi-column kanban boards).
    #[must_use]
    pub fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// Updates the preview target index as the dragged item hovers new slots.
    pub fn update_target(&mut self, to: usize) {
        self.to = to;
    }

    /// Computes the visual axis translation (in logical pixels) for sibling `index` so items
    /// smoothly make room during drag with zero layout recomputation.
    #[must_use]
    pub fn item_offset(&self, index: usize, item_extent: f32) -> f32 {
        if index == self.from || self.from == self.to {
            return 0.0;
        }
        if self.from < self.to && index > self.from && index <= self.to {
            -item_extent
        } else if self.from > self.to && index >= self.to && index < self.from {
            item_extent
        } else {
            0.0
        }
    }

    /// Commits the single final reorder to `items` upon drop, returning `(from, to)`.
    pub fn apply_to_vec<T>(&self, items: &mut Vec<T>) -> (usize, usize) {
        if self.from < items.len() && self.to < items.len() && self.from != self.to {
            let item = items.remove(self.from);
            items.insert(self.to, item);
        }
        (self.from, self.to)
    }
}
