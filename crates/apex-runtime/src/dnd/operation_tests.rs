use super::*;

#[test]
fn operation_tracks_pending_active_and_reset_state() -> Result<(), Box<dyn std::error::Error>> {
    let now = Instant::now();
    let rect = Rect::from_xywh(0.0, 0.0, 20.0, 20.0).ok_or("rect")?;
    let mut operation = DragOperation::default();
    assert_eq!(operation.source(), None);
    assert_eq!(operation.target(), None);
    assert!(!operation.is_dragging());
    assert_eq!(operation.started_at(), None);
    assert_eq!(operation.source_rect(), None);
    assert_eq!(operation.payload(), None);
    operation.begin_pending(
        1,
        rect,
        DragPayload::new("card", "value"),
        Point::new(10.0, 20.0),
        now,
    );
    assert_eq!(operation.status(), DragStatus::Pending);
    assert_eq!(operation.source(), Some(1));
    assert_eq!(operation.origin(), Point::new(10.0, 20.0));
    assert_eq!(operation.position(), operation.origin());
    assert_eq!(operation.started_at(), Some(now));
    assert_eq!(operation.source_rect(), Some(rect));
    assert_eq!(operation.payload().ok_or("payload")?.value(), "value");
    operation.activate();
    operation.set_position(Point::new(20.0, 5.0));
    operation.set_target(Some(2));
    assert!(operation.is_dragging());
    assert_eq!(operation.delta(), Point::new(10.0, -15.0));
    assert_eq!(operation.target(), Some(2));
    operation.status = DragStatus::Dropping;
    assert!(operation.is_dragging());
    operation.reset();
    assert_eq!(operation.status(), DragStatus::Idle);
    assert_eq!(operation.position(), Point::default());
    assert!(!operation.is_dragging());
    Ok(())
}
