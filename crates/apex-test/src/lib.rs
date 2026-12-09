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

/// Declarative structural audit of core widget recipes (`GAP-ANALYSIS-V2 §10.8`).
///
/// Checks recipe cells for all interactive states and built-in theme presets of each supplied
/// widget. This does not render or compare golden images.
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
                    $crate::STATE_MATRIX_CELLS_PER_WIDGET,
                    "widget {:?} must cover every state × theme combination",
                    widget
                );
            }
        }
    };
}

#[doc(hidden)]
pub const STATE_MATRIX_CELLS_PER_WIDGET: usize =
    apex_components::WidgetStateKind::ALL.len() * apex_components::ThemePreset::ALL.len();

/// Runs the core widget recipe matrix audit (used by [`state_matrix!`]).
#[must_use]
pub fn apex_components_state_matrix_audit() -> apex_components::StateMatrixAudit {
    apex_components::StateMatrixAudit::generate()
}
