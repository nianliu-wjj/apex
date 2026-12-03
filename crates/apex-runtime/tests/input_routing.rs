//! Propagation, pointer capture, and nested modal focus acceptance.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use anyhow::Context;
use apex_runtime::{
    Color, Element, HeadlessWindow, NodeId, PhysicalSize, Point, PointerEvent, PointerInput,
    Reactive, TextCommand, Ui, ViewHost, view,
};

const SIZE: PhysicalSize = PhysicalSize {
    width: 360,
    height: 300,
};
const DOWN: PointerInput = PointerInput::Down { extend: false };

type Log = Rc<RefCell<Vec<(&'static str, NodeId, NodeId, PointerInput, Option<Point>)>>>;

fn trace(log: &Log, phase: &'static str) -> impl Fn(&mut PointerEvent) + 'static {
    let log = Rc::clone(log);
    move |event| {
        log.borrow_mut().push((
            phase,
            event.target(),
            event.current_target(),
            event.input(),
            event.position(),
        ))
    }
}

fn center(ui: &Ui, id: NodeId) -> anyhow::Result<Point> {
    let [left, top, right, bottom] = ui.bounds(id).context("mounted geometry")?.edges();
    Ok(Point {
        x: f64::from((left + right) / 2.0),
        y: f64::from((top + bottom) / 2.0),
    })
}

#[test]
fn capture_routes_outside_motion_and_release_without_activating() -> anyhow::Result<()> {
    let calls = Rc::new(Cell::new(0));
    let log = Log::default();
    let mut host = ViewHost::new(Reactive::default(), {
        let (log, calls) = (Rc::clone(&log), Rc::clone(&calls));
        move || {
            view! {
                Column(on_capture: trace(&log, "outer cap"), on_bubble: trace(&log, "outer bub")) {
                    Column(on_capture: trace(&log, "inner cap"), on_bubble: trace(&log, "inner bub")) {
                        Button(on_click: { let calls = Rc::clone(&calls); move || calls.set(calls.get() + 1) }, on_pointer: trace(&log, "target")) { "Press" }
                    }
                }
            }
        }
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("UI")?;
    let outer = ui.view().context("outer")?;
    let &[inner] = ui.children(outer).context("outer children")? else {
        anyhow::bail!("Expected one inner group")
    };
    let &[button] = ui.children(inner).context("inner children")? else {
        anyhow::bail!("Expected one button")
    };
    let point = Some(center(ui, button)?);
    let phases = [
        ("outer cap", outer),
        ("inner cap", inner),
        ("target", button),
        ("inner bub", inner),
        ("outer bub", outer),
    ];
    for (input, position) in [
        (DOWN, point),
        (PointerInput::Move, None),
        (PointerInput::Up, None),
    ] {
        assert!(ui.pointer_input(input, position)?);
        assert_eq!(
            &*log.borrow(),
            &phases.map(|(phase, current)| (phase, button, current, input, position))
        );
        log.borrow_mut().clear();
    }
    assert_eq!(ui.focused(), Some(button));
    assert_eq!(calls.get(), 0);
    assert!(!ui.pointer_input(PointerInput::Move, None)?);
    ui.pointer_input(DOWN, point)?;
    ui.pointer_input(PointerInput::Cancel, None)?;
    assert!(
        log.borrow()
            .iter()
            .any(|entry| entry.0 == "target" && entry.3 == PointerInput::Cancel)
    );
    ui.pointer_input(PointerInput::Up, point)?;
    assert_eq!(calls.get(), 0);
    ui.pointer_input(DOWN, point)?;
    ui.pointer_input(PointerInput::Up, point)?;
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn stopping_propagation_and_blocking_defaults_are_independent() -> anyhow::Result<()> {
    let clicks = Rc::new(Cell::new(0));
    let prevented = Rc::new(Cell::new(true));
    let target_calls = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(Reactive::default(), {
        let (clicks, prevented, target_calls) = (
            Rc::clone(&clicks),
            Rc::clone(&prevented),
            Rc::clone(&target_calls),
        );
        move || {
            let (clicks, prevented, target_calls) = (
                Rc::clone(&clicks),
                Rc::clone(&prevented),
                Rc::clone(&target_calls),
            );
            Element::column([
                Element::button("button", move || clicks.set(clicks.get() + 1))
                    .on_pointer(move |_| target_calls.set(target_calls.get() + 1)),
            ])
            .on_capture(move |event| {
                if prevented.get() && event.input() == DOWN {
                    event.prevent_default()
                }
                if !prevented.get() {
                    event.stop_propagation()
                }
            })
        }
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.0))?;
    let ui = host.ui_mut().context("UI")?;
    let root = ui.view().context("view")?;
    let [button] = ui.children(root).context("children")? else {
        anyhow::bail!("Expected one button")
    };
    let button = *button;
    let point = Some(center(ui, button)?);
    ui.pointer_input(DOWN, point)?;
    ui.pointer_input(PointerInput::Up, point)?;
    assert_eq!(target_calls.get(), 2);
    assert_eq!(ui.focused(), None);
    assert_eq!(clicks.get(), 0);
    prevented.set(false);
    ui.pointer_input(DOWN, point)?;
    ui.pointer_input(PointerInput::Up, point)?;
    assert_eq!(target_calls.get(), 2);
    assert_eq!(ui.focused(), Some(button));
    assert_eq!(clicks.get(), 1);
    Ok(())
}

#[test]
fn nested_traps_restore_focus_on_pop_and_unmount() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let modal = graph.signal(true);
    let leakage = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(graph, {
        let (modal, leakage) = (modal.clone(), Rc::clone(&leakage));
        move || {
            let outside = Rc::clone(&leakage);
            view! {
                Column(on_capture: move |_| outside.set(outside.get() + 1)) {
                    Button(key: "opener", on_click: || {}) { "Open" }
                    if modal.get() {
                        Column(key: "modal") {
                            TextInput(value: "初期", on_change: |_| {}) { "Name" }
                            Column { Button(on_click: || {}) { "Nested" } }
                        }
                    }
                }
            }
        }
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("UI")?;
    let root = ui.view().context("view")?;
    let &[opener, dialog] = ui.children(root).context("root children")? else {
        anyhow::bail!("Expected opener and dialog")
    };
    let &[name, nested] = ui.children(dialog).context("dialog children")? else {
        anyhow::bail!("Expected name and nested group")
    };
    let &[control] = ui.children(nested).context("nested children")? else {
        anyhow::bail!("Expected nested control")
    };
    assert!(ui.focus(Some(opener)));
    assert!(ui.push_focus_trap(dialog));
    assert_eq!(ui.focused(), Some(name));
    assert!(!ui.focus(Some(opener)));
    assert!(!ui.activate(opener));
    assert_eq!(ui.hit_test(center(ui, opener)?), None);
    assert!(!ui.pointer_input(DOWN, Some(center(ui, opener)?))?);
    assert_eq!(ui.focused(), Some(name));
    ui.pointer_input(DOWN, Some(center(ui, name)?))?;
    assert_eq!(leakage.get(), 0);
    assert!(ui.focus_next(true));
    assert_eq!(ui.focused(), Some(control));
    assert!(ui.focus_next(false));
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "入力",
        cursor: Some((0, 0))
    }));
    assert!(ui.window_focus(false));
    assert_eq!(ui.focused(), Some(name));
    assert!(!ui.accepts_text());
    assert!(!ui.is_composing());
    assert_eq!(ui.input_value(name), Some("初期"));
    assert!(ui.window_focus(true));
    assert!(ui.accepts_text());
    assert!(ui.push_focus_trap(nested));
    assert_eq!(ui.focused(), Some(control));
    assert!(!ui.focus_next(false));
    assert!(ui.pop_focus_trap());
    assert_eq!(ui.focused(), Some(name));
    assert!(ui.push_focus_trap(nested));
    modal.set(false);
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui().context("retained UI")?;
    assert_eq!(ui.focus_trap(), None);
    assert_eq!(ui.focused(), Some(opener));
    assert_eq!(ui.children(dialog), None);
    Ok(())
}

#[test]
fn file_drag_uses_clipped_topmost_path_and_explicit_window_targets() -> anyhow::Result<()> {
    use std::path::{Path, PathBuf};

    use apex_runtime::FileDrag;

    let log = Rc::new(RefCell::new(Vec::new()));
    let mut host = ViewHost::new(Reactive::default(), {
        let log = Rc::clone(&log);
        move || {
            let trace = |name| {
                let log = Rc::clone(&log);
                move |event: FileDrag<'_>| {
                    let (operation, path) = match event {
                        FileDrag::Hovered(path) => ("hover", Some(path.to_owned())),
                        FileDrag::Dropped(path) => ("drop", Some(path.to_owned())),
                        FileDrag::Left => ("left", None),
                        _ => return,
                    };
                    log.borrow_mut().push((name, operation, path));
                }
            };
            Element::stack([
                Element::text("Back").on_file_drag(trace("back")),
                Element::column([Element::text("Top")
                    .on_file_drag(trace("disabled"))
                    .disabled(true)])
                .on_file_drag(trace("modal")),
            ])
            .on_file_drag(trace("window"))
        }
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("UI")?;
    let root = ui.view().context("view")?;
    let &[_, modal] = ui.children(root).context("root children")? else {
        anyhow::bail!("Expected two overlapping surfaces")
    };
    let &[disabled] = ui.children(modal).context("modal children")? else {
        anyhow::bail!("Expected disabled leaf")
    };
    let path = Path::new("../Opaque path.txt");
    let over_top = Some(center(ui, disabled)?);
    let outside = Some(Point { x: -1.0, y: 0.0 });
    assert!(ui.file_drag(FileDrag::Hovered(path), over_top));
    assert!(ui.file_drag(FileDrag::Hovered(path), None));
    assert!(ui.file_drag(FileDrag::Dropped(path), None));
    assert!(!ui.file_drag(FileDrag::Left, None));
    assert!(ui.push_focus_trap(modal));
    assert!(!ui.file_drag(FileDrag::Dropped(path), outside));
    assert!(ui.file_drag(FileDrag::Hovered(path), None));
    assert!(ui.file_drag(FileDrag::Left, None));
    assert_eq!(
        *log.borrow(),
        [
            ("modal", "hover", Some(PathBuf::from(path))),
            ("modal", "left", None),
            ("window", "hover", Some(PathBuf::from(path))),
            ("window", "drop", Some(PathBuf::from(path))),
            ("modal", "hover", Some(PathBuf::from(path))),
            ("modal", "left", None),
        ]
    );
    Ok(())
}
