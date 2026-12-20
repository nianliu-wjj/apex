//! Metric limits, narrow displays and contour hit testing.

extern crate apex as apex_base;
extern crate apex as apex_desktop;
use apex_base::core::{Point, Rect};
use apex_desktop::macos::{NotchMetrics, compute_notch_geometry};
use apex_desktop::platform::ScreenInfo;

#[test]
fn metrics_clamp_authored_dimensions_and_zoom() {
    let small = NotchMetrics::new(-1.0, 0.0, 0.0).with_zoom(0.0);
    assert_eq!(
        (
            small.ear_width(),
            small.open_width(),
            small.open_height(),
            small.zoom()
        ),
        (0.0, 220.0, 80.0, 0.5)
    );
    let large = NotchMetrics::new(1000.0, 2000.0, 1000.0).with_zoom(10.0);
    assert_eq!(
        (
            large.ear_width(),
            large.open_width(),
            large.open_height(),
            large.zoom()
        ),
        (240.0, 1200.0, 640.0, 2.5)
    );
}

#[test]
fn narrow_display_rejects_geometry_and_valid_contours_retain_topology()
-> Result<(), Box<dyn std::error::Error>> {
    let small = Rect::from_xywh(0.0, 0.0, 10.0, 800.0).ok_or("narrow")?;
    let screen = ScreenInfo::new(1, "Tiny", small, small, 1.0, 0.0, None, None);
    assert!(compute_notch_geometry(&screen, NotchMetrics::default()).is_none());
    let frame = Rect::from_xywh(100.0, 200.0, 1000.0, 800.0).ok_or("screen")?;
    let screen = ScreenInfo::new(2, "External", frame, frame, 1.0, 0.0, None, None);
    let geometry = compute_notch_geometry(&screen, NotchMetrics::default()).ok_or("geometry")?;
    assert!(geometry.hovered().size()[0] >= geometry.closed().size()[0]);
    assert!(geometry.canvas().size()[0] > geometry.open().size()[0]);
    let closed = geometry.contour_at(0.0, 0.0);
    for (hover, open) in [(0.5, 0.0), (1.0, 1.0), (1.05, 1.1)] {
        let contour = geometry.contour_at(hover, open);
        assert_eq!(contour.verbs().len(), closed.verbs().len());
        assert!(contour.flatten(0.5).len() > contour.verbs().len());
        let [l, t, r, b] = contour.bounds().edges();
        assert!(contour.contains(Point::new(
            f64::from((l + r) / 2.0),
            f64::from((t + b) / 2.0)
        )));
        assert!(!contour.contains(Point::new(-100.0, -100.0)));
    }
    Ok(())
}
