//! Integration tests for Notch geometry, single-topology Bezier contour, spring controller,
//! progressive blur, and graceful backdrop material degradation.

extern crate apex as apex_base;
extern crate apex as apex_desktop;
use apex_base::core::{Point, Rect};
use apex_desktop::macos::{
    MacCapabilities, NotchController, NotchMetrics, NotchMode, NotchState, ResolvedBackdrop,
    compute_notch_geometry, compute_progressive_blur, resolve_backdrop,
};
use apex_desktop::platform::{Backdrop, PollCadence, ScreenInfo};

#[test]
fn notched_display_centers_shell_within_half_point_and_non_notched_degrades_to_capsule()
-> Result<(), Box<dyn std::error::Error>> {
    // MacBook Pro 14" logical geometry: 1512x982, 37pt safe top, 180pt physical camera gap centered at 756pt.
    let frame = Rect::from_xywh(0.0, 0.0, 1512.0, 982.0).ok_or("frame")?;
    let aux_left = Rect::from_xywh(0.0, 0.0, 666.0, 37.0).ok_or("left")?;
    let aux_right = Rect::from_xywh(846.0, 0.0, 666.0, 37.0).ok_or("right")?;
    let notched = ScreenInfo::new(
        1,
        "Built-in Retina",
        frame,
        frame,
        2.0,
        37.0,
        Some(aux_left),
        Some(aux_right),
    );

    let geom = compute_notch_geometry(&notched, NotchMetrics::default()).ok_or("geom")?;
    assert_eq!(geom.mode(), NotchMode::HardwareNotch);
    let gap = geom.camera_gap().ok_or("gap")?;
    let [gl, _, gr, _] = gap.edges();
    let [cl, _, cr, _] = geom.closed().edges();
    let gap_center = (gl + gr) * 0.5;
    let closed_center = (cl + cr) * 0.5;
    assert!((gap_center - closed_center).abs() <= 0.5);

    // Non-notched display automatically becomes FloatingCapsule.
    let plain = ScreenInfo::new(2, "External 4K", frame, frame, 2.0, 0.0, None, None);
    let capsule = compute_notch_geometry(&plain, NotchMetrics::default()).ok_or("capsule")?;
    assert_eq!(capsule.mode(), NotchMode::FloatingCapsule);
    assert!(capsule.camera_gap().is_none());
    Ok(())
}

#[test]
fn controller_keeps_single_topology_toggles_passthrough_and_respects_reduced_motion()
-> Result<(), Box<dyn std::error::Error>> {
    let frame = Rect::from_xywh(0.0, 0.0, 1512.0, 982.0).ok_or("frame")?;
    let aux_left = Rect::from_xywh(0.0, 0.0, 666.0, 37.0).ok_or("left")?;
    let aux_right = Rect::from_xywh(846.0, 0.0, 666.0, 37.0).ok_or("right")?;
    let screen = ScreenInfo::new(
        1,
        "Built-in",
        frame,
        frame,
        2.0,
        37.0,
        Some(aux_left),
        Some(aux_right),
    );
    let geom = compute_notch_geometry(&screen, NotchMetrics::default()).ok_or("geom")?;
    let mut ctrl = NotchController::new(geom.clone());

    let closed_frame = ctrl.tick(0.016, Some(Point::new(10.0, 500.0)));
    assert!(closed_frame.mouse_passthrough());
    assert_eq!(closed_frame.poll_cadence(), PollCadence::Idle);

    // Open with spring physics -> active 16ms polling.
    ctrl.set_state(NotchState::Open);
    let mid_frame = ctrl.tick(0.016, Some(Point::new(756.0, 40.0)));
    assert_eq!(
        mid_frame.contour().verbs().len(),
        closed_frame.contour().verbs().len()
    );
    assert!(mid_frame.is_animating());
    assert_eq!(mid_frame.poll_cadence(), PollCadence::Active);
    assert!(!mid_frame.mouse_passthrough());

    // Reduced motion snaps immediately with zero animation frames.
    ctrl.set_reduced_motion(true);
    let snapped = ctrl.tick(0.016, Some(Point::new(756.0, 150.0)));
    assert!(!snapped.is_animating());
    assert_eq!(snapped.open_progress(), 1.0);
    assert_eq!(snapped.poll_cadence(), PollCadence::Warm);

    let blur = compute_progressive_blur(geom.open(), snapped.open_progress(), 1.0).ok_or("blur")?;
    assert!(blur.blur_radius() > 0.0);
    Ok(())
}

#[test]
fn backdrop_degrades_cleanly_across_os_capabilities_and_reduce_transparency() {
    let modern = MacCapabilities::custom(true, true, true, true, false, false);
    assert_eq!(
        resolve_backdrop(Backdrop::LiquidGlass { clear: true }, modern),
        ResolvedBackdrop::LiquidGlass { clear: true }
    );

    let older_mac = MacCapabilities::custom(true, true, false, true, false, false);
    assert_eq!(
        resolve_backdrop(Backdrop::LiquidGlass { clear: false }, older_mac),
        ResolvedBackdrop::Vibrancy { dark: true }
    );

    let reduced = MacCapabilities::custom(true, true, true, true, true, false);
    assert_eq!(
        resolve_backdrop(Backdrop::Vibrancy { dark: true }, reduced),
        ResolvedBackdrop::SolidFallback
    );

    let non_mac = MacCapabilities::custom(false, false, false, false, false, false);
    assert_eq!(
        resolve_backdrop(Backdrop::Vibrancy { dark: true }, non_mac),
        ResolvedBackdrop::SolidFallback
    );
}
