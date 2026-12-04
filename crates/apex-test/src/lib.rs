//! Deterministic headless testing harness, [`SceneQuery`], [`apex_runtime::ManualClock`] driving,
//! and masked tolerance golden-image pixel comparison for Apex.

mod golden;
mod harness;
mod query;

pub use golden::{GoldenDiff, GoldenReport, compare_golden};
pub use harness::{Harness, HarnessError};
pub use query::SceneQuery;
