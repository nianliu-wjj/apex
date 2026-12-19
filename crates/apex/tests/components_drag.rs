//! File drag lifecycle routing; no file is opened by these tests.

use apex::components::{Element, FileDrag, Ui};
use apex::core::{PhysicalSize, Point};
use apex::scene::Scene;
use apex::text::TextSystem;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

#[test]
fn hover_target_changes_emit_leave_and_drop_does_not_emit_second_leave()
-> Result<(), Box<dyn std::error::Error>> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let target = |name: &'static str| {
        let events = Rc::clone(&events);
        Element::text(name)
            .width(100.0)
            .height(40.0)
            .key(name)
            .on_file_drag(move |event| {
                events.borrow_mut().push((
                    name,
                    match event {
                        FileDrag::Hovered(_) => "hover",
                        FileDrag::Dropped(_) => "drop",
                        FileDrag::Left => "left",
                        _ => "other",
                    },
                ));
            })
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    assert!(!ui.file_drag(FileDrag::Hovered(Path::new("opaque.txt")), None));
    ui.set_view(&mut scene, Element::row([target("left"), target("right")]))?;
    ui.sync(&mut scene, PhysicalSize::new(300, 100), 1.0)?;
    let path = Path::new("opaque.txt");
    assert!(ui.file_drag(FileDrag::Hovered(path), Some(Point::new(10.0, 10.0))));
    assert!(ui.file_drag(FileDrag::Hovered(path), Some(Point::new(110.0, 10.0))));
    assert!(ui.file_drag(FileDrag::Dropped(path), Some(Point::new(110.0, 10.0))));
    assert!(!ui.file_drag(FileDrag::Left, None));
    assert_eq!(
        events.borrow().as_slice(),
        [
            ("left", "hover"),
            ("left", "left"),
            ("right", "hover"),
            ("right", "drop")
        ]
    );
    Ok(())
}
