//! A reactive user action drives both scene edits and headless presentation.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::{Context, ensure};
use apex_runtime::{Color, Element, HeadlessWindow, PhysicalSize, Point, Reactive, ViewHost};

#[test]
fn pointer_action_updates_a_retained_view_without_idle_frames() -> anyhow::Result<()> {
    let size = PhysicalSize {
        width: 200,
        height: 90,
    };
    let mut window = HeadlessWindow::new(size, Color::rgb(245, 248, 250));
    let graph = Reactive::default();
    let count = graph.signal(0);
    let builds = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(graph.clone(), {
        let (builds, count) = (Rc::clone(&builds), count.clone());
        move || {
            builds.set(builds.get() + 1);
            let value = count.get();
            let count = count.clone();
            Element::button(format!("Count: {value}"), move || count.update(|n| *n += 1))
                .background(
                    if value == 0 {
                        Color::rgb(10, 40, 150)
                    } else {
                        Color::rgb(10, 110, 55)
                    }
                    .into(),
                )
        }
    });
    let sync = |host: &mut ViewHost, window: &mut HeadlessWindow| {
        window.update_scene(|scene| host.sync(scene, size, 1.0))
    };
    sync(&mut host, &mut window)?;
    ensure!(window.render()?, "the first frame was not presented");
    let initial = window.pixels().to_vec();
    let point = Point { x: 8.0, y: 8.0 };
    let ui = host.ui().context("no view")?;
    let button = ui.hit_test(point).context("button was not hit")?;
    assert_eq!(ui.label(button), Some("Count: 0"));
    assert!(ui.activate(button));
    sync(&mut host, &mut window)?;
    ensure!(window.render()?, "the input did not schedule a frame");
    let ui = host.ui().context("view disappeared after updating")?;
    assert_eq!(ui.hit_test(point), Some(button));
    assert_eq!(ui.label(button), Some("Count: 1"));
    assert_ne!(window.pixels(), initial);
    count.set(1);
    sync(&mut host, &mut window)?;
    assert!(!window.render()?);
    assert_eq!(builds.get(), 2);
    window.update_scene(|scene| host.unmount(scene))?;
    count.set(7);
    assert_eq!(graph.flush(16).ran, 0);
    Ok(())
}
