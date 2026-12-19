//! Live projected cards use the same geometry for software paint and retained hit testing.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use apex::components::{Element, Role, UiConfig, widgets::SpatialScene};
use apex::core::{Camera3D, Color, PhysicalSize, Point, Rect, Rgba};
use apex::reactive::Reactive;
use apex_test::Harness;

type TestResult = Result<(), Box<dyn std::error::Error>>;
const WIDTH: usize = 240;
const WINDOW: PhysicalSize = PhysicalSize::new(WIDTH as u32, 160);
const VIEWPORT: [f32; 2] = [160.0, 100.0];
const WHITE: Color = Color::rgb(255, 255, 255);
const RED: Color = Color::rgb(200, 10, 20);
const GREEN: Color = Color::rgb(10, 200, 20);

fn camera() -> Camera3D {
    Camera3D::new([0.0, 0.0, 10.0], 60.0, 0.1, 100.0)
}

#[test]
fn spatial_scene_projects_paints_and_dispatches_nearest_card_without_remounting() -> TestResult {
    let graph = Reactive::default();
    let swap = graph.signal(false);
    let clicks = Rc::new(Cell::new(None));
    let mut harness = Harness::new(WINDOW, 1.0, WHITE, graph, {
        let swap = swap.clone();
        let clicks = clicks.clone();
        move || {
            let (first_z, second_z) = if swap.get() { (2.0, 6.0) } else { (6.0, 2.0) };
            let mut scene = SpatialScene::new("Projects", camera(), VIEWPORT);
            for (label, z, color) in [("First", first_z, GREEN), ("Second", second_z, RED)] {
                let clicks = clicks.clone();
                scene = scene.with_item(
                    label,
                    [0.0, 0.0, z],
                    [480.0, 320.0],
                    Element::button(label, move || clicks.set(Some(label)))
                        .background(Rgba::new(color, 255)),
                );
            }
            Element::column([scene.view(&UiConfig::default())])
        }
    })?;
    let query = harness.query()?;
    let first = query.find_by_label("First").ok_or("first")?;
    let second = query.find_by_label("Second").ok_or("second")?;
    assert_eq!(
        query.role(query.find_by_label("Projects").ok_or("scene")?),
        Some(Role::Group)
    );
    let near = Rect::from_xywh(20.0, 10.0, 120.0, 80.0);
    let far = Rect::from_xywh(50.0, 30.0, 60.0, 40.0);
    assert_eq!((query.bounds(first), query.bounds(second)), (near, far));
    let overlap = Point::new(60.0, 35.0);
    assert_eq!(query.hit_test(overlap), Some(first));
    assert_eq!(harness.pixels()[35 * WIDTH + 60], 0x000a_c814);
    harness.click(overlap)?;
    assert_eq!(clicks.get(), Some("First"));

    swap.set(true);
    assert!(harness.run_frame()?);
    let query = harness.query()?;
    assert_eq!(query.find_by_label("First"), Some(first));
    assert_eq!(query.find_by_label("Second"), Some(second));
    assert_eq!((query.bounds(first), query.bounds(second)), (far, near));
    assert_eq!(query.hit_test(overlap), Some(second));
    assert_eq!(harness.pixels()[35 * WIDTH + 60], 0x00c8_0a14);
    harness.click(overlap)?;
    assert_eq!(clicks.get(), Some("Second"));
    harness.advance(Duration::from_secs(1));
    assert!(!harness.run_frame()?);
    Ok(())
}

#[test]
fn spatial_scene_culls_invalid_cards_and_clips_remaining_paint_and_hits() -> TestResult {
    let harness = Harness::new(WINDOW, 1.0, WHITE, Reactive::default(), || {
        Element::column([
            SpatialScene::new("Scene", camera(), VIEWPORT)
                .with_item(
                    "partial",
                    [3.6, 0.0, 6.0],
                    [160.0, 160.0],
                    Element::button("Partial", || {}).background(Rgba::new(RED, 255)),
                )
                .with_item(
                    "behind",
                    [0.0, 0.0, 12.0],
                    [160.0, 160.0],
                    Element::text("Behind"),
                )
                .with_item(
                    "offscreen",
                    [100.0, 0.0, 6.0],
                    [160.0, 160.0],
                    Element::text("Offscreen"),
                )
                .with_item(
                    "invalid",
                    [0.0, 0.0, 6.0],
                    [f32::NAN, 160.0],
                    Element::text("Invalid"),
                )
                .view(&UiConfig::default()),
            SpatialScene::new("Empty", camera(), [f32::NAN, 100.0])
                .with_item(
                    "absent",
                    [0.0, 0.0, 6.0],
                    [160.0, 160.0],
                    Element::text("Absent"),
                )
                .view(&UiConfig::default()),
        ])
    })?;
    let query = harness.query()?;
    let partial = query
        .find_by_label("Partial")
        .ok_or("partially clipped card")?;
    for label in ["Behind", "Offscreen", "Invalid", "Absent"] {
        assert!(query.find_by_label(label).is_none(), "mounted {label}");
    }
    assert_eq!(query.hit_test(Point::new(150.0, 34.0)), Some(partial));
    assert_ne!(query.hit_test(Point::new(170.0, 34.0)), Some(partial));
    assert_eq!(harness.pixels()[34 * WIDTH + 150], 0x00c8_0a14);
    assert_eq!(harness.pixels()[34 * WIDTH + 170], 0x00ff_ffff);
    Ok(())
}
