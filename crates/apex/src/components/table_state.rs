//! Viva 0.6.12 `base/table.go` 对标：表格的统一选择源与表头排序循环。
//!
//! 上游把四种输入统一到**同一个可观察选择源**（`table.go:125` 的 `Selection`）：
//!
//! - 指针点击（Primary / Shift+Primary）；
//! - 键盘（方向键 / Primary+A / Control+Space）；
//! - 复选框（`table_check.go:11`，与行点击写同一 choice）；
//! - 辅助技术（`table_paint.go:108` 的 header Role/Sort 状态）。
//!
//! 四者共享同一 `anchor`/`focus`/`caret` 三元组与一个单调递增的 `changed epoch`，
//! 因此任何一侧的改动都能被另一侧立即观察到，而不是各存一份互不同步的状态。
//!
//! 排序遵循 `table.go:226` 的升 → 降 → 无 三态循环，并在排序后按业务键保持选择。

use std::collections::HashSet;
use std::hash::Hash;

use crate::components::datagrid::KeyedRow;

/// 表头排序的三态，对应 Viva 的升序 → 降序 → 不排序循环。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum HeaderSort {
    /// 未排序。
    #[default]
    None,
    /// 升序。
    Ascending,
    /// 降序。
    Descending,
}

impl HeaderSort {
    /// 按 Viva 的循环顺序推进：`None → Ascending → Descending → None`。
    #[must_use]
    pub const fn cycle(self) -> Self {
        match self {
            Self::None => Self::Ascending,
            Self::Ascending => Self::Descending,
            Self::Descending => Self::None,
        }
    }

    /// 辅助技术应播报的排序角色名，与 `table_paint.go:108` 的 header 语义一致。
    #[must_use]
    pub const fn accessible_state(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Ascending => "ascending",
            Self::Descending => "descending",
        }
    }
}

/// 触发选择变化的具体输入路径。四种路径写入同一个选择源，仅记录来源便于诊断。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionSource {
    /// 指针点击。
    Pointer,
    /// 键盘导航（方向键、Primary+A、Control+Space）。
    Keyboard,
    /// 复选框点击。
    Checkbox,
    /// 辅助技术动作。
    AssistiveTechnology,
}

/// 统一选择源的三元组与变更纪元。
///
/// `anchor` 是 Shift 扩展的固定端，`focus` 是当前活动行，`caret` 是键盘光标位置。
/// 三者都以**业务键**表达，因此排序/过滤/删除后仍然指向同一逻辑行。
#[derive(Debug, Clone)]
pub struct TableSelection<K> {
    anchor: Option<K>,
    focus: Option<K>,
    caret: Option<K>,
    selected: HashSet<K>,
    epoch: u64,
    last_source: Option<SelectionSource>,
}

impl<K: Eq + Hash + Copy> Default for TableSelection<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash + Copy> TableSelection<K> {
    /// 创建空选择源。
    #[must_use]
    pub fn new() -> Self {
        Self {
            anchor: None,
            focus: None,
            caret: None,
            selected: HashSet::new(),
            epoch: 0,
            last_source: None,
        }
    }

    /// 累计变更纪元。每次选择源发生实质变化都会递增，供 UI 与 AT 订阅。
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// 最近一次改变选择的输入路径。
    #[must_use]
    pub const fn last_source(&self) -> Option<SelectionSource> {
        self.last_source
    }

    /// Shift 扩展的固定端点。
    #[must_use]
    pub const fn anchor(&self) -> Option<K> {
        self.anchor
    }

    /// 当前活动行。
    #[must_use]
    pub const fn focus(&self) -> Option<K> {
        self.focus
    }

    /// 键盘光标位置。
    #[must_use]
    pub const fn caret(&self) -> Option<K> {
        self.caret
    }

    /// 已选业务键集合。
    #[must_use]
    pub const fn selected(&self) -> &HashSet<K> {
        &self.selected
    }

    /// 指定业务键是否被选中。
    #[must_use]
    pub fn is_selected(&self, key: K) -> bool {
        self.selected.contains(&key)
    }

    /// 单选替换：清空其他选择并把 anchor/focus/caret 全部指向 `key`。
    ///
    /// 返回是否发生变化。
    pub fn select_only(&mut self, key: K, source: SelectionSource) -> bool {
        let changed = self.selected.len() != 1 || !self.selected.contains(&key);
        self.selected.clear();
        self.selected.insert(key);
        self.anchor = Some(key);
        self.focus = Some(key);
        self.caret = Some(key);
        if changed {
            self.bump(source);
        }
        changed
    }

    /// Shift 范围扩展：从既有 anchor 到 `key` 的显示顺序区间全部选中。
    ///
    /// `order` 是当前显示顺序的业务键序列，因此排序变化后区间语义仍然正确。
    /// 没有既有 anchor 时退化为单选。
    pub fn extend_to(&mut self, key: K, order: &[K], source: SelectionSource) -> bool {
        let Some(anchor) = self.anchor else {
            return self.select_only(key, source);
        };
        let Some(anchor_index) = order.iter().position(|candidate| *candidate == anchor) else {
            return self.select_only(key, source);
        };
        let Some(key_index) = order.iter().position(|candidate| *candidate == key) else {
            return self.select_only(key, source);
        };
        let (start, end) = if anchor_index <= key_index {
            (anchor_index, key_index)
        } else {
            (key_index, anchor_index)
        };
        let next: HashSet<K> = order[start..=end].iter().copied().collect();
        let changed = next != self.selected;
        self.selected = next;
        self.focus = Some(key);
        self.caret = Some(key);
        if changed {
            self.bump(source);
        }
        changed
    }

    /// 切换单个业务键的选中状态（复选框与 Control+Space 共用）。
    ///
    /// 返回是否发生变化。
    pub fn toggle(&mut self, key: K, source: SelectionSource) -> bool {
        let changed = if self.selected.contains(&key) {
            self.selected.remove(&key);
            true
        } else {
            self.selected.insert(key);
            true
        };
        if changed {
            self.anchor = Some(key);
            self.focus = Some(key);
            self.caret = Some(key);
            self.bump(source);
        }
        changed
    }

    /// 全选 `order` 中的全部业务键（Primary+A / Control+Space 的整表形式）。
    pub fn select_all(&mut self, order: &[K], source: SelectionSource) -> bool {
        let next: HashSet<K> = order.iter().copied().collect();
        if next == self.selected {
            return false;
        }
        self.selected = next;
        if self.focus.is_none() {
            self.focus = order.first().copied();
            self.caret = self.focus;
            self.anchor = self.focus;
        }
        self.bump(source);
        true
    }

    /// 键盘移动光标到 `order` 中相对当前位置的 `delta` 偏移处，并按 `extend` 决定是否扩展选择。
    ///
    /// 返回是否发生了变化；光标已到边界时返回 `false`。
    pub fn move_caret(&mut self, order: &[K], delta: isize, extend: bool) -> bool {
        if order.is_empty() {
            return false;
        }
        let current = self
            .caret
            .and_then(|key| order.iter().position(|candidate| *candidate == key))
            .unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, order.len() as isize - 1) as usize;
        let key = order[next];
        if self.caret == Some(key) && self.focus == Some(key) {
            return false;
        }
        if extend {
            self.extend_to(key, order, SelectionSource::Keyboard)
        } else {
            self.select_only(key, SelectionSource::Keyboard)
        }
    }

    /// 行被删除或过滤掉时裁剪选择源，使其不残留已不存在的业务键。
    ///
    /// 返回是否发生了变化。
    pub fn prune(&mut self, order: &[K]) -> bool {
        let live: HashSet<K> = order.iter().copied().collect();
        let before = self.selected.len();
        self.selected.retain(|key| live.contains(key));
        let mut changed = self.selected.len() != before;
        for slot in [&mut self.anchor, &mut self.focus, &mut self.caret] {
            if let Some(key) = *slot
                && !live.contains(&key)
            {
                *slot = None;
                changed = true;
            }
        }
        if changed {
            self.bump(SelectionSource::AssistiveTechnology);
        }
        changed
    }

    fn bump(&mut self, source: SelectionSource) {
        self.epoch = self.epoch.wrapping_add(1);
        self.last_source = Some(source);
    }
}

/// 表头排序状态：记录当前排序列与三态方向，并在切换时清除其它列的排序标记。
#[derive(Debug, Clone)]
pub struct TableSortState {
    column: Option<usize>,
    direction: HeaderSort,
}

impl Default for TableSortState {
    fn default() -> Self {
        Self::new()
    }
}

impl TableSortState {
    /// 创建未排序状态。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            column: None,
            direction: HeaderSort::None,
        }
    }

    /// 当前排序列。
    #[must_use]
    pub const fn column(&self) -> Option<usize> {
        self.column
    }

    /// 当前排序方向。
    #[must_use]
    pub const fn direction(&self) -> HeaderSort {
        self.direction
    }

    /// 点击表头 `column`，按 Viva 的顺序推进三态。
    ///
    /// 点击**另一列**时从 `Ascending` 重新开始并清除原列标记；再次点击同一列时按
    /// `Ascending → Descending → None` 循环，回到 `None` 时该列不再有排序标记。
    ///
    /// 返回新的 `(列, 方向)`，`None` 表示当前无排序。
    pub fn click_header(&mut self, column: usize) -> (Option<usize>, HeaderSort) {
        let next = if self.column == Some(column) {
            self.direction.cycle()
        } else {
            HeaderSort::Ascending
        };
        if next == HeaderSort::None {
            self.column = None;
            self.direction = HeaderSort::None;
        } else {
            self.column = Some(column);
            self.direction = next;
        }
        (self.column, self.direction)
    }

    /// 清除排序。
    pub fn clear(&mut self) {
        self.column = None;
        self.direction = HeaderSort::None;
    }
}

/// 把统一选择源与排序状态组合成一张表的完整可观察状态。
///
/// 排序只改变显示顺序，选择以业务键保存，因此排序后选中行不变。
#[derive(Debug, Clone)]
pub struct TableState<K, R> {
    rows: Vec<R>,
    selection: TableSelection<K>,
    sort: TableSortState,
    compare: Option<fn(&R, &R) -> std::cmp::Ordering>,
}

impl<K, R> TableState<K, R>
where
    K: Eq + Hash + Copy + Ord,
    R: KeyedRow<K>,
{
    /// 用初始行创建表状态。
    #[must_use]
    pub fn new(rows: Vec<R>) -> Self {
        Self {
            rows,
            selection: TableSelection::new(),
            sort: TableSortState::new(),
            compare: None,
        }
    }

    /// 当前行的显示顺序对应的业务键序列，供选择源做区间与位移计算。
    #[must_use]
    pub fn order(&self) -> Vec<K> {
        self.rows.iter().map(|row| row.row_key()).collect()
    }

    /// 统一选择源。
    #[must_use]
    pub const fn selection(&self) -> &TableSelection<K> {
        &self.selection
    }

    /// 可变选择源，供四种输入路径写入。
    pub fn selection_mut(&mut self) -> &mut TableSelection<K> {
        &mut self.selection
    }

    /// 排序状态。
    #[must_use]
    pub const fn sort(&self) -> &TableSortState {
        &self.sort
    }

    /// 注册按列比较函数，供 `click_header` 后实际重排行序。
    pub fn set_comparator(&mut self, compare: fn(&R, &R) -> std::cmp::Ordering) {
        self.compare = Some(compare);
    }

    /// 点击表头：推进三态、重排行序，并按业务键保持与裁剪选择。
    ///
    /// 返回新的 `(排序列, 方向)`。
    pub fn click_header(&mut self, column: usize) -> (Option<usize>, HeaderSort) {
        let result = self.sort.click_header(column);
        if let Some(compare) = self.compare {
            match self.sort.direction() {
                HeaderSort::None => {}
                HeaderSort::Ascending => self.rows.sort_by(compare),
                HeaderSort::Descending => {
                    self.rows.sort_by(|a, b| compare(b, a));
                }
            }
        }
        // 排序只改变顺序；选择以业务键保存，因此无需重映射，只需裁剪已不存在的键。
        let order = self.order();
        self.selection.prune(&order);
        result
    }

    /// 移除指定业务键的行，并同步裁剪选择源。
    pub fn remove_row(&mut self, key: K) -> bool {
        let before = self.rows.len();
        self.rows.retain(|row| row.row_key() != key);
        let removed = self.rows.len() != before;
        if removed {
            let order = self.order();
            self.selection.prune(&order);
        }
        removed
    }

    /// 当前行数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// 是否无行。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// 按显示顺序读取行。
    #[must_use]
    pub fn rows(&self) -> &[R] {
        &self.rows
    }
}
