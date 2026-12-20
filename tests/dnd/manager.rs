use apex::runtime::dnd::{
    Activation, DndManager, DragPayload, DragSource, DragStatus, DropTarget, KeyboardDragKey,
};
use apex::runtime::{Point, Rect};
use std::time::{Duration, Instant};

#[test]
fn removed_and_disabled_sources_pending_release_and_invalid_handles_are_safe()
-> Result<(), Box<dyn std::error::Error>> {
    let now = Instant::now();
    let rect = Rect::from_xywh(0.0, 0.0, 20.0, 20.0).ok_or("rect")?;
    let mut manager = DndManager::new();
    assert!(!manager.pointer_down(1, Point::default(), now));
    manager.pointer_move(Point::default(), now);
    assert!(manager.pointer_up(now, false).is_none());
    manager.cancel(now, false);
    let source = DragSource::new(1, rect, DragPayload::new("card", "card"));
    manager
        .registry_mut()
        .register_source(source.clone().with_disabled(true));
    assert!(!manager.pointer_down(1, Point::default(), now));
    assert!(
        manager
            .keyboard_event(1, KeyboardDragKey::StartOrDrop, now, false)
            .is_none()
    );
    manager
        .registry_mut()
        .register_source(source.clone().with_handle(rect));
    assert!(!manager.pointer_down(1, Point::new(50.0, 50.0), now));
    assert!(manager.pointer_down(1, Point::default(), now));
    assert_eq!(manager.operation().status(), DragStatus::Pending);
    manager.pointer_move(Point::new(1.0, 0.0), now);
    assert_eq!(manager.operation().status(), DragStatus::Pending);
    assert!(manager.pointer_up(now, false).is_none());
    assert!(manager.pointer_down(1, Point::default(), now));
    manager.registry_mut().unregister_source(1);
    manager.pointer_move(Point::new(20.0, 0.0), now);
    assert_eq!(manager.operation().status(), DragStatus::Idle);
    manager
        .registry_mut()
        .register_source(source.with_activation(Activation::Delay {
            millis: 100,
            tolerance: 2.0,
        }));
    assert!(manager.pointer_down(1, Point::default(), now));
    manager.pointer_move(Point::new(3.0, 0.0), now);
    assert_eq!(manager.operation().status(), DragStatus::Idle);
    Ok(())
}

#[test]
fn keyboard_drag_moves_in_all_directions_and_drops_once() -> Result<(), Box<dyn std::error::Error>>
{
    let now = Instant::now();
    let rect = Rect::from_xywh(0.0, 0.0, 20.0, 20.0).ok_or("rect")?;
    let mut manager = DndManager::new();
    manager.registry_mut().register_source(DragSource::new(
        1,
        rect,
        DragPayload::new("card", "value"),
    ));
    manager
        .registry_mut()
        .register_target(DropTarget::new(2, rect));
    assert!(
        manager
            .keyboard_event(999, KeyboardDragKey::StartOrDrop, now, false)
            .is_none()
    );
    assert!(
        manager
            .keyboard_event(1, KeyboardDragKey::Up, now, false)
            .is_none()
    );
    manager.keyboard_event(1, KeyboardDragKey::StartOrDrop, now, false);
    for key in [
        KeyboardDragKey::Up,
        KeyboardDragKey::Down,
        KeyboardDragKey::Left,
        KeyboardDragKey::Right,
    ] {
        assert!(manager.keyboard_event(1, key, now, false).is_none());
    }
    assert_eq!(manager.operation().delta(), Point::default());
    let outcome = manager
        .keyboard_event(1, KeyboardDragKey::StartOrDrop, now, false)
        .ok_or("drop")?;
    assert_eq!(
        (
            outcome.source_id(),
            outcome.target_id(),
            outcome.payload().value()
        ),
        (1, 2, "value")
    );
    assert!(manager.pointer_up(now, false).is_none());
    assert!(manager.feedback().is_settling());
    manager
        .feedback_mut()
        .tick(now + Duration::from_millis(200));
    assert!(!manager.feedback().is_settling());
    manager.keyboard_event(1, KeyboardDragKey::StartOrDrop, now, false);
    manager.keyboard_event(1, KeyboardDragKey::Cancel, now, true);
    assert_eq!(manager.operation().status(), DragStatus::Idle);
    assert_eq!(manager.feedback().translate(), Point::default());
    Ok(())
}
