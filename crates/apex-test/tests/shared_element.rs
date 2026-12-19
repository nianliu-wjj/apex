//! Exercises one retained transition through the software renderer.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use apex::components::{CubicBezier, Element, Role, widgets::SharedElement};
use apex::core::{Color, PhysicalSize, Point, Rect, Rgba};
use apex::reactive::Reactive;
use apex_test::Harness;

type TestResult = Result<(), Box<dyn std::error::Error>>;
const WIDTH: usize = 380;
const VIEWPORT: PhysicalSize = PhysicalSize::new(WIDTH as u32, 160);
const LINEAR: CubicBezier = CubicBezier::new(0.0, 0.0, 1.0, 1.0);
const HALF: Duration = Duration::from_millis(50);

#[test]
fn shared_element_retargets_and_reverses_one_live_subtree() -> TestResult {
    let from = Rect::from_xywh(12.0, 10.0, 80.0, 36.0).ok_or("from rect")?;
    let to = Rect::from_xywh(212.0, 50.0, 120.0, 60.0).ok_or("to rect")?;
    let resized = Rect::from_xywh(232.0, 70.0, 140.0, 68.0).ok_or("resized rect")?;
    let graph = Reactive::default();
    let target = graph.signal((to, WIDTH as f32));
    let activations = Rc::new(Cell::new(0));
    let mounts = Rc::new(Cell::new(0));
    let mut harness = Harness::new(VIEWPORT, 1.0, Color::rgb(255, 255, 255), graph, {
        let target = target.clone();
        let activations = activations.clone();
        let mounts = mounts.clone();
        move || {
            let (to, width) = target.get();
            let activations = activations.clone();
            let mounts = mounts.clone();
            Element::column([SharedElement::new("details", from, to)
                .with_timing(2 * HALF, LINEAR)
                .view(
                    Element::button("Details", move || activations.set(activations.get() + 1))
                        .background(Rgba::new(Color::rgb(200, 20, 30), 255))
                        .on_mount(move |_| mounts.set(mounts.get() + 1)),
                )])
            .width(width)
            .height(160.0)
        }
    })?;
    let button = harness
        .query()?
        .find_by_role(Role::Button)
        .ok_or("button")?;
    assert_eq!(harness.query()?.bounds(button), Some(from));
    assert_eq!(harness.pixels()[15 * WIDTH + 28], 0x00c8_141e);
    harness.advance(HALF);
    assert!(harness.run_frame()?);
    let middle = Rect::from_xywh(112.0, 30.0, 100.0, 48.0);
    assert_eq!(harness.query()?.bounds(button), middle);
    assert_eq!(harness.pixels()[15 * WIDTH + 28], 0x00ff_ffff);
    assert_eq!(harness.pixels()[35 * WIDTH + 130], 0x00c8_141e);
    harness.click(Point::new(28.0, 15.0))?;
    assert_eq!(activations.get(), 0);
    harness.click(Point::new(130.0, 35.0))?;
    assert_eq!(activations.get(), 1);

    target.set((resized, 376.0));
    harness.run_frame()?;
    assert_eq!(harness.query()?.bounds(button), middle);
    harness.advance(HALF);
    assert!(harness.run_frame()?);
    let interrupted = Rect::from_xywh(172.0, 50.0, 120.0, 58.0);
    assert_eq!(harness.query()?.bounds(button), interrupted);
    target.set((from, 376.0));
    harness.run_frame()?;
    assert_eq!(harness.query()?.bounds(button), interrupted);
    harness.advance(2 * HALF);
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.bounds(button), Some(from));
    assert_eq!(mounts.get(), 1);
    harness.advance(Duration::from_secs(1));
    assert!(!harness.run_frame()?);
    Ok(())
}

#[test]
fn shared_element_controlled_progress_uses_curve_and_exact_endpoints() -> TestResult {
    let from = Rect::from_xywh(0.0, 10.0, 80.0, 36.0).ok_or("from rect")?;
    let to = Rect::from_xywh(160.0, 10.0, 80.0, 36.0).ok_or("to rect")?;
    let graph = Reactive::default();
    let state = graph.signal((0.5, 2 * HALF));
    let mut harness = Harness::new(VIEWPORT, 1.0, Color::rgb(255, 255, 255), graph, {
        let state = state.clone();
        move || {
            let (progress, duration) = state.get();
            Element::column([SharedElement::new("note", from, to)
                .with_timing(duration, CubicBezier::new(1.0 / 3.0, 0.0, 2.0 / 3.0, 0.0))
                .with_progress(progress)
                .view(Element::text("Note"))])
        }
    })?;
    let text = harness.query()?.find_by_label("Note").ok_or("note")?;
    assert_eq!(
        harness.query()?.bounds(text),
        Rect::from_xywh(20.0, 10.0, 80.0, 36.0)
    );
    harness.advance(Duration::from_secs(1));
    assert!(!harness.run_frame()?);
    for (progress, duration, expected) in [
        (f64::NAN, 2 * HALF, from),
        (2.0, 2 * HALF, to),
        (-1.0, 2 * HALF, from),
        (0.0, Duration::ZERO, to),
    ] {
        state.set((progress, duration));
        assert!(harness.run_frame()?);
        assert_eq!(harness.query()?.bounds(text), Some(expected));
    }
    assert!(!harness.run_frame()?);
    Ok(())
}
