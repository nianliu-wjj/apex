//! Document-coordinate decorations (syntax tokens, diagnostics, search highlights) mapped across edits.

use crate::editor::changeset::{ChangeSet, MapAssoc};

/// Visual/semantic category of a document decoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationKind {
    /// Syntax highlighting span.
    Syntax,
    /// Compiler or linter error squiggle.
    DiagnosticError,
    /// Compiler or linter warning highlight.
    DiagnosticWarning,
    /// Search match highlight.
    SearchMatch,
    /// Active inline comment or bookmark marker.
    Annotation,
}

/// Non-intrusive metadata range attached to document coordinates without mutating document text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoration {
    start: usize,
    end: usize,
    kind: DecorationKind,
    tag: String,
}

impl Decoration {
    /// Creates a decoration over byte range `[start..end)`.
    #[must_use]
    pub fn new(start: usize, end: usize, kind: DecorationKind, tag: impl Into<String>) -> Self {
        let lo = start.min(end);
        let hi = start.max(end);
        Self {
            start: lo,
            end: hi,
            kind,
            tag: tag.into(),
        }
    }

    /// Start byte offset.
    #[must_use]
    pub const fn start(&self) -> usize {
        self.start
    }

    /// End byte offset.
    #[must_use]
    pub const fn end(&self) -> usize {
        self.end
    }

    /// Decoration category.
    #[must_use]
    pub const fn kind(&self) -> DecorationKind {
        self.kind
    }

    /// Optional semantic tag or CSS-like token class.
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.tag
    }
}

/// Sorted collection of [`Decoration`] spans that maps cleanly through any [`ChangeSet`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DecorationSet {
    items: Vec<Decoration>,
}

impl DecorationSet {
    /// Builds a sorted [`DecorationSet`] from unsorted decorations.
    #[must_use]
    pub fn from_items(mut items: Vec<Decoration>) -> Self {
        items.sort_by_key(|d| (d.start, d.end));
        Self { items }
    }

    /// Returns all decorations in start-offset order.
    #[must_use]
    pub fn items(&self) -> &[Decoration] {
        &self.items
    }

    /// Returns decorations intersecting byte range `[range_start..range_end)`.
    #[must_use]
    pub fn query_range(&self, range_start: usize, range_end: usize) -> Vec<&Decoration> {
        self.items
            .iter()
            .filter(|d| d.end > range_start && d.start < range_end)
            .collect()
    }

    /// Maps every decoration's offsets through `changes`, dropping ranges collapsed to zero width.
    #[must_use]
    pub fn map(&self, changes: &ChangeSet) -> Self {
        let mut mapped = Vec::with_capacity(self.items.len());
        for item in &self.items {
            let new_start = changes.map_pos(item.start, MapAssoc::After);
            let new_end = changes.map_pos(item.end, MapAssoc::Before);
            if new_end > new_start {
                mapped.push(Decoration {
                    start: new_start,
                    end: new_end,
                    kind: item.kind,
                    tag: item.tag.clone(),
                });
            }
        }
        Self::from_items(mapped)
    }
}
