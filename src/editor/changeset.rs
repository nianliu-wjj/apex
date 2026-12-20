//! Composable, invertible [`ChangeSet`] with exact coordinate mapping (`map_pos`, `compose`, `invert`).

use crate::editor::error::EditorError;
use crate::editor::rope::Rope;

/// Bias controlling which side a position sticks to when an insertion occurs exactly at that offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapAssoc {
    /// Stay before newly inserted text (like a left-leaning anchor).
    Before,
    /// Move after newly inserted text (like an advancing caret).
    After,
}

/// One atomic replacement `[start..end)` → `insert` in pre-change coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    start: usize,
    end: usize,
    insert: String,
}

impl Change {
    /// Creates a replacement change from `[start..end)` to `insert`.
    ///
    /// # Errors
    /// Returns [`EditorError::InvalidRange`] when `start > end`.
    pub fn new(start: usize, end: usize, insert: impl Into<String>) -> Result<Self, EditorError> {
        if start > end {
            return Err(EditorError::InvalidRange {
                start,
                end,
                doc_len: end,
            });
        }
        Ok(Self {
            start,
            end,
            insert: insert.into(),
        })
    }

    /// Returns the replacement start byte offset.
    #[must_use]
    pub const fn start(&self) -> usize {
        self.start
    }

    /// Returns the replacement end byte offset.
    #[must_use]
    pub const fn end(&self) -> usize {
        self.end
    }

    /// Returns the deleted byte length.
    #[must_use]
    pub const fn deleted_len(&self) -> usize {
        self.end - self.start
    }

    /// Returns the inserted text slice.
    #[must_use]
    pub fn insert(&self) -> &str {
        &self.insert
    }
}

/// Ordered, non-overlapping set of edits transforming a document from `old_len` to `new_len`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeSet {
    old_len: usize,
    changes: Vec<Change>,
}

impl ChangeSet {
    /// Constructs a validated [`ChangeSet`] from sorted, non-overlapping changes.
    ///
    /// # Errors
    /// Returns [`EditorError`] when changes overlap, are unsorted, or exceed `old_len`.
    pub fn new(old_len: usize, changes: Vec<Change>) -> Result<Self, EditorError> {
        let mut prev_end = 0usize;
        for change in &changes {
            if change.start < prev_end {
                return Err(EditorError::OverlappingChanges);
            }
            if change.end > old_len {
                return Err(EditorError::InvalidRange {
                    start: change.start,
                    end: change.end,
                    doc_len: old_len,
                });
            }
            prev_end = change.end;
        }
        Ok(Self { old_len, changes })
    }

    /// Creates an empty no-op change set.
    #[must_use]
    pub const fn empty(doc_len: usize) -> Self {
        Self {
            old_len: doc_len,
            changes: Vec::new(),
        }
    }

    /// Returns true if no edits are recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Returns the source document byte length.
    #[must_use]
    pub const fn old_len(&self) -> usize {
        self.old_len
    }

    /// Returns the resulting document byte length after applying this change set.
    #[must_use]
    pub fn new_len(&self) -> usize {
        let mut len = self.old_len;
        for change in &self.changes {
            len = len - change.deleted_len() + change.insert.len();
        }
        len
    }

    /// Returns the ordered slice of individual changes.
    #[must_use]
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    /// Applies all changes to `doc`, returning the updated persistent [`Rope`].
    ///
    /// # Errors
    /// Returns [`EditorError`] if any offset is invalid for `doc`.
    pub fn apply(&self, doc: &Rope) -> Result<Rope, EditorError> {
        if doc.len_bytes() != self.old_len {
            return Err(EditorError::InvalidOffset {
                offset: self.old_len,
                doc_len: doc.len_bytes(),
            });
        }
        let mut next = doc.clone();
        // Apply from back to front so earlier pre-change offsets remain valid without shifting.
        for change in self.changes.iter().rev() {
            next = next.replace(change.start..change.end, &change.insert)?;
        }
        Ok(next)
    }

    /// Maps a byte position `pos` through this change set with tie-breaking `assoc`.
    #[must_use]
    pub fn map_pos(&self, pos: usize, assoc: MapAssoc) -> usize {
        let mut delta: isize = 0;
        for change in &self.changes {
            if pos < change.start {
                break;
            }
            let added = change.insert.len() as isize;
            let removed = change.deleted_len() as isize;
            if pos > change.end {
                delta += added - removed;
            } else if change.start == change.end {
                // Pure insertion at `pos`.
                if assoc == MapAssoc::After {
                    delta += added;
                }
                break;
            } else {
                // Position falls inside a replaced range `[start..end]`.
                let mapped_start = (change.start as isize + delta).max(0) as usize;
                return match assoc {
                    MapAssoc::Before => mapped_start,
                    MapAssoc::After => mapped_start + change.insert.len(),
                };
            }
        }
        (pos as isize + delta).max(0) as usize
    }

    /// Computes the exact inverse [`ChangeSet`] against `old_doc` so undo restores the original text.
    ///
    /// # Errors
    /// Returns [`EditorError`] if `old_doc` does not match `self.old_len`.
    pub fn invert(&self, old_doc: &Rope) -> Result<Self, EditorError> {
        if old_doc.len_bytes() != self.old_len {
            return Err(EditorError::InvalidOffset {
                offset: self.old_len,
                doc_len: old_doc.len_bytes(),
            });
        }
        let mut inverse_changes = Vec::with_capacity(self.changes.len());
        let mut offset_delta: isize = 0;
        for change in &self.changes {
            let deleted_text = old_doc.slice_to_string(change.start..change.end)?;
            let new_start = (change.start as isize + offset_delta).max(0) as usize;
            let new_end = new_start + change.insert.len();
            inverse_changes.push(Change::new(new_start, new_end, deleted_text)?);
            offset_delta += change.insert.len() as isize - change.deleted_len() as isize;
        }
        Self::new(self.new_len(), inverse_changes)
    }

    /// Composes `self` followed sequentially by `next` into a single equivalent [`ChangeSet`]
    /// relative to `old_doc`.
    ///
    /// # Errors
    /// Returns [`EditorError`] if lengths do not align.
    pub fn compose(&self, next: &Self, old_doc: &Rope) -> Result<Self, EditorError> {
        if next.old_len != self.new_len() {
            return Err(EditorError::InvalidOffset {
                offset: next.old_len,
                doc_len: self.new_len(),
            });
        }
        if self.is_empty() {
            return Ok(next.clone());
        }
        if next.is_empty() {
            return Ok(self.clone());
        }
        // Apply both sequentially and record the minimal bounding replacement span.
        let mid = self.apply(old_doc)?;
        let final_doc = next.apply(&mid)?;
        let mut min_old = self.old_len;
        let mut max_old = 0usize;
        for c in &self.changes {
            min_old = min_old.min(c.start);
            max_old = max_old.max(c.end);
        }
        let inv = self.invert(old_doc)?;
        for c in &next.changes {
            let mapped_start = inv.map_pos(c.start, MapAssoc::Before);
            let mapped_end = inv.map_pos(c.end, MapAssoc::After);
            min_old = min_old.min(mapped_start);
            max_old = max_old.max(mapped_end);
        }
        let new_start = next.map_pos(self.map_pos(min_old, MapAssoc::Before), MapAssoc::Before);
        let new_end = next.map_pos(self.map_pos(max_old, MapAssoc::After), MapAssoc::After);
        let replacement = final_doc.slice_to_string(new_start..new_end)?;
        Self::new(
            self.old_len,
            vec![Change::new(min_old, max_old, replacement)?],
        )
    }
}
