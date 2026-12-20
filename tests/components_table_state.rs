//! Viva 0.6.12 `base/table.go` 契约回归测试：四条输入路径写入同一选择源并共享
//! anchor/focus/caret 与变更纪元；表头排序按升→降→无三态循环；排序后按业务键保持选择。

use std::cmp::Ordering;

use apex::components::{
    HeaderSort, KeyedRow, SelectionSource, TableSelection, TableSortState, TableState,
};

/// 带业务键的测试行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    id: u32,
    label: &'static str,
}

impl KeyedRow<u32> for Row {
    fn row_key(&self) -> u32 {
        self.id
    }
}

fn rows() -> Vec<Row> {
    vec![
        Row {
            id: 3,
            label: "gamma",
        },
        Row {
            id: 1,
            label: "alpha",
        },
        Row {
            id: 2,
            label: "beta",
        },
    ]
}

fn by_key(a: &Row, b: &Row) -> Ordering {
    a.id.cmp(&b.id)
}

#[test]
fn four_input_paths_write_the_same_selection_source_with_one_epoch() {
    let order = [3_u32, 1, 2];
    let mut selection = TableSelection::new();
    assert_eq!(selection.epoch(), 0);
    assert_eq!(selection.last_source(), None);

    // 1. 指针点击：单选并同步 anchor/focus/caret。
    assert!(selection.select_only(1, SelectionSource::Pointer));
    assert_eq!(selection.epoch(), 1);
    assert_eq!(selection.last_source(), Some(SelectionSource::Pointer));
    assert_eq!(selection.anchor(), Some(1));
    assert_eq!(selection.focus(), Some(1));
    assert_eq!(selection.caret(), Some(1));

    // 2. Shift+指针：从既有 anchor 扩展，anchor 保持不变。
    assert!(selection.extend_to(2, &order, SelectionSource::Pointer));
    assert_eq!(selection.anchor(), Some(1), "anchor must stay fixed");
    assert_eq!(selection.focus(), Some(2));
    assert!(selection.is_selected(1) && selection.is_selected(2));
    assert!(!selection.is_selected(3));

    // 3. 复选框：切换单个键，与行点击写同一集合并推进同一 epoch。
    let epoch_before = selection.epoch();
    assert!(selection.toggle(3, SelectionSource::Checkbox));
    assert_eq!(selection.epoch(), epoch_before + 1);
    assert_eq!(selection.last_source(), Some(SelectionSource::Checkbox));
    assert!(selection.is_selected(3));
    assert!(selection.toggle(3, SelectionSource::Checkbox));
    assert!(!selection.is_selected(3));

    // 4. 键盘：方向键移动光标。上一步 toggle(3) 已把 caret 放在 3，
    //    order = [3, 1, 2]，因此下移一格到 1；非扩展模式下退化为单选。
    assert!(selection.move_caret(&order, 1, false));
    assert_eq!(selection.last_source(), Some(SelectionSource::Keyboard));
    assert_eq!(selection.caret(), Some(1));
    assert!(selection.is_selected(1) && !selection.is_selected(2));

    // 5. 辅助技术触发 prune：当前只选中 1，裁剪后仍为 {1}，因此无变化、不推进纪元。
    let epoch_before = selection.epoch();
    assert!(
        !selection.prune(&[1]),
        "already-pruned selection is unchanged"
    );
    assert_eq!(selection.epoch(), epoch_before);

    // 真正移除存活行时才推进纪元，并清空已不存在的业务键。
    assert!(selection.prune(&[2, 3]));
    assert_eq!(selection.epoch(), epoch_before + 1);
    assert_eq!(
        selection.last_source(),
        Some(SelectionSource::AssistiveTechnology)
    );
    assert!(!selection.is_selected(1));
    assert_eq!(selection.focus(), None);
}

#[test]
fn keyboard_navigation_clamps_at_boundaries_and_supports_extension() {
    let order = [3_u32, 1, 2];
    let mut selection = TableSelection::new();
    selection.select_only(3, SelectionSource::Pointer);

    // 上移越界：光标停在首行，不产生变化。
    assert!(!selection.move_caret(&order, -1, false));
    assert_eq!(selection.caret(), Some(3));

    // 连续下移并在末行停止。
    assert!(selection.move_caret(&order, 1, false));
    assert_eq!(selection.caret(), Some(1));
    assert!(selection.move_caret(&order, 1, false));
    assert_eq!(selection.caret(), Some(2));
    assert!(!selection.move_caret(&order, 1, false));
    assert_eq!(selection.caret(), Some(2));

    // 扩展模式从 anchor 拉到光标。
    selection.select_only(3, SelectionSource::Pointer);
    assert!(selection.move_caret(&order, 2, true));
    assert_eq!(selection.anchor(), Some(3));
    assert_eq!(selection.caret(), Some(2));
    assert_eq!(selection.selected().len(), 3);
}

#[test]
fn header_sort_cycles_ascending_descending_none_and_resets_on_column_change() {
    let mut sort = TableSortState::new();
    assert_eq!(sort.column(), None);
    assert_eq!(sort.direction(), HeaderSort::None);

    // 首次点击列 1 → 升序。
    assert_eq!(sort.click_header(1), (Some(1), HeaderSort::Ascending));
    // 再次点击同一列 → 降序。
    assert_eq!(sort.click_header(1), (Some(1), HeaderSort::Descending));
    // 第三次 → 取消排序，列标记清除。
    assert_eq!(sort.click_header(1), (None, HeaderSort::None));

    // 切到另一列时从升序重新开始。
    assert_eq!(sort.click_header(0), (Some(0), HeaderSort::Ascending));
    assert_eq!(sort.click_header(2), (Some(2), HeaderSort::Ascending));
    assert_eq!(sort.column(), Some(2));

    // 辅助技术播报状态。
    assert_eq!(HeaderSort::Ascending.accessible_state(), "ascending");
    assert_eq!(HeaderSort::Descending.accessible_state(), "descending");
    assert_eq!(HeaderSort::None.accessible_state(), "none");

    sort.clear();
    assert_eq!(sort.column(), None);
}

#[test]
fn sorting_reorders_rows_but_keeps_selection_by_business_key() {
    let mut table = TableState::new(rows());
    table.set_comparator(by_key);

    // 选择业务键 1 与 2。
    let order = table.order();
    table
        .selection_mut()
        .select_only(1, SelectionSource::Pointer);
    table
        .selection_mut()
        .extend_to(2, &order, SelectionSource::Pointer);
    assert!(table.selection().is_selected(1) && table.selection().is_selected(2));

    // 升序：键序应为 1,2,3，选择保持不变。
    assert_eq!(table.click_header(0), (Some(0), HeaderSort::Ascending));
    assert_eq!(
        table.rows().iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert!(table.selection().is_selected(1) && table.selection().is_selected(2));

    // 降序：键序反转，选择仍按业务键指向同一逻辑行。
    assert_eq!(table.click_header(0), (Some(0), HeaderSort::Descending));
    assert_eq!(
        table.rows().iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![3, 2, 1]
    );
    assert!(table.selection().is_selected(1) && table.selection().is_selected(2));

    // 取消排序：行序保持上一次的排列，选择依旧不变。
    assert_eq!(table.click_header(0), (None, HeaderSort::None));
    assert!(table.selection().is_selected(1) && table.selection().is_selected(2));
}

#[test]
fn removing_a_row_prunes_it_from_selection_and_epoch_advances() {
    let mut table = TableState::new(rows());
    table.set_comparator(by_key);
    table
        .selection_mut()
        .select_only(1, SelectionSource::Pointer);
    let epoch_before = table.selection().epoch();

    assert!(table.remove_row(1));
    assert!(!table.selection().is_selected(1));
    assert_eq!(table.selection().focus(), None);
    assert!(table.selection().epoch() > epoch_before);
    assert_eq!(table.len(), 2);

    // 删除不存在的键不产生变化。
    assert!(!table.remove_row(99));
}
