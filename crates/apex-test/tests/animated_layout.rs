//! Software-rendered FLIP layout transitions exercised at deterministic times.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use apex::components::{CubicBezier, Element, Role, widgets::AnimatedLayout};
use apex::core::{Color, PhysicalSize, Point, Rect};
use apex::reactive::Reactive;
use apex_test::Harness;

const STEP: Duration = Duration::from_millis(25);
const LINEAR: CubicBezier = CubicBezier::new(0.0, 0.0, 1.0, 1.0);
const WIDTH: usize = 240;
const WHITE: Color = Color::rgb(255, 255, 255);
const GREEN: Color = Color::rgb(0, 180, 0);

#[test]
fn animated_layout_retargets_rendered_keyed_children_after_reflow()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let state = graph.signal(0);
    let unrelated = graph.signal(20.0);
    let clicks = Rc::new(Cell::new(0));
    let mut harness = Harness::new(PhysicalSize::new(WIDTH as u32, 220), 1.0, WHITE, graph, {
        let (state, unrelated, clicks) = (state.clone(), unrelated.clone(), clicks.clone());
        move || {
            let state = state.get();
            let (spacer, width, height) = if state == 1 || state == 3 {
                (64.0, 100.0, 80.0)
            } else {
                (24.0, 60.0, 40.0)
            };
            let clicks = clicks.clone();
            let card =
                Element::column(
                    [Element::button("Act", move || clicks.set(clicks.get() + 1))
                        .width(32.0)
                        .height(24.0)],
                )
                .width(width)
                .height(height)
                .background(GREEN.into())
                .accessibility_label("Card")
                .key("card");
            let group = (state != 2).then(|| {
                AnimatedLayout::new()
                    .with_timing(if state == 3 { Duration::ZERO } else { 4 * STEP }, LINEAR)
                    .view(
                        Element::column(
                            [Element::column([]).height(spacer)]
                                .into_iter()
                                .chain([card]),
                        )
                        .height(160.0)
                        .key("layout")
                        .accessibility_label("Layout"),
                    )
            });
            Element::column(
                group
                    .into_iter()
                    .chain([Element::column([]).width(unrelated.get()).height(5.0)]),
            )
        }
    })?;
    let card = harness.query()?.find_by_label("Card").ok_or("card")?;
    let button = harness.query()?.find_by_label("Act").ok_or("button")?;
    let group = harness.query()?.find_by_label("Layout").ok_or("group")?;
    let pixel = |h: &Harness| h.pixels()[55 * WIDTH + 67];
    let first = Rect::from_xywh(0.0, 24.0, 60.0, 40.0);
    assert_eq!(harness.query()?.bounds(card), first);
    assert_eq!(harness.query()?.role(group), Some(Role::Group));
    assert_eq!(pixel(&harness), WHITE.rgb32());
    assert!(!harness.run_frame()?);

    state.set(1);
    harness.run_frame()?;
    assert_eq!(harness.query()?.bounds(card), first);
    harness.advance(2 * STEP);
    assert!(harness.run_frame()?);
    assert_eq!(
        harness.query()?.bounds(card),
        Rect::from_xywh(0.0, 44.0, 80.0, 60.0)
    );
    assert_eq!(
        harness.query()?.bounds(button),
        Rect::from_xywh(0.0, 44.0, 26.0, 18.0)
    );
    assert_eq!(pixel(&harness), GREEN.rgb32());
    harness.click(Point::new(4.0, 30.0))?;
    assert_eq!(clicks.get(), 0);
    harness.click(Point::new(10.0, 55.0))?;
    assert_eq!(clicks.get(), 1);

    unrelated.set(40.0);
    harness.run_frame()?;
    harness.advance(STEP);
    harness.run_frame()?;
    let before_reverse = Rect::from_xywh(0.0, 54.0, 90.0, 70.0);
    assert_eq!(harness.query()?.bounds(card), before_reverse);
    state.set(0);
    harness.run_frame()?;
    assert_eq!(harness.query()?.bounds(card), before_reverse);
    harness.advance(4 * STEP);
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.bounds(card), first);
    assert_eq!(harness.query()?.find_by_label("Act"), Some(button));
    assert_eq!(pixel(&harness), WHITE.rgb32());
    assert!(!harness.run_frame()?);

    state.set(1);
    harness.run_frame()?;
    harness.advance(STEP);
    harness.run_frame()?;
    state.set(3);
    harness.run_frame()?;
    assert_eq!(
        harness.query()?.bounds(card),
        Rect::from_xywh(0.0, 64.0, 100.0, 80.0)
    );
    harness.advance(STEP);
    assert!(!harness.run_frame()?);
    state.set(0);
    harness.run_frame()?;
    harness.advance(STEP);
    harness.run_frame()?;
    state.set(2);
    harness.run_frame()?;
    assert!(harness.query()?.find_by_label("Card").is_none());
    harness.advance(8 * STEP);
    assert!(!harness.run_frame()?);
    Ok(())
}

#[test]
fn animated_layout_keeps_scroll_anchoring_and_snaps_new_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let inserted = graph.signal(false);
    let mut harness = Harness::new(PhysicalSize::new(240, 180), 1.0, WHITE, graph, {
        let inserted = inserted.clone();
        move || {
            let row = |label: &'static str| Element::button(label, || {}).height(40.0).key(label);
            let rows = inserted.get().then(|| row("New")).into_iter().chain([
                row("One"),
                row("Two"),
                row("Three"),
            ]);
            Element::scroll([AnimatedLayout::new()
                .with_timing(4 * STEP, LINEAR)
                .view(Element::column(rows))])
            .height(80.0)
        }
    })?;
    let one = harness.query()?.find_by_label("One").ok_or("one")?;
    let two = harness.query()?.find_by_label("Two").ok_or("two")?;
    inserted.set(true);
    harness.run_frame()?;
    let new = harness.query()?.find_by_label("New").ok_or("new")?;
    assert_eq!(
        harness.query()?.bounds(new).ok_or("new bounds")?.edges()[1],
        0.0
    );
    assert_eq!(
        harness.query()?.bounds(one).ok_or("one bounds")?.edges()[1],
        0.0
    );
    harness.advance(2 * STEP);
    harness.run_frame()?;
    assert_eq!(
        harness.query()?.bounds(two).ok_or("two bounds")?.edges()[1],
        60.0
    );
    harness.scroll(Point::new(20.0, 35.0), 30.0)?;
    assert_eq!(
        harness.query()?.bounds(two).ok_or("two bounds")?.edges()[1],
        30.0
    );
    harness.advance(2 * STEP);
    assert!(harness.run_frame()?);
    assert_eq!(
        harness.query()?.bounds(two).ok_or("two bounds")?.edges()[1],
        50.0
    );
    assert_eq!(harness.query()?.hit_test(Point::new(20.0, 63.0)), Some(two));
    assert!(!harness.run_frame()?);
    Ok(())
}
