//! `state_matrix!` 宏与配套的 recipe 状态矩阵审计入口。
//!
//! 该宏在测试 crate 中展开为一个 `#[test]`：调用
//! [`apex::components::StateMatrixAudit::generate`]，检查每个请求控件的 recipe
//! 是否覆盖「全部交互状态 × 全部内置主题预设」的笛卡尔积。
//!
//! 它只做结构审计（recipe 单元格是否存在），不渲染、不做黄金图比对。

/// 每个控件期望的单元格数：交互状态数 × 主题预设数。
#[doc(hidden)]
pub const STATE_MATRIX_CELLS_PER_WIDGET: usize =
    apex::components::WidgetStateKind::ALL.len() * apex::components::ThemePreset::ALL.len();

/// 运行核心控件的 recipe 状态矩阵审计，供 [`crate::state_matrix!`] 使用。
#[must_use]
pub fn apex_components_state_matrix_audit() -> apex::components::StateMatrixAudit {
    apex::components::StateMatrixAudit::generate()
}

/// 声明一个「状态矩阵完整性」测试。
///
/// 展开后会在当前模块生成 `fn $fn_name()`，断言：
///
/// 1. 全局审计 `is_complete()`——没有任何控件缺状态；
/// 2. 每个列出的控件都有恰好 [`STATE_MATRIX_CELLS_PER_WIDGET`] 个单元格。
///
/// # 示例
///
/// ```ignore
/// apex_test::state_matrix!(buttons_cover_every_state, widgets: ["button", "icon_button"]);
/// ```
#[macro_export]
macro_rules! state_matrix {
    ($fn_name:ident, widgets: [$($widget:expr),+ $(,)?]) => {
        #[test]
        fn $fn_name() {
            let __audit = $crate::apex_components_state_matrix_audit();
            assert!(
                __audit.is_complete(),
                "state matrix had {} missing states",
                __audit.missing_states()
            );
            let __requested = [$($widget),+];
            for __widget in __requested {
                let __count = __audit
                    .cells()
                    .iter()
                    .filter(|__cell| __cell.widget() == __widget)
                    .count();
                assert_eq!(
                    __count,
                    $crate::STATE_MATRIX_CELLS_PER_WIDGET,
                    "widget {:?} must cover every state × theme combination",
                    __widget
                );
            }
        }
    };
}
