//! Harness scale validation and deterministic clock stepping.

use apex::components::{Element, TextCommand};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex::runtime::Clock;
use apex_test::{Harness, HarnessError};
use std::time::Duration;

#[test]
fn harness_rejects_invalid_scale_and_handles_no_input_target()
-> Result<(), Box<dyn std::error::Error>> {
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            Harness::new(
                PhysicalSize::new(10, 10),
                scale,
                Color::default(),
                Reactive::default(),
                || Element::column([])
            ),
            Err(HarnessError::Render(_))
        ));
    }
    let mut harness = Harness::new(
        PhysicalSize::new(10, 10),
        1.0,
        Color::default(),
        Reactive::default(),
        || Element::column([]),
    )?;
    let now = harness.clock().now();
    harness.advance(Duration::from_millis(25));
    assert_eq!(
        harness.clock().now().duration_since(now),
        Duration::from_millis(25)
    );
    assert!(!harness.run_frame()?);
    let _ = harness.click(Point::new(-1.0, -1.0))?;
    let _ = harness.scroll(Point::ZERO, 10.0)?;
    let _ = harness.edit_text(TextCommand::Insert("unused"))?;
    assert_eq!(harness.size(), PhysicalSize::new(10, 10));
    assert_eq!(harness.pixels().len(), 100);
    assert_eq!(harness.stats().frames(), 1);
    Ok(())
}
