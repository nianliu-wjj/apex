//! Pure-safe (`#![forbid(unsafe_code)]`) ABI-versioned, state-preserving HotSwap coordinator
//! with atomic rollback on incompatible ABI or state restoration failure.

use apex::components::Element;
use apex_macros::{AllArgsConstructor, Getter};
use thiserror::Error;

/// Versioned ABI & state-schema contract verified before swapping a live module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Getter, AllArgsConstructor)]
pub struct HotSwapAbi {
    major: u32,
    minor: u32,
    schema_hash: u64,
}

impl HotSwapAbi {
    /// Returns `true` when `self` (candidate module) is binary/schema compatible with `expected`:
    /// exact `major` and `schema_hash`, and `minor >= expected.minor`.
    #[must_use]
    pub const fn is_compatible_with(self, expected: Self) -> bool {
        self.major == expected.major
            && self.schema_hash == expected.schema_hash
            && self.minor >= expected.minor
    }
}

/// Errors raised during ABI verification or atomic hot-swap execution.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum HotSwapError {
    /// Candidate module ABI or state schema does not match the coordinator's active contract.
    #[error("hot-swap ABI mismatch: expected {expected:?}, got {actual:?}")]
    AbiMismatch {
        /// Expected host ABI contract.
        expected: HotSwapAbi,
        /// Candidate module ABI contract.
        actual: HotSwapAbi,
    },
    /// Candidate module failed to decode or migrate live state; active module was preserved untouched.
    #[error("hot-swap state restoration failed (rolled back): {0}")]
    StateDecodeFailed(String),
}

/// Trait implemented by hot-swappable UI modules participating in safe state-preserving reload.
pub trait HotSwapModule {
    /// Human-readable module identifier or build tag.
    fn id(&self) -> &str;

    /// Declared ABI and state schema contract.
    fn abi(&self) -> HotSwapAbi;

    /// Serializes live module state prior to hot-swap handoff.
    fn capture_state(&self) -> Vec<u8>;

    /// Restores serialized state into the newly constructed replacement module.
    ///
    /// # Errors
    /// Returning `Err` aborts the swap and rolls back cleanly to the previous live module.
    fn restore_state(&mut self, bytes: &[u8]) -> Result<(), String>;

    /// Projects the module's current retained [`Element`] tree.
    fn render_view(&self) -> Element;
}

/// Immutable audit record emitted after each swap attempt.
#[derive(Debug, Clone, PartialEq, Eq, Getter, AllArgsConstructor)]
pub struct HotSwapRecord {
    generation: u64,
    module_id: String,
    abi: HotSwapAbi,
    rolled_back: bool,
}

/// Zero-`unsafe` atomic hot-swap coordinator managing live module replacement, ABI verification,
/// state migration, and instantaneous rollback.
pub struct HotSwapCoordinator {
    expected_abi: HotSwapAbi,
    active: Box<dyn HotSwapModule>,
    generation: u64,
    history: Vec<HotSwapRecord>,
}

impl HotSwapCoordinator {
    /// Initializes a hot-swap coordinator with `expected_abi` and an `initial` active module.
    ///
    /// # Errors
    /// Returns [`HotSwapError::AbiMismatch`] if `initial.abi()` violates `expected_abi`.
    pub fn new(
        expected_abi: HotSwapAbi,
        initial: Box<dyn HotSwapModule>,
    ) -> Result<Self, HotSwapError> {
        let actual = initial.abi();
        if !actual.is_compatible_with(expected_abi) {
            return Err(HotSwapError::AbiMismatch {
                expected: expected_abi,
                actual,
            });
        }
        let rec = HotSwapRecord::with_all(1, initial.id().to_owned(), actual, false);
        Ok(Self {
            expected_abi,
            active: initial,
            generation: 1,
            history: vec![rec],
        })
    }

    /// Atomically swaps in `next`, transferring live serialized state from the active module.
    ///
    /// If ABI validation or `restore_state` fails, the active module remains completely untouched
    /// and a rollback audit entry is recorded.
    ///
    /// # Errors
    /// Returns [`HotSwapError::AbiMismatch`] or [`HotSwapError::StateDecodeFailed`].
    pub fn swap(
        &mut self,
        mut next: Box<dyn HotSwapModule>,
    ) -> Result<HotSwapRecord, HotSwapError> {
        let actual = next.abi();
        if !actual.is_compatible_with(self.expected_abi) {
            #[cfg(feature = "logging")]
            apex::log::warn!(
                target: "apex::runtime::hotswap",
                candidate = next.id(),
                "rejected hot-swap candidate due to incompatible ABI"
            );
            return Err(HotSwapError::AbiMismatch {
                expected: self.expected_abi,
                actual,
            });
        }

        // 先捕获现网模块状态快照；新模块恢复失败时原模块毫发无损，实现原子回滚。
        let snapshot = self.active.capture_state();
        if let Err(reason) = next.restore_state(&snapshot) {
            let rolled =
                HotSwapRecord::with_all(self.generation, next.id().to_owned(), actual, true);
            self.history.push(rolled);
            #[cfg(feature = "logging")]
            apex::log::warn!(
                target: "apex::runtime::hotswap",
                candidate = next.id(),
                reason = reason.as_str(),
                "hot-swap restore failed; atomically rolled back to live module"
            );
            return Err(HotSwapError::StateDecodeFailed(reason));
        }

        self.generation = self.generation.saturating_add(1);
        self.active = next;
        let rec =
            HotSwapRecord::with_all(self.generation, self.active.id().to_owned(), actual, false);
        self.history.push(rec.clone());
        #[cfg(feature = "logging")]
        apex::log::info!(
            target: "apex::runtime::hotswap",
            generation = self.generation,
            module_id = self.active.id(),
            "completed state-preserving hot-swap"
        );
        Ok(rec)
    }

    /// Monotonic active hot-swap generation (`1` initially).
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Identifier of the currently live module.
    #[must_use]
    pub fn active_id(&self) -> &str {
        self.active.id()
    }

    /// Captures the live module's serialized state snapshot.
    #[must_use]
    pub fn active_state_snapshot(&self) -> Vec<u8> {
        self.active.capture_state()
    }

    /// Projects the currently live module's [`Element`] view.
    pub fn render_active(&self) -> Element {
        self.active.render_view()
    }

    /// Full immutable audit trail of swaps and rollbacks.
    #[must_use]
    pub fn history(&self) -> &[HotSwapRecord] {
        &self.history
    }
}
