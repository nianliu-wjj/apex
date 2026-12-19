//! GPU texture residency byte-budget cache with LRU eviction and frame-fence deferred deletion.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use apex_base::scene::Bitmap;

use crate::render::GpuError;

/// Default GPU texture residency budget (64 MiB).
pub const DEFAULT_TEXTURE_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

/// Telemetry counters describing GPU texture cache occupancy and frame-fenced retirement.
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct TextureResidencyStats {
    resident_bytes: u64,
    budget_bytes: u64,
    resident_count: usize,
    hits: u64,
    misses: u64,
    evictions: u64,
    deferred_count: usize,
}

struct ResidentSlot<V> {
    value: V,
    bytes: u64,
    last_used_frame: u64,
    active_this_frame: bool,
}

struct DeferredDrop<V> {
    retire_after_frame: u64,
    _resource: V,
}

/// Byte-budgeted LRU residency cache with frame-fence deferred resource destruction.
///
/// Textures used in the active frame are never evicted mid-frame. When total resident bytes exceed
/// `budget_bytes`, the least-recently-used inactive textures are moved into a deferred-delete
/// queue and only dropped once [`Self::retire_completed`] observes that their last referencing
/// GPU frame fence has completed.
pub struct ResidencyCache<V> {
    budget_bytes: u64,
    slots: HashMap<Bitmap, ResidentSlot<V>>,
    deferred: Vec<DeferredDrop<V>>,
    resident_bytes: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl<V> ResidencyCache<V> {
    /// Creates an empty residency cache enforcing `budget_bytes`.
    #[must_use]
    pub fn new(budget_bytes: u64) -> Self {
        Self {
            budget_bytes,
            slots: HashMap::new(),
            deferred: Vec::new(),
            resident_bytes: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    /// Marks the start of frame `frame_seq`, clearing per-frame active pins.
    pub fn begin_frame(&mut self, _frame_seq: u64) {
        for slot in self.slots.values_mut() {
            slot.active_this_frame = false;
        }
    }

    /// Ensures `bitmap` is resident for `frame_seq`, creating it via `create` on cache miss.
    ///
    /// Returns `(was_hit, uploaded_bytes)`.
    ///
    /// # Errors
    /// Propagates any [`GpuError`] returned by `create`.
    pub fn ensure(
        &mut self,
        bitmap: &Bitmap,
        frame_seq: u64,
        create: impl FnOnce() -> Result<V, GpuError>,
    ) -> Result<(bool, u64), GpuError> {
        match self.slots.entry(bitmap.clone()) {
            Entry::Occupied(mut entry) => {
                let slot = entry.get_mut();
                slot.active_this_frame = true;
                slot.last_used_frame = frame_seq;
                self.hits = self.hits.saturating_add(1);
                Ok((true, 0))
            }
            Entry::Vacant(entry) => {
                let value = create()?;
                let bytes = bitmap.bytes().len() as u64;
                entry.insert(ResidentSlot {
                    value,
                    bytes,
                    last_used_frame: frame_seq,
                    active_this_frame: true,
                });
                self.resident_bytes = self.resident_bytes.saturating_add(bytes);
                self.misses = self.misses.saturating_add(1);
                #[cfg(feature = "logging")]
                apex_base::log::debug!(
                    target: "apex.render",
                    bytes = bytes,
                    resident_bytes = self.resident_bytes,
                    budget_bytes = self.budget_bytes,
                    "uploaded new resident GPU texture"
                );
                Ok((false, bytes))
            }
        }
    }

    /// Completes frame `frame_seq`, evicting least-recently-used inactive textures into the
    /// deferred-delete queue until `resident_bytes <= budget_bytes`.
    pub fn end_frame(&mut self, _frame_seq: u64) {
        while self.resident_bytes > self.budget_bytes {
            // 仅驱逐本帧未引用的最久未用纹理，防止当前绘制命令引用失效句柄。
            let victim = self
                .slots
                .iter()
                .filter(|(_, slot)| !slot.active_this_frame)
                .min_by_key(|(_, slot)| slot.last_used_frame)
                .map(|(key, _)| key.clone());
            let Some(victim_key) = victim else {
                break;
            };
            if let Some(removed) = self.slots.remove(&victim_key) {
                self.resident_bytes = self.resident_bytes.saturating_sub(removed.bytes);
                self.evictions = self.evictions.saturating_add(1);
                self.deferred.push(DeferredDrop {
                    retire_after_frame: removed.last_used_frame,
                    _resource: removed.value,
                });
                #[cfg(feature = "logging")]
                apex_base::log::debug!(
                    target: "apex.render",
                    evicted_bytes = removed.bytes,
                    retire_after_frame = removed.last_used_frame,
                    resident_bytes = self.resident_bytes,
                    "evicted inactive GPU texture into deferred delete queue"
                );
            }
        }
    }

    pub(super) fn evict_completed_matching(
        &mut self,
        through_frame: u64,
        limit: usize,
        matches: impl Fn(&V) -> bool,
    ) {
        let mut candidates: Vec<_> = self
            .slots
            .iter()
            .filter(|(_, slot)| slot.last_used_frame <= through_frame && matches(&slot.value))
            .map(|(key, slot)| (slot.last_used_frame, key.clone()))
            .collect();
        candidates.sort_unstable_by_key(|(frame, _)| *frame);
        for (_, key) in candidates.into_iter().take(limit) {
            if let Some(slot) = self.slots.remove(&key) {
                self.resident_bytes = self.resident_bytes.saturating_sub(slot.bytes);
                self.evictions = self.evictions.saturating_add(1);
            }
        }
    }

    /// Drops deferred resources whose referencing GPU frame fence `<= completed_frame`.
    pub fn retire_completed(&mut self, completed_frame: u64) {
        self.deferred
            .retain(|item| item.retire_after_frame > completed_frame);
    }

    /// Looks up an active resident resource by bitmap key.
    #[must_use]
    pub fn get(&self, bitmap: &Bitmap) -> Option<&V> {
        self.slots.get(bitmap).map(|slot| &slot.value)
    }

    /// Clears all active and deferred resources (for example after GPU device loss).
    pub fn clear(&mut self) {
        self.slots.clear();
        self.deferred.clear();
        self.resident_bytes = 0;
    }

    /// Returns current occupancy, hit/miss, eviction, and deferred-queue counters.
    #[must_use]
    pub fn stats(&self) -> TextureResidencyStats {
        TextureResidencyStats {
            resident_bytes: self.resident_bytes,
            budget_bytes: self.budget_bytes,
            resident_count: self.slots.len(),
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            deferred_count: self.deferred.len(),
        }
    }
}

#[cfg(test)]
#[path = "residency_tests.rs"]
mod tests;
