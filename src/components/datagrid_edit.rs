//! Jalium.UI DataGrid 实际编辑接线：单元格编辑会话状态机。
//!
//! 上游 DataGrid 的编辑不是「把字符串写回模型」这么一步，而是一个有明确状态的生命周期：
//!
//! 1. `BeginningEdit` 可被取消；
//! 2. 编辑器中持有独立于模型的缓冲，模型在提交前保持不变；
//! 3. `CellEditEnding` 决定是提交还是取消；
//! 4. 提交被 `set_model_data` 拒绝（校验失败）时，模型保持原值，编辑器留在编辑态；
//! 5. `Esc` 取消必须把缓冲丢弃且**不触碰模型**；
//! 6. 行被删除、排序后目标行消失、或进入其它单元格编辑时，旧会话必须正确结束。
//!
//! 本模块把这套生命周期显式化。它复用既有的 [`CellDelegate`]（`create_editor` /
//! `set_editor_data` / `set_model_data`），因此不引入第二套编辑协议。

use crate::components::datagrid::{CellDelegate, DataGridModel, KeyedRow};
use std::hash::Hash;

/// 编辑会话的当前状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditState {
    /// 未在编辑。
    Idle,
    /// 正在编辑 `(row, column)`，缓冲尚未提交。
    Editing,
    /// 提交被模型拒绝（通常是校验失败），仍处于编辑态且可继续修改。
    Rejected,
}

/// 编辑会话被拒绝进入的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// 行号超出当前行数。
    RowOutOfRange {
        /// 请求的行号。
        row: usize,
        /// 当前行数。
        rows: usize,
    },
    /// 当前没有正在进行的编辑，无法提交或取消。
    NotEditing,
    /// 目标行列处没有可编辑内容（delegate 返回空缓冲且模型不接受）。
    NothingToEdit,
}

/// 一次编辑会话的完整状态。
///
/// 会话只持有 `(row, column)` 与编辑缓冲，**不持有模型的可变借用**，因此可以在
/// 提交/取消之间安全地查询模型与 delegate。
#[derive(Debug, Clone)]
pub struct CellEditSession {
    state: EditState,
    row: usize,
    column: usize,
    buffer: String,
    /// 进入编辑时的原始缓冲，用于 `Esc` 精确回退到进入前的编辑态文本。
    original: String,
    commit_attempts: u32,
    cancel_count: u32,
}

impl Default for CellEditSession {
    fn default() -> Self {
        Self::new()
    }
}

impl CellEditSession {
    /// 创建空闲会话。
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: EditState::Idle,
            row: 0,
            column: 0,
            buffer: String::new(),
            original: String::new(),
            commit_attempts: 0,
            cancel_count: 0,
        }
    }

    /// 当前状态。
    #[must_use]
    pub const fn state(&self) -> EditState {
        self.state
    }

    /// 是否处于编辑态（含被拒绝后的继续编辑）。
    #[must_use]
    pub const fn is_editing(&self) -> bool {
        matches!(self.state, EditState::Editing | EditState::Rejected)
    }

    /// 正在编辑的 `(row, column)`；空闲时为 `None`。
    #[must_use]
    pub const fn target(&self) -> Option<(usize, usize)> {
        if self.is_editing() {
            Some((self.row, self.column))
        } else {
            None
        }
    }

    /// 当前编辑缓冲。
    #[must_use]
    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    /// 进入编辑时捕获的原始缓冲。
    #[must_use]
    pub fn original(&self) -> &str {
        &self.original
    }

    /// 累计提交尝试次数（含被拒绝的）。
    #[must_use]
    pub const fn commit_attempts(&self) -> u32 {
        self.commit_attempts
    }

    /// 累计取消次数。
    #[must_use]
    pub const fn cancel_count(&self) -> u32 {
        self.cancel_count
    }

    /// 进入单元格编辑。
    ///
    /// 若已在编辑其它单元格，先结束旧会话（等价于 DataGrid 在切换单元格时结束当前编辑）。
    /// 缓冲由 delegate 的 `create_editor` 与 `set_editor_data` 共同确定，模型此阶段不变。
    ///
    /// # Errors
    /// 行号越界时返回 [`EditError::RowOutOfRange`]。
    pub fn begin<K, R, D>(
        &mut self,
        model: &DataGridModel<K, R>,
        delegate: &D,
        row: usize,
        column: usize,
    ) -> Result<(), EditError>
    where
        K: Eq + Hash + Copy,
        R: KeyedRow<K>,
        D: CellDelegate<R>,
    {
        let rows = model.rows().len();
        if row >= rows {
            return Err(EditError::RowOutOfRange { row, rows });
        }
        let Some(target) = model.rows().get(row) else {
            return Err(EditError::RowOutOfRange { row, rows });
        };
        let mut buffer = delegate.create_editor(target, column);
        delegate.set_editor_data(target, column, &mut buffer);
        self.state = EditState::Editing;
        self.row = row;
        self.column = column;
        self.original.clone_from(&buffer);
        self.buffer = buffer;
        Ok(())
    }

    /// 编辑缓冲变更（键入）。仅在编辑态有效。
    ///
    /// 返回是否被接受。
    pub fn edit(&mut self, text: impl Into<String>) -> bool {
        if !self.is_editing() {
            return false;
        }
        self.buffer = text.into();
        // 用户修改后离开 Rejected 状态，等待再次提交。
        if self.state == EditState::Rejected {
            self.state = EditState::Editing;
        }
        true
    }

    /// 提交会话，把缓冲写回模型。
    ///
    /// 提交成功（`set_model_data` 返回 `true`）时会话回到空闲；被拒绝时模型保持不变，
    /// 会话进入 [`EditState::Rejected`] 以便用户修正后重试。
    ///
    /// # Errors
    /// 当前不在编辑态时返回 [`EditError::NotEditing`]。
    pub fn commit<K, R, D>(
        &mut self,
        model: &mut DataGridModel<K, R>,
        delegate: &D,
    ) -> Result<bool, EditError>
    where
        K: Eq + Hash + Copy,
        R: KeyedRow<K>,
        D: CellDelegate<R>,
    {
        if !self.is_editing() {
            return Err(EditError::NotEditing);
        }
        self.commit_attempts = self.commit_attempts.wrapping_add(1);
        let (row, column) = (self.row, self.column);
        let accepted = model
            .rows_mut()
            .get_mut(row)
            .is_some_and(|target| delegate.set_model_data(target, column, &self.buffer));
        if accepted {
            self.reset();
            Ok(true)
        } else {
            // 模型未被修改；保留缓冲与编辑态，便于用户修正后再次提交。
            self.state = EditState::Rejected;
            Ok(false)
        }
    }

    /// 取消编辑：丢弃缓冲，**不触碰模型**，并把缓冲恢复为进入编辑时的原始值。
    ///
    /// 返回是否确实取消了一个进行中的会话。
    pub fn cancel(&mut self) -> bool {
        if !self.is_editing() {
            return false;
        }
        self.cancel_count = self.cancel_count.wrapping_add(1);
        self.buffer.clone_from(&self.original);
        self.reset();
        true
    }

    /// 目标行已消失（被删除/过滤/排序后不在此位置）时强制结束会话。
    ///
    /// 与 [`Self::cancel`] 不同，不把缓冲回退到原始值，因为它已无意义。
    pub fn abandon(&mut self) -> bool {
        if !self.is_editing() {
            return false;
        }
        self.reset();
        true
    }

    fn reset(&mut self) {
        self.state = EditState::Idle;
        self.row = 0;
        self.column = 0;
        self.buffer.clear();
        self.original.clear();
    }
}

/// DataGrid 键盘交互按键（Jalium DataGrid 行为契约：F2 进入/提交编辑、Esc 取消、表头排序循环）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataGridKey {
    /// F2：非编辑态进入编辑；编辑态提交当前缓冲。
    F2,
    /// Enter：编辑态提交当前缓冲。
    Enter,
    /// Escape：编辑态取消并丢弃缓冲。
    Escape,
    /// 点击或激活第 `column` 列表头：推进升序 → 降序 → 不排序循环。
    SortColumn(usize),
}

/// 解析后的 DataGrid 键盘动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataGridKeyAction {
    /// 对当前焦点单元格开始编辑。
    BeginEdit,
    /// 提交当前编辑缓冲。
    CommitEdit,
    /// 取消当前编辑且不触碰模型。
    CancelEdit,
    /// 请求对指定列推进表头排序三态循环（由 [`crate::components::TableState::click_header`] 执行）。
    CycleSort(usize),
    /// 当前状态下该按键无动作。
    Ignored,
}

/// 根据当前是否处于编辑态解析 DataGrid 按键语义。
///
/// 该函数为纯函数，不持有模型借用；宿主可据此驱动 [`CellEditSession`] 与表头排序循环。
#[must_use]
pub const fn resolve_datagrid_key(key: DataGridKey, editing: bool) -> DataGridKeyAction {
    match (key, editing) {
        (DataGridKey::F2, false) => DataGridKeyAction::BeginEdit,
        (DataGridKey::F2 | DataGridKey::Enter, true) => DataGridKeyAction::CommitEdit,
        (DataGridKey::Escape, true) => DataGridKeyAction::CancelEdit,
        (DataGridKey::SortColumn(column), false) => DataGridKeyAction::CycleSort(column),
        _ => DataGridKeyAction::Ignored,
    }
}
