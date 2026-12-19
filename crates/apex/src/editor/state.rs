//! Immutable [`EditorState`], [`Transaction`], multi-cursor [`Selection`], undo history, IME, and viewport.

use std::ops::Range;

use apex::r#virtual::SizeTable;

use crate::editor::changeset::{Change, ChangeSet, MapAssoc};
use crate::editor::decoration::DecorationSet;
use crate::editor::error::EditorError;
use crate::editor::rope::Rope;

const MAX_HISTORY_STEPS: usize = 256;

/// Single caret or selection range (`anchor` = fixed end, `head` = moving caret).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionRange {
    anchor: usize,
    head: usize,
}

impl SelectionRange {
    /// Creates a collapsed caret at `pos`.
    #[must_use]
    pub const fn caret(pos: usize) -> Self {
        Self {
            anchor: pos,
            head: pos,
        }
    }

    /// Creates a selection range from `anchor` to `head`.
    #[must_use]
    pub const fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }

    /// Fixed selection origin byte offset.
    #[must_use]
    pub const fn anchor(self) -> usize {
        self.anchor
    }

    /// Active caret byte offset.
    #[must_use]
    pub const fn head(self) -> usize {
        self.head
    }

    /// Ordered lower bound `min(anchor, head)`.
    #[must_use]
    pub const fn from(self) -> usize {
        if self.anchor <= self.head {
            self.anchor
        } else {
            self.head
        }
    }

    /// Ordered upper bound `max(anchor, head)`.
    #[must_use]
    pub const fn to(self) -> usize {
        if self.anchor >= self.head {
            self.anchor
        } else {
            self.head
        }
    }

    /// Returns true if `anchor == head`.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.anchor == self.head
    }
}

/// Multi-cursor selection set mapped automatically across transactions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    ranges: Vec<SelectionRange>,
    primary: usize,
}

impl Default for Selection {
    fn default() -> Self {
        Self::single(SelectionRange::caret(0))
    }
}

impl Selection {
    /// Creates a single-cursor selection.
    #[must_use]
    pub fn single(range: SelectionRange) -> Self {
        Self {
            ranges: vec![range],
            primary: 0,
        }
    }

    /// Creates a multi-cursor selection sorted by `from()`, normalizing overlapping ranges.
    #[must_use]
    pub fn multi(mut ranges: Vec<SelectionRange>, primary: usize) -> Self {
        if ranges.is_empty() {
            return Self::default();
        }
        ranges.sort_by_key(|r| (r.from(), r.to()));
        let clamped = primary.min(ranges.len() - 1);
        Self {
            ranges,
            primary: clamped,
        }
    }

    /// Returns all active selection ranges.
    #[must_use]
    pub fn ranges(&self) -> &[SelectionRange] {
        &self.ranges
    }

    /// Returns the primary selection range.
    #[must_use]
    pub fn primary(&self) -> SelectionRange {
        self.ranges[self.primary]
    }

    /// Maps all cursor anchors and heads through `changes`.
    #[must_use]
    pub fn map(&self, changes: &ChangeSet) -> Self {
        let mapped: Vec<SelectionRange> = self
            .ranges
            .iter()
            .map(|r| {
                SelectionRange::new(
                    changes.map_pos(r.anchor, MapAssoc::After),
                    changes.map_pos(r.head, MapAssoc::After),
                )
            })
            .collect();
        Self::multi(mapped, self.primary)
    }
}

/// Active IME composition overlay isolated from the committed document until commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImeComposition {
    anchor_byte: usize,
    preedit: String,
    cursor_in_preedit: usize,
}

impl ImeComposition {
    /// Creates an active IME preedit overlay anchored at `anchor_byte`.
    #[must_use]
    pub fn new(anchor_byte: usize, preedit: impl Into<String>, cursor_in_preedit: usize) -> Self {
        let text = preedit.into();
        let clamped = cursor_in_preedit.min(text.len());
        Self {
            anchor_byte,
            preedit: text,
            cursor_in_preedit: clamped,
        }
    }

    /// Document byte offset where preedit renders.
    #[must_use]
    pub const fn anchor_byte(&self) -> usize {
        self.anchor_byte
    }

    /// Uncommitted IME preedit text.
    #[must_use]
    pub fn preedit(&self) -> &str {
        &self.preedit
    }

    /// Caret byte offset within `preedit`.
    #[must_use]
    pub const fn cursor_in_preedit(&self) -> usize {
        self.cursor_in_preedit
    }
}

/// Atomic state transition applied to an [`EditorState`].
#[derive(Debug, Clone)]
pub struct Transaction {
    changes: ChangeSet,
    selection: Option<Selection>,
    record_history: bool,
}

impl Transaction {
    /// Creates a transaction carrying `changes`.
    #[must_use]
    pub const fn new(changes: ChangeSet) -> Self {
        Self {
            changes,
            selection: None,
            record_history: true,
        }
    }

    /// Overrides the post-transaction selection instead of auto-mapping.
    #[must_use]
    pub fn with_selection(mut self, selection: Selection) -> Self {
        self.selection = Some(selection);
        self
    }

    /// Controls whether this transaction pushes an inverse step onto the undo stack.
    #[must_use]
    pub const fn record_history(mut self, record: bool) -> Self {
        self.record_history = record;
        self
    }
}

#[derive(Debug, Clone)]
struct HistoryEntry {
    inverse: ChangeSet,
    selection_before: Selection,
}

/// Immutable-by-transaction document editor state with persistent [`Rope`], multi-cursor
/// [`Selection`], mapped [`DecorationSet`], inverse-step undo/redo history, and IME isolation.
#[derive(Debug, Clone)]
pub struct EditorState {
    doc: Rope,
    selection: Selection,
    decorations: DecorationSet,
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    ime: Option<ImeComposition>,
    revision: u64,
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new("")
    }
}

impl EditorState {
    /// Creates an editor state initialized with `text`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self {
            doc: Rope::from_str(text),
            selection: Selection::default(),
            decorations: DecorationSet::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            ime: None,
            revision: 0,
        }
    }

    /// Returns a reference to the current persistent [`Rope`].
    #[must_use]
    pub const fn doc(&self) -> &Rope {
        &self.doc
    }

    /// Returns the current multi-cursor [`Selection`].
    #[must_use]
    pub const fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Returns the current mapped [`DecorationSet`].
    #[must_use]
    pub const fn decorations(&self) -> &DecorationSet {
        &self.decorations
    }

    /// Returns the active IME composition overlay, if any.
    #[must_use]
    pub const fn ime(&self) -> Option<&ImeComposition> {
        self.ime.as_ref()
    }

    /// Monotonic revision counter incremented on every document-mutating transaction.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Replaces the decoration set without mutating the document.
    #[must_use]
    pub fn with_decorations(mut self, decorations: DecorationSet) -> Self {
        self.decorations = decorations;
        self
    }

    /// Updates selection without modifying text.
    #[must_use]
    pub fn with_selection(mut self, selection: Selection) -> Self {
        self.selection = selection;
        self
    }

    /// Updates uncommitted IME preedit text without modifying the document model or history.
    #[must_use]
    pub fn set_ime_preedit(&self, preedit: &str, cursor: usize) -> Self {
        let mut next = self.clone();
        if preedit.is_empty() {
            next.ime = None;
        } else {
            next.ime = Some(ImeComposition::new(
                self.selection.primary().head(),
                preedit,
                cursor,
            ));
        }
        next
    }

    /// Commits IME text as a single atomic undoable transaction and clears the preedit overlay.
    ///
    /// # Errors
    /// Returns [`EditorError`] if cursor offsets are invalid.
    pub fn commit_ime(&self, committed: &str) -> Result<Self, EditorError> {
        let mut next = self.insert_at_cursors(committed)?;
        next.ime = None;
        Ok(next)
    }

    /// Inserts `text` at every active cursor simultaneously as one atomic [`Transaction`].
    ///
    /// # Errors
    /// Returns [`EditorError`] if any selection range is out of bounds.
    pub fn insert_at_cursors(&self, text: &str) -> Result<Self, EditorError> {
        let mut changes = Vec::with_capacity(self.selection.ranges().len());
        for range in self.selection.ranges() {
            changes.push(Change::new(range.from(), range.to(), text)?);
        }
        let cs = ChangeSet::new(self.doc.len_bytes(), changes)?;
        self.apply(Transaction::new(cs))
    }

    /// Applies `tx` immutably, returning a new [`EditorState`] with mapped selections,
    /// mapped decorations, and an inverse undo step.
    ///
    /// # Errors
    /// Returns [`EditorError`] if `tx` cannot be applied to the current document.
    pub fn apply(&self, tx: Transaction) -> Result<Self, EditorError> {
        let next_doc = tx.changes.apply(&self.doc)?;
        let next_selection = tx
            .selection
            .unwrap_or_else(|| self.selection.map(&tx.changes));
        let next_decorations = self.decorations.map(&tx.changes);

        let mut undo_stack = self.undo_stack.clone();
        let mut redo_stack = self.redo_stack.clone();
        if tx.record_history && !tx.changes.is_empty() {
            let inverse = tx.changes.invert(&self.doc)?;
            undo_stack.push(HistoryEntry {
                inverse,
                selection_before: self.selection.clone(),
            });
            if undo_stack.len() > MAX_HISTORY_STEPS {
                undo_stack.remove(0);
            }
            redo_stack.clear();
        }

        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.editor",
            revision = self.revision.saturating_add(1),
            change_count = tx.changes.changes().len(),
            "editor transaction applied"
        );

        Ok(Self {
            doc: next_doc,
            selection: next_selection,
            decorations: next_decorations,
            undo_stack,
            redo_stack,
            ime: None,
            revision: self.revision.saturating_add(1),
        })
    }

    /// Undoes the most recent transaction using its stored inverse [`ChangeSet`].
    ///
    /// # Errors
    /// Returns [`EditorError`] if the inverse change fails to apply.
    pub fn undo(&self) -> Result<Option<Self>, EditorError> {
        let Some(entry) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        let redo_inverse = entry.inverse.invert(&self.doc)?;
        let next_doc = entry.inverse.apply(&self.doc)?;
        let next_decorations = self.decorations.map(&entry.inverse);
        let mut undo_stack = self.undo_stack.clone();
        undo_stack.pop();
        let mut redo_stack = self.redo_stack.clone();
        redo_stack.push(HistoryEntry {
            inverse: redo_inverse,
            selection_before: self.selection.clone(),
        });
        Ok(Some(Self {
            doc: next_doc,
            selection: entry.selection_before,
            decorations: next_decorations,
            undo_stack,
            redo_stack,
            ime: None,
            revision: self.revision.saturating_add(1),
        }))
    }

    /// Re-applies the most recently undone transaction.
    ///
    /// # Errors
    /// Returns [`EditorError`] if the redo step fails to apply.
    pub fn redo(&self) -> Result<Option<Self>, EditorError> {
        let Some(entry) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        let undo_inverse = entry.inverse.invert(&self.doc)?;
        let next_doc = entry.inverse.apply(&self.doc)?;
        let next_decorations = self.decorations.map(&entry.inverse);
        let mut redo_stack = self.redo_stack.clone();
        redo_stack.pop();
        let mut undo_stack = self.undo_stack.clone();
        undo_stack.push(HistoryEntry {
            inverse: undo_inverse,
            selection_before: self.selection.clone(),
        });
        Ok(Some(Self {
            doc: next_doc,
            selection: entry.selection_before,
            decorations: next_decorations,
            undo_stack,
            redo_stack,
            ime: None,
            revision: self.revision.saturating_add(1),
        }))
    }
}

/// Virtualized editor line viewport backed by `apex-virtual::SizeTable` for million-line scrolling.
pub struct EditorViewport {
    heights: SizeTable,
    scroll_y: f64,
    overscan: usize,
}

impl EditorViewport {
    /// Creates a virtualized viewport for `line_count` lines with estimated `line_height`.
    ///
    /// # Errors
    /// Returns an error if `SizeTable` rejects dimensions.
    pub fn new(
        line_count: usize,
        line_height: f64,
        overscan: usize,
    ) -> Result<Self, apex::r#virtual::SizeError> {
        Ok(Self {
            heights: SizeTable::new(line_count, line_height)?,
            scroll_y: 0.0,
            overscan,
        })
    }

    /// Updates a wrapped line's measured height while anchoring the leading visible line.
    ///
    /// # Errors
    /// Returns `apex::r#virtual::SizeError` if `line` or `height` is invalid.
    pub fn measure_line(
        &mut self,
        line: usize,
        height: f64,
    ) -> Result<(), apex::r#virtual::SizeError> {
        let anchor = self.heights.anchor_at(self.scroll_y);
        self.heights.measure(line, height)?;
        if let Some(restored) = anchor.and_then(|a| self.heights.offset_for(a)) {
            self.scroll_y = restored;
        }
        Ok(())
    }

    /// Scrolls to logical offset `y`, clamped to valid content bounds.
    pub fn set_scroll_y(&mut self, y: f64, viewport_height: f64) {
        let total = self.heights.offset_of(self.heights.len()).unwrap_or(0.0);
        let max_scroll = (total - viewport_height.max(0.0)).max(0.0);
        self.scroll_y = if y.is_finite() {
            y.clamp(0.0, max_scroll)
        } else {
            0.0
        };
    }

    /// Returns the current vertical scroll offset.
    #[must_use]
    pub const fn scroll_y(&self) -> f64 {
        self.scroll_y
    }

    /// Computes the visible + overscan logical line range for `viewport_height`.
    #[must_use]
    pub fn visible_lines(&self, viewport_height: f64) -> Range<usize> {
        self.heights
            .visible_range(self.scroll_y, viewport_height, self.overscan)
    }

    /// Returns the top spacer height (gap box) above `visible.start` in logical pixels.
    #[must_use]
    pub fn top_gap(&self, visible: &Range<usize>) -> f64 {
        self.heights.offset_of(visible.start).unwrap_or(0.0)
    }
}
