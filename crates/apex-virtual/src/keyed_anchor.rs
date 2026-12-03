//! Stable business-key scroll anchor preservation across source reorderings and mutations.

use std::collections::HashMap;
use std::hash::Hash;

use crate::size_table::{Anchor, SizeTable};

/// A viewport scroll anchor bound to a stable business key `K` instead of a volatile row index.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyedAnchor<K> {
    key: K,
    within: f64,
    fallback_index: usize,
}

impl<K> KeyedAnchor<K> {
    /// Captures the leading visible item key and intra-row pixel offset at `scroll_offset`.
    #[must_use]
    pub fn capture(sizes: &SizeTable, keys: &[K], scroll_offset: f64) -> Option<Self>
    where
        K: Clone,
    {
        let anchor = sizes.anchor_at(scroll_offset)?;
        let key = keys.get(anchor.index)?.clone();
        Some(Self {
            key,
            within: anchor.within,
            fallback_index: anchor.index,
        })
    }

    /// Returns the anchored stable business key.
    #[must_use]
    pub const fn key(&self) -> &K {
        &self.key
    }

    /// Returns the intra-row offset in logical pixels.
    #[must_use]
    pub const fn within(&self) -> f64 {
        self.within
    }

    /// Resolves the new scroll offset after `new_keys` has been reordered, inserted into, or deleted from.
    ///
    /// If the anchored key still exists in `new_keys`, returns its exact new offset plus `within`;
    /// otherwise clamps to the nearest valid index from `fallback_index`.
    #[must_use]
    pub fn resolve_offset(&self, new_sizes: &SizeTable, new_keys: &[K]) -> Option<f64>
    where
        K: Eq + Hash,
    {
        if new_keys.is_empty() || new_sizes.is_empty() {
            return Some(0.0);
        }
        let target_index = new_keys
            .iter()
            .position(|candidate| candidate == &self.key)
            .unwrap_or_else(|| self.fallback_index.min(new_keys.len() - 1));
        new_sizes.offset_for(Anchor {
            index: target_index,
            within: self.within,
        })
    }

    /// Rebuilds a [`SizeTable`] for `new_keys` by carrying over previously measured heights keyed by `K`.
    ///
    /// New keys not seen in `old_keys` receive `default_estimate`.
    #[must_use]
    pub fn remap_sizes(
        old_sizes: &SizeTable,
        old_keys: &[K],
        new_keys: &[K],
        default_estimate: f64,
    ) -> Option<SizeTable>
    where
        K: Eq + Hash,
    {
        let mut by_key: HashMap<&K, f64> = HashMap::with_capacity(old_keys.len());
        for (idx, key) in old_keys.iter().enumerate() {
            if let (Some(start), Some(end)) =
                (old_sizes.offset_of(idx), old_sizes.offset_of(idx + 1))
            {
                by_key.insert(key, (end - start).max(1.0 / 256.0));
            }
        }
        let mut next = SizeTable::new(new_keys.len(), default_estimate).ok()?;
        for (idx, key) in new_keys.iter().enumerate() {
            if let Some(&measured) = by_key.get(key) {
                let _ = next.measure(idx, measured);
            }
        }
        Some(next)
    }
}
