//! Deterministic headless testing harness, [`SceneQuery`], [`apex_runtime::ManualClock`] driving,
//! masked tolerance golden-image pixel comparison, [`FuzzDriver`], [`LeakGuard`], and [`BenchGate`].

mod alloc_guard;
mod coverage;
mod fuzz;
mod golden;
mod harness;
mod query;
pub mod state_matrix;
mod style_lint;

pub use alloc_guard::{AllocSample, SteadyFrameAllocBudget};
pub use coverage::{
    BehaviorSpec, ComponentSpec, CoverageAuditReport, FeatureSpec, behavior_coverage_report,
    component_coverage_report, feature_coverage_report,
};
pub use fuzz::{
    BenchGate, BenchGateReport, FuzzDriver, FuzzReport, LeakGuard, LeakToken, RefreshTier,
};
pub use golden::{GoldenDiff, GoldenFingerprint, GoldenReport, compare_golden};
pub use harness::{Harness, HarnessError};
pub use query::SceneQuery;
pub use state_matrix::{STATE_MATRIX_CELLS_PER_WIDGET, apex_components_state_matrix_audit};
pub use style_lint::{StyleDeclAudit, TokenLintReport, TokenStyleLinter, UiSimulator};
