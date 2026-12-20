//! Lock/unlock behavior, state reversals and geometry changes.

extern crate apex as apex_base;
extern crate apex as apex_desktop;
use apex_base::core::{Point, Rect};
use apex_desktop::macos::{NotchController, NotchMetrics, NotchState, compute_notch_geometry};
use apex_desktop::platform::{PollCadence, ScreenInfo};

#[test]
fn locked_controller_freezes_springs_and_unlock_resumes_until_rest()
-> Result<(), Box<dyn std::error::Error>> {
    let frame = Rect::from_xywh(0.0, 0.0, 1000.0, 800.0).ok_or("screen")?;
    let screen = ScreenInfo::new(1, "External", frame, frame, 1.0, 0.0, None, None);
    let geometry = compute_notch_geometry(&screen, NotchMetrics::default()).ok_or("geometry")?;
    let mut controller = NotchController::new(geometry.clone());
    controller.set_state(NotchState::Hovered);
    controller.set_state(NotchState::Hovered);
    let moving = controller.tick(0.016, None);
    assert!(moving.is_animating());
    assert!(moving.hover_progress() > 0.0);
    controller.set_locked(true);
    let locked = controller.tick(1.0, Some(Point::new(500.0, 20.0)));
    assert_eq!(locked.hover_progress(), moving.hover_progress());
    assert!(!locked.is_animating());
    assert_eq!(locked.poll_cadence(), PollCadence::Idle);
    controller.set_locked(false);
    for _ in 0..240 {
        controller.tick(0.016, None);
    }
    let settled = controller.tick(0.0, None);
    assert_eq!(settled.hover_progress(), 1.0);
    assert_eq!(settled.open_progress(), 0.0);
    assert!(!settled.is_animating());
    controller.set_state(NotchState::Closed);
    controller.set_reduced_motion(true);
    controller.set_geometry(geometry);
    let closed = controller.tick(-1.0, None);
    assert_eq!(
        (
            closed.state(),
            closed.hover_progress(),
            closed.open_progress()
        ),
        (NotchState::Closed, 0.0, 0.0)
    );
    assert_eq!(closed.poll_cadence(), PollCadence::Idle);
    assert!(closed.mouse_passthrough());
    controller.set_state(NotchState::Open);
    assert_eq!(controller.tick(0.0, None).poll_cadence(), PollCadence::Warm);
    controller.set_reduced_motion(false);
    assert_eq!(
        controller
            .tick(0.0, Some(Point::new(0.0, 120.0)))
            .poll_cadence(),
        PollCadence::Active
    );
    Ok(())
}
