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

/// Declarative widget × state × theme golden matrix verification macro (`GAP-ANALYSIS-V2 §10.8`).
///
/// Generates an audit verifying that every supplied widget covers all 7 interactive states across
/// Light, Dark, and Contrast themes with zero missing states and non-empty rendered surfaces.
#[macro_export]
macro_rules! state_matrix {
    ($fn_name:ident, widgets: [$($widget:expr),+ $(,)?]) => {
        #[test]
        fn $fn_name() {
            let audit = $crate::apex_components_state_matrix_audit();
            assert!(audit.is_complete(), "state matrix had {} missing states", audit.missing_states());
            let requested = [$($widget),+];
            for widget in requested {
                let count = audit
                    .cells()
                    .iter()
                    .filter(|cell| cell.widget() == widget)
                    .count();
                assert_eq!(
                    count,
                    21,
                    "widget {:?} must cover 7 states × 3 themes = 21 cells",
                    widget
                );
            }
        }
    };
}

/// Runs the core 20 × 7 × 3 = 420 state matrix audit (used by [`state_matrix!`]).
#[must_use]
pub fn apex_components_state_matrix_audit() -> apex_components::StateMatrixAudit {
    apex_components::StateMatrixAudit::generate()
}
