//! Reactive view lifecycle and ownership of scene nodes.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use apex::runtime::{Color, Element, PhysicalSize, Reactive, Scene, ViewHost};

#[test]
fn unmount_disposes_builds_and_removes_paint() -> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let value = graph.signal(0_u8);
    let builds = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(graph.clone(), {
        let value = value.clone();
        let builds = Rc::clone(&builds);
        move || {
            builds.set(builds.get() + 1);
            Element::column([])
                .width(100.0)
                .height(80.0)
                .background(Color::rgb(value.get(), 0, 0).into())
        }
    });
    let mut scene = Scene::default();
    let size = PhysicalSize::new(100, 80);
    assert!(host.sync_budgeted(&mut scene, size, 1.0, 1, Duration::ZERO)?);
    assert!(host.ui_mut().is_none());
    assert_eq!(builds.get(), 0);
    host.sync(&mut scene, size, 1.0)?;
    assert_eq!(builds.get(), 1);
    assert!(!scene.paint_items().is_empty());
    value.set(25);
    assert!(host.has_pending_work());
    host.unmount(&mut scene)?;
    assert!(!graph.has_pending());
    assert!(scene.paint_items().is_empty());
    value.set(26);
    assert!(!graph.has_pending());
    assert_eq!(builds.get(), 1);
    Ok(())
}
