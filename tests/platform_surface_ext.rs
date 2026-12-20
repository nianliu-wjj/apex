//! Window styles, screen normalization, notch validation and backdrop masks.

extern crate apex as apex_base;
extern crate apex as apex_desktop;
use std::time::Duration;

use apex_base::core::{Point, Rect};
use apex_desktop::platform::{BackdropMask, PollCadence, ScreenInfo, WindowLevel, WindowStyle};

#[test]
fn every_window_style_option_can_be_overridden_independently() {
    let standard = WindowStyle::standard();
    assert_eq!(standard, WindowStyle::default());
    assert!(
        standard.decorations()
            && standard.has_shadow()
            && standard.resizable()
            && standard.movable()
            && standard.activates_on_click()
    );
    assert!(
        !standard.transparent()
            && !standard.join_all_spaces()
            && !standard.full_screen_auxiliary()
            && !standard.hidden_in_mission_control()
    );
    assert_eq!(standard.level(), WindowLevel::Normal);
    let panel = standard
        .with_decorations(false)
        .with_transparent(true)
        .with_shadow(false)
        .with_resizable(false)
        .with_movable(false)
        .with_level(WindowLevel::Status)
        .with_join_all_spaces(true)
        .with_full_screen_auxiliary(true)
        .with_hidden_in_mission_control(true)
        .with_activates_on_click(false);
    assert_eq!(panel, WindowStyle::notch_panel());
}

#[test]
fn screen_scale_insets_and_backdrop_mask_dimensions_are_normalized()
-> Result<(), Box<dyn std::error::Error>> {
    let frame = Rect::from_xywh(0.0, 0.0, 1000.0, 800.0).ok_or("frame")?;
    for value in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        let screen = ScreenInfo::new(7, "Monitor", frame, frame, value, value, None, None);
        assert_eq!(
            (
                screen.id(),
                screen.name(),
                screen.frame(),
                screen.work_area(),
                screen.scale(),
                screen.safe_area_top()
            ),
            (7, "Monitor", frame, frame, 1.0, 0.0)
        );
        assert!(screen.auxiliary_top_left().is_none());
        assert!(screen.auxiliary_top_right().is_none());
        let mask = BackdropMask::new(vec![Point::new(1.0, 2.0)], 0.0, -5.0, value);
        assert_eq!((mask.width(), mask.height(), mask.scale()), (1.0, 1.0, 1.0));
        assert_eq!(mask.path(), [Point::new(1.0, 2.0)]);
    }
    let mask = BackdropMask::new(vec![], 10.0, 20.0, 2.0);
    assert_eq!(
        (mask.width(), mask.height(), mask.scale()),
        (10.0, 20.0, 2.0)
    );
    assert_eq!(PollCadence::Active.interval(), Duration::from_millis(16));
    assert_eq!(PollCadence::Warm.interval(), Duration::from_millis(40));
    assert_eq!(PollCadence::Idle.interval(), Duration::from_millis(90));
    Ok(())
}

#[test]
fn notch_gap_rejects_missing_misaligned_overlapping_and_outside_safe_regions()
-> Result<(), Box<dyn std::error::Error>> {
    let rect = |x, y, w, h| Rect::from_xywh(x, y, w, h).ok_or("rect");
    let frame = rect(0.0, 0.0, 1000.0, 800.0)?;
    let left = rect(0.0, 0.0, 450.0, 30.0)?;
    let right = rect(550.0, 0.0, 450.0, 30.0)?;
    for (safe, left, right) in [
        (0.0, Some(left), Some(right)),
        (200.0, Some(left), Some(right)),
        (30.0, None, Some(right)),
        (30.0, Some(left), None),
        (30.0, Some(left), Some(rect(550.0, 2.0, 450.0, 30.0)?)),
        (30.0, Some(left), Some(rect(550.0, 0.0, 450.0, 32.0)?)),
        (30.0, Some(left), Some(rect(440.0, 0.0, 500.0, 30.0)?)),
        (30.0, Some(rect(-20.0, 0.0, 10.0, 30.0)?), Some(right)),
        (30.0, Some(left), Some(rect(1010.0, 0.0, 50.0, 30.0)?)),
    ] {
        let screen = ScreenInfo::new(1, "Monitor", frame, frame, 2.0, safe, left, right);
        assert!(screen.detect_notch_gap().is_none());
    }
    let screen = ScreenInfo::new(
        1,
        "Monitor",
        frame,
        frame,
        2.0,
        30.0,
        Some(left),
        Some(right),
    );
    assert_eq!(
        screen.detect_notch_gap().ok_or("gap")?.edges(),
        [450.0, 0.0, 550.0, 30.0]
    );
    Ok(())
}
