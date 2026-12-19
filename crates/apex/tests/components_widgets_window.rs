//! Title bar native action routing and optional custom controls.

use apex::components::widgets::window::{TitleBarAction, title_bar};
use apex::components::{PointerInput, Ui};
use apex::core::{PhysicalSize, Point};
use apex::scene::Scene;
use apex::text::TextSystem;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn titlebar_dispatches_drag_and_each_window_control() -> Result<(), Box<dyn std::error::Error>> {
    let actions = Rc::new(RefCell::new(Vec::new()));
    let view = title_bar("Apex", Some(["Minimize", "Maximize", "Close"]), {
        let actions = Rc::clone(&actions);
        move |action| actions.borrow_mut().push(action)
    });
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(500, 80), 1.0)?;
    let root = ui.view().ok_or("root")?;
    let children = ui.children(root).ok_or("children")?.to_vec();
    assert_eq!(children.len(), 4);
    assert_eq!(ui.label(children[0]), Some("Apex"));
    let [l, t, r, b] = ui.bounds(children[0]).ok_or("bounds")?.edges();
    let point = Some(Point::new(
        f64::from((l + r) / 2.0),
        f64::from((t + b) / 2.0),
    ));
    ui.pointer_input(PointerInput::Down { extend: false }, point)?;
    ui.pointer_input(PointerInput::Up, point)?;
    for &button in &children[1..] {
        assert!(ui.activate(button));
    }
    assert_eq!(
        actions.borrow().as_slice(),
        [
            TitleBarAction::Drag,
            TitleBarAction::Minimize,
            TitleBarAction::ToggleMaximize,
            TitleBarAction::Close
        ]
    );
    Ok(())
}

#[test]
fn native_titlebar_controls_leave_only_the_title_content() -> Result<(), Box<dyn std::error::Error>>
{
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, title_bar("Native", None, |_| {}))?;
    let root = ui.view().ok_or("root")?;
    assert_eq!(ui.children(root).map(<[_]>::len), Some(1));
    Ok(())
}
