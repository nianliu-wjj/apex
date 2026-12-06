//! Deterministic headless testing harness, [`SceneQuery`], [`apex_runtime::ManualClock`] driving,
//! masked tolerance golden-image pixel comparison, [`FuzzDriver`], [`LeakGuard`], and [`BenchGate`].

mod fuzz;
mod golden;
mod harness;
mod query;
mod style_lint;

pub use fuzz::{
    BenchGate, BenchGateReport, FuzzDriver, FuzzReport, LeakGuard, LeakToken, RefreshTier,
};
pub use golden::{GoldenDiff, GoldenReport, compare_golden};
pub use harness::{Harness, HarnessError};
pub use query::SceneQuery;
pub use style_lint::{StyleDeclAudit, TokenLintReport, TokenStyleLinter, UiSimulator};
