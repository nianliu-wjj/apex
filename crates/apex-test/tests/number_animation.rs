//! Headless animation, formatting, and idle scheduling for the number readout.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use apex::components::{Element, Event, Role, UiConfig, widgets::NumberAnimation};
use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex_test::Harness;

const HALF: Duration = Duration::from_millis(50);

#[test]
fn number_animation_mounts_updates_and_completes_once_then_idles()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let props = graph.signal((100.5, 2, true, true));
    let finished = Rc::new(RefCell::new(Vec::new()));
    let mut harness = Harness::new(
        PhysicalSize::new(240, 64),
        1.0,
        Color::rgb(255, 255, 255),
        graph,
        {
            let props = props.clone();
            let finished = finished.clone();
            move || {
                let (to, digits, active, mounted) = props.get();
                Element::row(mounted.then(|| {
                    let finished = finished.clone();
                    NumberAnimation::new(1.25, to, 2 * HALF)
                        .active(active)
                        .with_precision(digits)
                        .on_finish(Event::new(move |value| finished.borrow_mut().push(value)))
                        .view(&UiConfig::default())
                        .key("readout")
                }))
            }
        },
    )?;
    let id = harness
        .query()?
        .find_by_label("1.25")
        .ok_or("starting value")?;
    assert_eq!(harness.query()?.role(id), Some(Role::Text));
    let start = harness.query()?.bounds(id).ok_or("start bounds")?;
    let first_pixels = harness.pixels().to_vec();
    assert!(!harness.run_frame()?);
    harness.advance(HALF);
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.find_by_label("50.88"), Some(id));
    assert_ne!(first_pixels, harness.pixels());
    assert!(finished.borrow().is_empty());
    harness.advance(HALF);
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.find_by_label("100.50"), Some(id));
    assert!(harness.query()?.bounds(id).ok_or("end bounds")?.size()[0] > start.size()[0]);
    assert_eq!(&*finished.borrow(), &[100.5]);
    harness.advance(HALF);
    assert!(!harness.run_frame()?);

    props.set((100.5, 1, true, true));
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.find_by_label("100.5"), Some(id));
    assert_eq!(&*finished.borrow(), &[100.5]);

    props.set((-99.0, 2, true, true));
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.find_by_label("1.25"), Some(id));
    harness.advance(HALF);
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.find_by_label("-48.88"), Some(id));
    props.set((-99.0, 2, false, true));
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.find_by_label("1.25"), Some(id));
    harness.advance(2 * HALF);
    assert!(!harness.run_frame()?);
    assert_eq!(&*finished.borrow(), &[100.5]);

    props.set((-99.0, 2, true, true));
    harness.run_frame()?;
    harness.advance(HALF);
    assert!(harness.run_frame()?);
    assert_eq!(harness.query()?.find_by_label("-48.88"), Some(id));
    props.set((-99.0, 2, true, false));
    harness.run_frame()?;
    harness.advance(2 * HALF);
    assert!(!harness.run_frame()?);
    assert_eq!(&*finished.borrow(), &[100.5]);
    Ok(())
}
