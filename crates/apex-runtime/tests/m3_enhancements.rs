//! M3 enhancements: multi-button / multi-click / touch input routing, Keymap custom context
//! predicates & config persistence, and AccessKit character geometry + text selection projection.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use apex_runtime::accesskit::Role as AccessRole;
use apex_runtime::{
    Accessibility, ActionId, ActionInfo, ClickTracker, Element, Key, KeyChord, KeyContext, Keymap,
    ModifiersState, PhysicalSize, Point, PointerInput, Scene, TextCommand, TouchPhase, Ui,
};
use apex_text::TextSystem;

#[test]
fn click_tracker_and_multibutton_touch_routing() -> anyhow::Result<()> {
    // 1. 双击/三击时间-距离窗口识别（500ms / 4px）。
    let mut tracker = ClickTracker::default();
    let t0 = Instant::now();
    let p = Point { x: 20.0, y: 20.0 };
    assert_eq!(tracker.register_down(p, t0), 1);
    assert_eq!(
        tracker.register_down(Point { x: 22.0, y: 21.0 }, t0 + Duration::from_millis(180)),
        2
    );
    assert_eq!(
        tracker.register_down(Point { x: 21.0, y: 22.0 }, t0 + Duration::from_millis(320)),
        3
    );
    // 超出 4px 距离容差 -> 重置为单击。
    assert_eq!(
        tracker.register_down(Point { x: 35.0, y: 20.0 }, t0 + Duration::from_millis(350)),
        1
    );
    // 超出 500ms 时间窗 -> 重置为单击。
    assert_eq!(
        tracker.register_down(Point { x: 35.0, y: 20.0 }, t0 + Duration::from_millis(950)),
        1
    );

    // 2. 右键、中键与触控事件可经同一捕获/目标/冒泡管线路由，但不误触发主按钮点击。
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let primary_clicks = Rc::new(Cell::new(0usize));
    let seen = Rc::new(RefCell::new(Vec::<PointerInput>::new()));
    ui.set_view(
        &mut scene,
        Element::button("Action", {
            let primary_clicks = Rc::clone(&primary_clicks);
            move || primary_clicks.set(primary_clicks.get() + 1)
        })
        .on_pointer({
            let seen = Rc::clone(&seen);
            move |ev| seen.borrow_mut().push(ev.input())
        }),
    )?;
    ui.sync(
        &mut scene,
        PhysicalSize {
            width: 160,
            height: 60,
        },
        1.0,
    )?;

    let hit = Point { x: 10.0, y: 10.0 };
    ui.pointer_input(PointerInput::SecondaryDown, Some(hit))?;
    ui.pointer_input(PointerInput::SecondaryUp, Some(hit))?;
    ui.pointer_input(PointerInput::MiddleDown, Some(hit))?;
    ui.pointer_input(PointerInput::MiddleUp, Some(hit))?;
    ui.pointer_input(
        PointerInput::Touch {
            id: 7,
            phase: TouchPhase::Started,
        },
        Some(hit),
    )?;
    ui.pointer_input(
        PointerInput::Touch {
            id: 7,
            phase: TouchPhase::Ended,
        },
        Some(hit),
    )?;

    assert_eq!(primary_clicks.get(), 0);
    assert_eq!(seen.borrow().len(), 6);
    assert!(matches!(
        seen.borrow()[4],
        PointerInput::Touch {
            id: 7,
            phase: TouchPhase::Started
        }
    ));
    Ok(())
}

#[test]
fn keymap_custom_context_predicates_and_config_roundtrip() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, Element::text("Doc"))?;
    ui.sync(
        &mut scene,
        PhysicalSize {
            width: 120,
            height: 40,
        },
        1.0,
    )?;

    let mut keymap = Keymap::default();
    let preview_mode = Rc::new(Cell::new(false));
    let fired = Rc::new(Cell::new(0usize));
    let action_id = ActionId("markdown.toggle_preview");

    keymap.register(
        ActionInfo {
            id: action_id,
            title: "Toggle Preview",
            description: "Switch Markdown preview",
            category: "Markdown",
        },
        {
            let fired = Rc::clone(&fired);
            move |_| fired.set(fired.get() + 1)
        },
    )?;

    keymap.register_predicate("markdown.preview", {
        let preview_mode = Rc::clone(&preview_mode);
        move |_ui| preview_mode.get()
    });
    keymap.bind(
        KeyContext::Custom("markdown.preview"),
        [KeyChord::new(
            Key::Character("p".into()),
            ModifiersState::CONTROL,
        )],
        action_id,
    )?;

    // 序列化为配置文件并重新加载到全新 Keymap。
    let saved = keymap.save_config();
    assert!(saved.contains("custom:markdown.preview"));
    assert!(saved.contains("markdown.toggle_preview"));

    let mut reloaded = Keymap::default();
    reloaded.register(
        ActionInfo {
            id: action_id,
            title: "Toggle Preview",
            description: "Switch Markdown preview",
            category: "Markdown",
        },
        {
            let fired = Rc::clone(&fired);
            move |_| fired.set(fired.get() + 1)
        },
    )?;
    reloaded.register_predicate("markdown.preview", {
        let preview_mode = Rc::clone(&preview_mode);
        move |_ui| preview_mode.get()
    });
    let count = reloaded.load_config(&saved)?;
    assert_eq!(count, 1);

    let chord = KeyChord::new(Key::Character("p".into()), ModifiersState::CONTROL);
    // 谓词返回 false 时不匹配；返回 true 时匹配并执行动作。
    assert_eq!(reloaded.lookup(std::slice::from_ref(&chord), &ui), None);
    preview_mode.set(true);
    assert_eq!(
        reloaded.lookup(std::slice::from_ref(&chord), &ui),
        Some(action_id)
    );
    assert!(reloaded.invoke(action_id, &mut ui));
    assert_eq!(fired.get(), 1);
    Ok(())
}

#[test]
fn accessibility_exposes_real_character_geometry_and_text_selection() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, Element::text_input("Query", "Apex", |_| {}))?;
    let size = PhysicalSize {
        width: 240,
        height: 80,
    };
    ui.sync(&mut scene, size, 1.5)?;
    let input_id = ui.view().context("input node")?;
    assert!(ui.focus(Some(input_id)));
    // 选中索引 1..3 的子串 "pe"
    assert!(ui.edit_text(TextCommand::Start(false)));
    assert!(ui.edit_text(TextCommand::Next(false)));
    assert!(ui.edit_text(TextCommand::Next(true)));
    assert!(ui.edit_text(TextCommand::Next(true)));
    ui.sync(&mut scene, size, 1.5)?;

    let mut bridge = Accessibility::default();
    let tree = bridge.update(&ui, "Apex", 1.5).context("initial a11y")?;
    let (run_id, run_node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == AccessRole::TextRun)
        .context("text run node")?;
    let (_, input_node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == AccessRole::TextInput)
        .context("text input node")?;

    let positions = run_node
        .character_positions()
        .context("expected character_positions")?;
    let widths = run_node
        .character_widths()
        .context("expected character_widths")?;
    assert_eq!(positions.len(), 4);
    assert_eq!(widths.len(), 4);
    assert!(widths.iter().all(|&w| w > 0.0));
    assert!(positions.windows(2).all(|pair| pair[1] > pair[0]));

    let selection = input_node
        .text_selection()
        .context("expected accesskit text_selection on TextInput")?;
    assert_eq!(selection.anchor.node, *run_id);
    assert_eq!(selection.focus.node, *run_id);
    assert_eq!(selection.anchor.character_index, 1);
    assert_eq!(selection.focus.character_index, 3);
    Ok(())
}
