//! A retained implicit transition sampled with the headless host's manual clock.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use apex::components::{CubicBezier, Element, Event, Role, widgets::AnimatedContainer};
use apex::core::{Color, PhysicalSize, Point, Rect};
use apex::reactive::Reactive;
use apex_test::Harness;

const HALF: Duration = Duration::from_millis(50);
const LINEAR: CubicBezier = CubicBezier::new(0.0, 0.0, 1.0, 1.0);
const RED: Color = Color::rgb(208, 0, 0);
const BLUE: Color = Color::rgb(0, 0, 208);
const WHITE: Color = Color::rgb(255, 255, 255);
const WIDTH: usize = 240;

#[test]
fn animated_container_interpolates_and_retargets_the_retained_group()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let state = graph.signal(0);
    let completions = Rc::new(RefCell::new(Vec::new()));
    let clicks = Rc::new(Cell::new(0));
    let mut harness = Harness::new(PhysicalSize::new(WIDTH as u32, 150), 1.0, WHITE, graph, {
        let state = state.clone();
        let completions = completions.clone();
        let clicks = clicks.clone();
        move || {
            let state = state.get();
            let (size, translation, color, opacity) = match state {
                1 | 3 => ([120.0, 100.0], [24.0, 16.0], BLUE, 0.0),
                4 => ([100.0, 80.0], [16.0, 32.0], BLUE, 1.0),
                _ => ([80.0, 60.0], [0.0, 0.0], RED, 1.0),
            };
            let group = (state != 5).then(|| {
                let completions = completions.clone();
                let clicks = clicks.clone();
                AnimatedContainer::new(size, color)
                    .with_translation(translation)
                    .with_opacity(opacity)
                    .with_timing(if state == 3 { Duration::ZERO } else { 2 * HALF }, LINEAR)
                    .on_finish(Event::new(move |()| completions.borrow_mut().push(state)))
                    .view(
                        [Element::button("Act", move || clicks.set(clicks.get() + 1))
                            .width(40.0)
                            .height(32.0)
                            .key("button")],
                    )
                    .accessibility_label("Pane")
                    .key("pane")
            });
            Element::column(
                group.into_iter().chain([Element::column([])
                    .width(10.0)
                    .height(10.0)
                    .accessibility_label("Next")
                    .key("next")]),
            )
        }
    })?;
    let id = harness.query()?.find_by_label("Pane").ok_or("pane")?;
    let button = harness.query()?.find_by_label("Act").ok_or("button")?;
    let next = harness.query()?.find_by_label("Next").ok_or("next group")?;
    let sample = |h: &Harness| h.pixels()[50 * WIDTH + 60];
    let start = Rect::from_xywh(0.0, 0.0, 80.0, 60.0);
    assert_eq!(harness.query()?.bounds(id), start);
    assert_eq!(harness.query()?.role(id), Some(Role::Group));
    assert_eq!(sample(&harness), RED.rgb32());
    assert!(!harness.run_frame()?);
    assert!(completions.borrow().is_empty());

    state.set(1);
    harness.run_frame()?;
    assert_eq!(harness.query()?.bounds(id), start);
    harness.advance(HALF);
    assert!(harness.run_frame()?);
    let middle = Rect::from_xywh(12.0, 8.0, 100.0, 80.0);
    assert_eq!(harness.query()?.bounds(id), middle);
    assert_eq!(
        harness.query()?.bounds(next),
        Rect::from_xywh(0.0, 80.0, 10.0, 10.0)
    );
    assert_eq!(
        harness.query()?.bounds(button),
        Rect::from_xywh(12.0, 8.0, 40.0, 32.0)
    );
    // On white, half-opacity red/blue has nearly equal, non-white red/blue channels.
    let pixel = sample(&harness);
    let r = (pixel >> 16) & 255;
    let b = pixel & 255;
    assert!(
        r.abs_diff(b) < 18 && (185..225).contains(&r),
        "middle {pixel:06x}"
    );
    harness.click(Point::new(4.0, 4.0))?;
    assert_eq!(clicks.get(), 0);
    harness.click(Point::new(24.0, 18.0))?;
    assert_eq!(clicks.get(), 1);

    state.set(2);
    harness.run_frame()?;
    assert_eq!(harness.query()?.bounds(id), middle);
    assert_eq!(sample(&harness), pixel);
    harness.advance(2 * HALF);
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.bounds(id), start);
    assert_eq!(harness.query()?.find_by_label("Act"), Some(button));
    assert_eq!(sample(&harness), RED.rgb32());
    assert_eq!(&*completions.borrow(), &[2]);

    state.set(3);
    assert!(harness.run_frame()?);
    assert_eq!(
        harness.query()?.bounds(id),
        Rect::from_xywh(24.0, 16.0, 120.0, 100.0)
    );
    assert!(harness.pixels().iter().all(|pixel| *pixel == WHITE.rgb32()));
    assert_eq!(&*completions.borrow(), &[2, 3]);
    harness.advance(HALF);
    assert!(!harness.run_frame()?);

    state.set(4);
    harness.run_frame()?;
    harness.advance(HALF);
    assert!(harness.run_frame()?);
    state.set(5);
    harness.run_frame()?;
    assert!(harness.query()?.find_by_label("Pane").is_none());
    harness.advance(2 * HALF);
    assert!(!harness.run_frame()?);
    assert_eq!(&*completions.borrow(), &[2, 3]);
    Ok(())
}
