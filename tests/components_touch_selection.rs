//! CPUI 触摸文本选区闭环回归测试：长按选词、双端手柄拖动不交叉、编辑菜单按
//! `editable`/`collapsed` 生成，以及取消/失效路径不残留状态。

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use apex::components::{
    Element, Role, TOUCH_LONG_PRESS_DELAY, TouchEditCommand, TouchHandle, TouchSelection, Ui,
};
use apex::core::{PhysicalSize, Point};
use apex::reactive::Reactive;
use apex::scene::Scene;
use apex::text::TextSystem;

fn ui_with_input(value: &str) -> Result<(Ui, Scene, apex::core::NodeId)> {
    let mut scene = Scene::default();
    let mut fonts = TextSystem::without_system_fonts();
    fonts.register_font_with_alias(font_test_data::CANTARELL_VF_TRIMMED.to_vec(), "sans-serif")?;
    let mut ui = Ui::with_reactive(&mut scene, fonts, Reactive::default())?;
    ui.set_view(
        &mut scene,
        Element::column([Element::text_input("search", value, |_| {})
            .key("field")
            .width(240.0)
            .height(32.0)])
        .padding(8.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(320, 96), 1.0)?;
    let id = ui.find_by_key("field").context("field node")?;
    Ok((ui, scene, id))
}

#[test]
fn long_press_selects_the_whole_word_under_the_caret() -> Result<()> {
    let (mut ui, _scene, id) = ui_with_input("alpha beta gamma")?;
    assert_eq!(ui.role(id), Some(Role::TextInput));
    // 把光标放到 "beta" 中间。
    ui.set_input_selection(id, 8, 8);

    let mut selection = TouchSelection::new();
    let start = Instant::now();
    assert!(selection.touch_begin(&ui, id, start));
    assert_eq!(selection.owner(), Some(id));
    assert!(
        !selection.is_active(),
        "long press must not fire on touch begin"
    );

    // 未到阈值前不选词。
    assert!(!selection.poll_long_press(&mut ui, start + TOUCH_LONG_PRESS_DELAY / 2));

    // 越过阈值后选中 "beta"。
    assert!(selection.poll_long_press(&mut ui, start + TOUCH_LONG_PRESS_DELAY));
    assert!(selection.is_active());
    assert_eq!(selection.selection(), (6, 10));
    assert_eq!(ui.input_selection(id), Some((6, 10)));

    // 菜单：可编辑且非空选区 => Cut / Copy / Paste / SelectAll。
    assert_eq!(
        selection.menu(),
        &[
            TouchEditCommand::Cut,
            TouchEditCommand::Copy,
            TouchEditCommand::Paste,
            TouchEditCommand::SelectAll
        ]
    );
    // 双端手柄已生成且互不相同。
    let geometry = selection.handles().context("handles")?;
    assert!(geometry.radius() > 0.0);
    assert!(geometry.start() != geometry.end());

    // 长按只触发一次。
    assert!(!selection.poll_long_press(&mut ui, start + TOUCH_LONG_PRESS_DELAY * 2));
    Ok(())
}

#[test]
fn handle_drag_moves_one_end_and_never_crosses_the_other() -> Result<()> {
    let (mut ui, _scene, id) = ui_with_input("alpha beta gamma")?;
    ui.set_input_selection(id, 6, 10);

    let mut selection = TouchSelection::new();
    let start = Instant::now();
    assert!(selection.touch_begin(&ui, id, start));
    ui.set_input_selection(id, 8, 8);
    assert!(selection.poll_long_press(&mut ui, start + TOUCH_LONG_PRESS_DELAY));
    assert_eq!(selection.selection(), (6, 10));

    let geometry = selection.handles().context("handles")?;
    // 命中终点手柄并拖动到文本末尾。
    assert!(selection.begin_handle_drag(geometry.end()));
    assert_eq!(selection.dragging(), Some(TouchHandle::End));
    let far_right = Point::new(1000.0, *geometry.end().y());
    assert!(selection.drag_to(&mut ui, far_right));
    assert_eq!(selection.selection().0, 6, "anchor must stay fixed");
    assert!(selection.selection().1 >= 7);

    // 终点拖到起点之前时必须被夹紧，两端不允许交叉或重合。
    let far_left = Point::new(0.0, *geometry.start().y());
    selection.begin_handle_drag(selection.handles().context("handles after drag")?.end());
    assert!(selection.drag_to(&mut ui, far_left));
    let (anchor, caret) = selection.selection();
    assert!(
        caret > anchor,
        "handles must not cross or coincide: {anchor}..{caret}"
    );

    assert!(selection.end_drag());
    assert_eq!(selection.dragging(), None);
    Ok(())
}

#[test]
fn menu_shrinks_for_read_only_and_collapsed_selection() {
    assert_eq!(
        TouchEditCommand::menu(true, false),
        vec![
            TouchEditCommand::Cut,
            TouchEditCommand::Copy,
            TouchEditCommand::Paste,
            TouchEditCommand::SelectAll
        ]
    );
    // 只读 + 非空：无 Cut / Paste，仅 Copy / SelectAll。
    assert_eq!(
        TouchEditCommand::menu(false, false),
        vec![TouchEditCommand::Copy, TouchEditCommand::SelectAll]
    );
    // 可编辑 + 空选区：无 Cut / Copy，保留 Paste / SelectAll。
    assert_eq!(
        TouchEditCommand::menu(true, true),
        vec![TouchEditCommand::Paste, TouchEditCommand::SelectAll]
    );
    assert_eq!(
        TouchEditCommand::menu(false, true),
        vec![TouchEditCommand::SelectAll]
    );
    assert_eq!(TouchEditCommand::SelectAll.label(), "全选");
}

#[test]
fn select_all_and_cancel_clear_state_completely() -> Result<()> {
    let (mut ui, _scene, id) = ui_with_input("alpha beta")?;
    let mut selection = TouchSelection::new();
    let start = Instant::now();
    assert!(selection.touch_begin(&ui, id, start));
    ui.set_input_selection(id, 2, 2);
    assert!(selection.poll_long_press(&mut ui, start + TOUCH_LONG_PRESS_DELAY));

    assert!(selection.execute(&mut ui, TouchEditCommand::SelectAll));
    assert_eq!(ui.input_selection(id), Some((0, 10)));

    selection.cancel();
    assert_eq!(selection.owner(), None);
    assert!(!selection.is_active());
    assert_eq!(selection.handles(), None);
    assert!(selection.menu().is_empty());
    Ok(())
}

#[test]
fn non_text_and_disabled_nodes_are_rejected() -> Result<()> {
    let mut scene = Scene::default();
    let mut fonts = TextSystem::without_system_fonts();
    fonts.register_font_with_alias(font_test_data::CANTARELL_VF_TRIMMED.to_vec(), "sans-serif")?;
    let mut ui = Ui::with_reactive(&mut scene, fonts, Reactive::default())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::button("Not text", || {}).key("btn"),
            Element::text_input("disabled", "value", |_| {})
                .key("ro")
                .disabled(true),
        ])
        .padding(8.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(320, 96), 1.0)?;
    let button = ui.find_by_key("btn").context("btn")?;
    let read_only = ui.find_by_key("ro").context("ro")?;

    let mut selection = TouchSelection::new();
    assert!(!selection.touch_begin(&ui, button, Instant::now()));
    assert_eq!(selection.owner(), None);

    // 禁用输入不可获得焦点，因此 `set_input_selection` 会拒绝提交，长按选词随之失败。
    // 这与「禁用控件不参与任何文本选择」的既有约束一致，不应被触摸路径绕过。
    let start = Instant::now();
    assert!(selection.touch_begin(&ui, read_only, start));
    assert!(
        !selection.poll_long_press(&mut ui, start + Duration::from_secs(1)),
        "disabled inputs must not accept a touch selection"
    );
    assert!(!selection.is_active());
    Ok(())
}
