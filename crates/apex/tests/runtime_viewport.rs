//! Retained stack order and clip/scroll projection reach both hit testing and the framebuffer.

use anyhow::Context;
use apex::runtime::{Color, HeadlessWindow, PhysicalSize, Point, Reactive, ViewHost, style, view};

#[test]
fn clipping_and_stack_order_agree_with_pixels_and_hit_testing() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let first = graph.signal(true);
    let mut host = ViewHost::new(graph, {
        let first = first.clone();
        move || {
            view! {
                Scroll(styled: style! { width: 32; height: 20; }) {
                    if first.get() {
                        Stack(key: "stack", height: 20) {
                            Column(background: Color::rgb(200, 0, 0).into()) {}
                            Column(background: Color::rgb(0, 200, 0).into()) {}
                        }
                    }
                    Column(key: "blue", height: 20, background: Color::rgb(0, 0, 200).into()) {}
                }
            }
        }
    });
    let size = PhysicalSize::new(48, 48);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    assert!(window.set_scale_factor(f32::NAN).is_err());
    window.set_scale_factor(1.5)?;
    let sync = |host: &mut ViewHost, window: &mut HeadlessWindow| {
        window.update_scene(|scene| host.sync(scene, size, 1.5))
    };
    let sample = |window: &HeadlessWindow, y: usize| {
        let i = y * *size.width() as usize + 6;
        window.pixels().get(i).copied()
    };
    let point = Point::new(4.0, 4.0);
    let outside = Point::new(4.0, 22.0);
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let ui = host.ui_mut().context("no UI")?;
    let viewport = ui.view().context("no viewport")?;
    let body = ui
        .children(viewport)
        .and_then(|ids| ids.first())
        .copied()
        .context("no body")?;
    let items = ui.children(body).context("no viewport items")?;
    let [stack, blue] = items else {
        anyhow::bail!("expected two viewport items")
    };
    let blue = *blue;
    let upper = ui
        .children(*stack)
        .and_then(|ids| ids.last())
        .copied()
        .context("no layer")?;
    assert_eq!(ui.hit_test(point), Some(upper));
    assert!(ui.hit_test(outside).is_none());
    assert_eq!(sample(&window, 6), Some(0x00c800));
    assert_eq!(sample(&window, 33), Some(0xffffff));
    let layouts = *ui.stats().layouts();
    assert!(!ui.scroll_by(outside, 20.0));
    assert!(!ui.scroll_by(point, f32::NAN));
    assert!(ui.scroll_by(point, 30.0));
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let ui = host.ui_mut().context("no UI after scroll")?;
    assert_eq!(*ui.stats().layouts(), layouts);
    assert_eq!(ui.hit_test(point), Some(blue));
    assert_eq!(sample(&window, 6), Some(0x0000c8));
    assert_eq!(sample(&window, 33), Some(0xffffff));
    assert!(!ui.scroll_by(point, 5.0));
    sync(&mut host, &mut window)?;
    assert!(!window.render()?);
    first.set(false);
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("no UI after shrinking")?;
    assert_eq!(ui.hit_test(point), Some(blue));
    assert_eq!(ui.bounds(blue).map(|rect| rect.edges()[1]), Some(0.0));
    assert!(!ui.scroll_by(point, -20.0));
    Ok(())
}

#[test]
fn wheel_at_nested_viewport_edge_falls_back_to_parent() -> anyhow::Result<()> {
    let size = PhysicalSize::new(64, 64);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let mut host = ViewHost::new(Reactive::default(), || {
        view! {
            Scroll(height: 24) {
                Scroll(height: 18, width: 48) { Column(height: 36) {} }
                Column(height: 18) {}
            }
        }
    });
    let sync = |host: &mut ViewHost, window: &mut HeadlessWindow| {
        window.update_scene(|scene| host.sync(scene, size, 1.0))
    };
    sync(&mut host, &mut window)?;
    let point = Point::new(5.0, 5.0);
    let ui = host.ui_mut().context("no UI")?;
    let outer = ui.view().context("no outer viewport")?;
    let inner = ui
        .children(outer)
        .and_then(|ids| ids.first())
        .and_then(|id| ui.children(*id))
        .and_then(|ids| ids.first())
        .copied()
        .context("no inner viewport")?;
    let full_geometry = *ui.stats().last_geometry_nodes();
    assert!(ui.scroll_by(point, 30.0));
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("no UI after inner scroll")?;
    assert!(0 < *ui.stats().last_geometry_nodes());
    assert!(*ui.stats().last_geometry_nodes() < full_geometry);
    assert_eq!(ui.bounds(inner).map(|rect| rect.edges()[1]), Some(0.0));
    assert!(ui.scroll_by(point, 30.0));
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("no UI after outer scroll")?;
    let outer_geometry = *ui.stats().last_geometry_nodes();
    assert_eq!(ui.bounds(inner).map(|rect| rect.edges()[1]), Some(-12.0));
    assert!(!ui.scroll_by(point, 30.0));
    assert!(ui.scroll_by(Point::new(5.0, 20.0), -30.0));
    assert!(ui.scroll_by(point, -30.0));
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("no UI after coalesced scroll")?;
    assert_eq!(*ui.stats().last_geometry_nodes(), outer_geometry);
    assert_eq!(ui.bounds(inner).map(|rect| rect.edges()[1]), Some(0.0));
    Ok(())
}
