//! Jalium DataGrid 实际编辑接线回归测试：进入/提交/拒绝/取消/放弃五种路径，
//! 以及「取消绝不触碰模型」和「拒绝后模型保持原值且可重试」。

use apex::components::{
    CellDelegate, CellEditSession, CellRoleStyle, DataGridModel, EditError, EditState, KeyedRow,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    id: u32,
    name: String,
    /// 只允许 1..=99 的数值列，用于验证提交被拒绝。
    qty: u32,
}

impl KeyedRow<u32> for Row {
    fn row_key(&self) -> u32 {
        self.id
    }
}

/// 把第 0 列映射到 `name`、第 1 列映射到 `qty`，并对 qty 施加范围校验。
struct Delegate;

impl CellDelegate<Row> for Delegate {
    fn paint_role(&self, _row: &Row, _column: usize) -> Option<CellRoleStyle> {
        None
    }

    fn size_hint(&self, _row: &Row, _column: usize) -> [f32; 2] {
        [80.0, 24.0]
    }

    fn create_editor(&self, row: &Row, column: usize) -> String {
        match column {
            0 => row.name.clone(),
            _ => row.qty.to_string(),
        }
    }

    fn set_editor_data(&self, row: &Row, column: usize, editor_buffer: &mut String) {
        *editor_buffer = self.create_editor(row, column);
    }

    fn set_model_data(&self, row: &mut Row, column: usize, editor_buffer: &str) -> bool {
        match column {
            0 => {
                if editor_buffer.trim().is_empty() {
                    return false;
                }
                row.name = editor_buffer.to_owned();
                true
            }
            _ => match editor_buffer.trim().parse::<u32>() {
                Ok(value) if (1..=99).contains(&value) => {
                    row.qty = value;
                    true
                }
                _ => false,
            },
        }
    }
}

fn model() -> DataGridModel<u32, Row> {
    DataGridModel::new(vec![
        Row {
            id: 1,
            name: "alpha".into(),
            qty: 10,
        },
        Row {
            id: 2,
            name: "beta".into(),
            qty: 20,
        },
    ])
}

#[test]
fn begin_loads_the_current_value_without_touching_the_model() {
    let grid = model();
    let mut session = CellEditSession::new();
    assert_eq!(session.state(), EditState::Idle);
    assert_eq!(session.target(), None);

    session
        .begin(&grid, &Delegate, 0, 0)
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(session.state(), EditState::Editing);
    assert_eq!(session.target(), Some((0, 0)));
    assert_eq!(session.buffer(), "alpha");
    assert_eq!(session.original(), "alpha");
    assert_eq!(session.commit_attempts(), 0);
    // 进入编辑不写模型。
    assert_eq!(grid.rows()[0].name, "alpha");
}

#[test]
fn commit_writes_the_buffer_and_returns_to_idle() {
    let mut grid = model();
    let mut session = CellEditSession::new();
    session
        .begin(&grid, &Delegate, 0, 0)
        .unwrap_or_else(|_| unreachable!());
    assert!(session.edit("renamed"));
    assert!(session.buffer() == "renamed");
    assert_eq!(
        session.commit(&mut grid, &Delegate),
        Ok(true),
        "valid edit must commit"
    );
    assert_eq!(grid.rows()[0].name, "renamed");
    assert_eq!(session.state(), EditState::Idle);
    assert_eq!(session.target(), None);
    assert_eq!(session.commit_attempts(), 1);
}

#[test]
fn rejected_commit_keeps_the_model_and_allows_a_retry() {
    let mut grid = model();
    let mut session = CellEditSession::new();
    session
        .begin(&grid, &Delegate, 0, 1)
        .unwrap_or_else(|_| unreachable!());
    // 越界数值应被拒绝。
    assert!(session.edit("500"));
    assert_eq!(
        session.commit(&mut grid, &Delegate),
        Ok(false),
        "out-of-range value must be rejected"
    );
    // 模型保持原值，会话仍在编辑态。
    assert_eq!(grid.rows()[0].qty, 10);
    assert_eq!(session.state(), EditState::Rejected);
    assert!(session.is_editing());
    assert_eq!(session.buffer(), "500", "buffer is preserved for retry");

    // 修正后可再次提交成功。
    assert!(session.edit("42"));
    assert_eq!(
        session.state(),
        EditState::Editing,
        "editing clears Rejected"
    );
    assert_eq!(session.commit(&mut grid, &Delegate), Ok(true));
    assert_eq!(grid.rows()[0].qty, 42);
    assert_eq!(session.commit_attempts(), 2);
    assert_eq!(session.state(), EditState::Idle);
}

#[test]
fn cancel_discards_the_buffer_and_never_touches_the_model() {
    let grid = model();
    let mut session = CellEditSession::new();
    session
        .begin(&grid, &Delegate, 0, 0)
        .unwrap_or_else(|_| unreachable!());
    assert!(session.edit("would-be-discarded"));
    assert!(session.cancel());

    assert_eq!(grid.rows()[0].name, "alpha", "cancel must not write model");
    assert_eq!(session.state(), EditState::Idle);
    assert_eq!(session.buffer(), "", "buffer cleared");
    assert_eq!(session.cancel_count(), 1);
    // 已回空闲，再次取消无效。
    assert!(!session.cancel());
}

#[test]
fn switching_cells_ends_the_previous_session_and_abandon_stops_editing() {
    let mut grid = model();
    let mut session = CellEditSession::new();
    session
        .begin(&grid, &Delegate, 0, 0)
        .unwrap_or_else(|_| unreachable!());
    assert!(session.edit("pending"));
    // 直接切到另一单元格：旧会话被替换，未提交的改动不写模型。
    session
        .begin(&grid, &Delegate, 1, 1)
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(grid.rows()[0].name, "alpha");
    assert_eq!(session.target(), Some((1, 1)));
    assert_eq!(session.buffer(), "20");

    // 目标行消失时用 abandon 结束，不回写也不恢复原值。
    assert!(session.abandon());
    assert_eq!(session.state(), EditState::Idle);
    assert_eq!(session.buffer(), "");
    assert!(!session.abandon());

    // 越界行被拒绝，且不改变当前状态。
    assert_eq!(
        session.begin(&grid, &Delegate, 99, 0),
        Err(EditError::RowOutOfRange { row: 99, rows: 2 })
    );
    // 空闲时提交/取消都是 NotEditing / false。
    assert_eq!(
        session.commit(&mut grid, &Delegate),
        Err(EditError::NotEditing)
    );
    assert!(!session.cancel());
}

#[test]
fn empty_text_is_rejected_by_the_delegate_and_keeps_previous_value() {
    let mut grid = model();
    let mut session = CellEditSession::new();
    session
        .begin(&grid, &Delegate, 1, 0)
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(session.buffer(), "beta");
    assert!(session.edit("   "));
    assert_eq!(session.commit(&mut grid, &Delegate), Ok(false));
    assert_eq!(grid.rows()[1].name, "beta");
    assert_eq!(session.state(), EditState::Rejected);
}
