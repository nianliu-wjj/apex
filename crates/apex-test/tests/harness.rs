//! Integration tests for `apex-test` Harness, SceneQuery, and masked GoldenDiff.

use std::time::Duration;

use apex_components::{Element, Role};
use apex_core::{Color, PhysicalSize, Point, Rect};
use apex_reactive::Reactive;
use apex_test::{GoldenDiff, Harness, compare_golden};

#[test]
fn harness_clicks_reactive_button_verifies_query_and_masked_golden_diff()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let count = graph.signal(0_u32);
    let count_r = count.clone();

    let size = PhysicalSize {
        width: 320,
        height: 160,
    };
    let mut harness = Harness::new(size, 1.0, Color::rgb(250, 250, 250), graph, move || {
        let c = count_r.clone();
        let label = format!("Clicks: {}", count_r.get());
        Element::column([
            Element::text(label),
            Element::button("Tap", move || c.update(|v| *v += 1))
                .width(100.0)
                .height(36.0),
        ])
        .padding(10.0)
        .gap(8.0)
    })?;

    let before_pixels = harness.pixels().to_vec();
    let button_id = harness
        .query()?
        .find_by_role(Role::Button)
        .ok_or("missing button")?;
    let btn_rect = harness
        .query()?
        .bounds(button_id)
        .ok_or("missing button bounds")?;
    let [l, t, r, b] = btn_rect.edges();
    let center = Point {
        x: f64::from((l + r) * 0.5),
        y: f64::from((t + b) * 0.5),
    };

    // Idle frame produces no redraw.
    assert!(!harness.run_frame()?);
    let rendered = harness.click(center)?;
    assert!(rendered);
    assert_eq!(count.get(), 1);
    assert!(harness.query()?.find_by_label("Clicks: 1").is_some());

    // Golden diff detects the changed text region unless masked.
    let unmasked = compare_golden(size, harness.pixels(), &before_pixels, &GoldenDiff::new(3));
    assert!(!unmasked.passed());

    let mask_all = Rect::from_xywh(0.0, 0.0, 320.0, 160.0).ok_or("mask")?;
    let masked = compare_golden(
        size,
        harness.pixels(),
        &before_pixels,
        &GoldenDiff::new(3).with_mask(mask_all),
    );
    assert!(masked.passed());

    harness.advance(Duration::from_millis(16));
    Ok(())
}
