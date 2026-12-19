use apex::runtime::dnd::{DragModifier, apply_modifiers};
use apex::runtime::{Point, Rect};

#[test]
fn modifiers_apply_in_order_and_invalid_grid_steps_leave_delta_unchanged()
-> Result<(), Box<dyn std::error::Error>> {
    let source = Rect::from_xywh(10.0, 10.0, 20.0, 20.0).ok_or("source")?;
    let delta = Point::new(16.0, -16.0);
    assert_eq!(apply_modifiers(delta, source, &[]), delta);
    assert_eq!(
        apply_modifiers(delta, source, &[DragModifier::AxisLockX]),
        Point::new(16.0, 0.0)
    );
    assert_eq!(
        apply_modifiers(delta, source, &[DragModifier::AxisLockY]),
        Point::new(0.0, -16.0)
    );
    assert_eq!(
        apply_modifiers(delta, source, &[DragModifier::SnapGrid(10.0)]),
        Point::new(20.0, -20.0)
    );
    for step in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(
            apply_modifiers(delta, source, &[DragModifier::SnapGrid(step)]),
            delta
        );
    }
    let bounds = Rect::from_xywh(0.0, 0.0, 40.0, 40.0).ok_or("bounds")?;
    assert_eq!(
        apply_modifiers(delta, source, &[DragModifier::RestrictToBounds(bounds)]),
        Point::new(10.0, -10.0)
    );
    let tiny = Rect::from_xywh(0.0, 0.0, 5.0, 5.0).ok_or("tiny")?;
    assert_eq!(
        apply_modifiers(delta, source, &[DragModifier::RestrictToBounds(tiny)]),
        Point::new(-10.0, -10.0)
    );
    Ok(())
}
