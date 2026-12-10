use super::*;
use crate::{Element, PhysicalSize, Scene, TouchInput};
use apex_text::TextSystem;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[test]
fn native_pointer_buttons_and_focus_events_update_ui_and_reset_device_state()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let clicks = Rc::new(Cell::new(0));
    ui.set_view(
        &mut scene,
        Element::button("Button", {
            let clicks = Rc::clone(&clicks);
            move || clicks.set(clicks.get() + 1)
        })
        .width(100.0)
        .height(40.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0)?;
    let mut input = NativeInput::new(Keymap::default());
    assert_eq!(input.deadline(&ui), None);
    assert!(!input.timeout(&mut ui, Instant::now()));
    input.handle(&mut ui, Event::PointerMoved(Point::new(20.0, 20.0)))?;
    assert_eq!(input.pointer, Some(Point::new(20.0, 20.0)));
    input.handle(&mut ui, Event::Modifiers(ModifiersState::SHIFT))?;
    assert_eq!(input.modifiers, ModifiersState::SHIFT);
    for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
        input.handle(&mut ui, Event::PointerButton(button, ElementState::Pressed))?;
        input.handle(
            &mut ui,
            Event::PointerButton(button, ElementState::Released),
        )?;
    }
    assert_eq!(clicks.get(), 1);
    input.handle(&mut ui, Event::PointerLeft)?;
    assert_eq!(input.pointer, None);
    input.handle(
        &mut ui,
        Event::PointerButton(MouseButton::Left, ElementState::Pressed),
    )?;
    input.handle(&mut ui, Event::Focused(false))?;
    assert_eq!(input.modifiers, ModifiersState::empty());
    assert_eq!(input.pointer, None);
    input.handle(&mut ui, Event::Focused(true))?;
    for event in [
        Event::Redraw,
        Event::CloseRequested,
        Event::Moved,
        Event::Resized(PhysicalSize::new(0, 0)),
        Event::ScaleFactorChanged(2.0),
        Event::Occluded(true),
        Event::PointerButton(MouseButton::Back, ElementState::Pressed),
        Event::Ime(Ime::Enabled),
    ] {
        assert!(!input.handle(&mut ui, event)?);
    }
    Ok(())
}

#[test]
fn mouse_cursor_inherits_and_updates_without_needing_a_repaint() -> Result<(), UiError> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let canvas = |cursor| {
        Element::column([
            Element::column([]).width(40.0).height(30.0),
            Element::column([])
                .width(40.0)
                .height(30.0)
                .cursor(CursorStyle::Text),
            Element::column([])
                .width(40.0)
                .height(30.0)
                .cursor(CursorStyle::Default),
        ])
        .width(100.0)
        .height(90.0)
        .cursor(cursor)
    };
    let size = PhysicalSize::new(200, 100);
    ui.set_view(&mut scene, canvas(CursorStyle::Pointer))?;
    ui.sync(&mut scene, size, 1.0)?;
    let mut input = NativeInput::new(Keymap::default());
    assert_eq!(ui.cursor_style(), CursorStyle::Default);
    for (y, cursor) in [
        (70.0, CursorStyle::Default),
        (40.0, CursorStyle::Text),
        (10.0, CursorStyle::Pointer),
    ] {
        input.queue_pointer_moved(Point::new(10.0, y));
        assert!(!input.flush_coalesced(&mut ui)?);
        assert_eq!(ui.cursor_style(), cursor);
    }
    input.handle(
        &mut ui,
        Event::Touch(TouchInput::with_all(
            1,
            PlatformTouchPhase::Started,
            Point::new(10.0, 40.0),
        )),
    )?;
    assert_eq!(input.pointer, Some(Point::new(10.0, 10.0)));
    assert_eq!(ui.cursor_style(), CursorStyle::Pointer);
    ui.set_view(&mut scene, canvas(CursorStyle::Crosshair))?;
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(ui.cursor_style(), CursorStyle::Crosshair);
    assert!(!input.handle(&mut ui, Event::PointerLeft)?);
    assert_eq!(ui.cursor_style(), CursorStyle::Default);
    Ok(())
}

#[test]
fn native_scroll_and_touch_events_preserve_units_phase_and_contact_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let events = Rc::new(RefCell::new(Vec::new()));
    ui.set_view(
        &mut scene,
        Element::column([]).width(100.0).height(100.0).on_pointer({
            let events = Rc::clone(&events);
            move |event| events.borrow_mut().push(event.input())
        }),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0)?;
    let mut input = NativeInput::new(Keymap::default());
    input.handle(&mut ui, Event::PointerMoved(Point::new(20.0, 20.0)))?;
    for delta in [
        ScrollDelta::Lines(Point::new(0.0, 2.0)),
        ScrollDelta::Pixels(Point::new(0.0, 2.0)),
        ScrollDelta::Lines(Point::new(2.0, 3.0)),
        ScrollDelta::Pixels(Point::new(2.0, 3.0)),
    ] {
        input.handle(&mut ui, Event::Scroll(delta))?;
    }
    for phase in [
        PlatformTouchPhase::Started,
        PlatformTouchPhase::Moved,
        PlatformTouchPhase::Ended,
        PlatformTouchPhase::Cancelled,
    ] {
        input.handle(
            &mut ui,
            Event::Touch(TouchInput::with_all(7, phase, Point::new(20.0, 20.0))),
        )?;
    }
    assert!(events.borrow().contains(&PointerInput::Scroll(-72.0)));
    assert!(events.borrow().contains(&PointerInput::Scroll(-2.0)));
    assert!(
        events
            .borrow()
            .contains(&PointerInput::ScrollXY(Point::new(-72.0, -108.0)))
    );
    assert!(
        events
            .borrow()
            .contains(&PointerInput::ScrollXY(Point::new(-2.0, -3.0)))
    );
    for phase in [
        TouchPhase::Started,
        TouchPhase::Moved,
        TouchPhase::Ended,
        TouchPhase::Cancelled,
    ] {
        assert!(
            events
                .borrow()
                .contains(&PointerInput::Touch { id: 7, phase })
        );
    }
    for event in [
        Event::FileHovered("file".into()),
        Event::FileDropped("file".into()),
        Event::FileHoverCancelled,
    ] {
        input.handle(&mut ui, event)?;
    }
    Ok(())
}

#[test]
fn native_ime_commits_only_to_a_focused_text_field_and_disable_cancels_composition()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let changes = Rc::new(RefCell::new(Vec::new()));
    ui.set_view(
        &mut scene,
        Element::text_input("Input", "", {
            let changes = Rc::clone(&changes);
            move |value| changes.borrow_mut().push(value)
        })
        .key("input"),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(300, 100), 1.0)?;
    let id = ui.find_by_key("input").ok_or("input")?;
    let mut input = NativeInput::new(Keymap::default());
    assert!(!input.handle(&mut ui, Event::Ime(Ime::Commit("ignored".into())))?);
    assert!(ui.focus(Some(id)));
    assert!(!input.handle(&mut ui, Event::Ime(Ime::Enabled))?);
    input.handle(
        &mut ui,
        Event::Ime(Ime::Preedit("中文".into(), Some((0, 6)))),
    )?;
    assert!(ui.is_composing());
    assert!(changes.borrow().is_empty());
    input.handle(&mut ui, Event::Ime(Ime::Disabled))?;
    assert!(!ui.is_composing());
    input.handle(
        &mut ui,
        Event::Ime(Ime::Preedit("中文".into(), Some((0, 6)))),
    )?;
    input.handle(&mut ui, Event::Ime(Ime::Commit("中文".into())))?;
    assert!(!ui.is_composing());
    assert_eq!(*changes.borrow(), ["中文"]);
    Ok(())
}

#[test]
fn losing_window_focus_cancels_pressed_button_and_external_file_hover()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let clicks = Rc::new(Cell::new(0));
    let files = Rc::new(RefCell::new(Vec::new()));
    ui.set_view(
        &mut scene,
        Element::button("Button", {
            let clicks = Rc::clone(&clicks);
            move || clicks.set(clicks.get() + 1)
        })
        .width(100.0)
        .height(40.0)
        .on_file_drag({
            let files = Rc::clone(&files);
            move |event| {
                let record = match event {
                    FileDrag::Hovered(path) => Some(("hover", Some(path.to_owned()))),
                    FileDrag::Dropped(path) => Some(("drop", Some(path.to_owned()))),
                    FileDrag::Left => Some(("left", None)),
                    _ => None,
                };
                assert!(record.is_some(), "unexpected file drag event");
                files.borrow_mut().extend(record);
            }
        }),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0)?;
    let mut input = NativeInput::new(Keymap::default());
    let path = std::path::PathBuf::from("目录/file.txt");
    assert!(input.handle(&mut ui, Event::FileHovered(path.clone()))?);
    input.handle(&mut ui, Event::PointerMoved(Point::new(20.0, 20.0)))?;
    input.handle(
        &mut ui,
        Event::PointerButton(MouseButton::Left, ElementState::Pressed),
    )?;
    assert!(input.handle(&mut ui, Event::Focused(false))?);
    assert_eq!(
        &*files.borrow(),
        &[("hover", Some(path.clone())), ("left", None)]
    );
    input.handle(
        &mut ui,
        Event::PointerButton(MouseButton::Left, ElementState::Released),
    )?;
    assert_eq!(clicks.get(), 0);
    input.handle(&mut ui, Event::Focused(true))?;
    assert!(input.handle(&mut ui, Event::FileDropped(path.clone()))?);
    assert_eq!(files.borrow().last(), Some(&("drop", Some(path))));
    assert!(!input.handle(&mut ui, Event::FileHoverCancelled)?);
    Ok(())
}
