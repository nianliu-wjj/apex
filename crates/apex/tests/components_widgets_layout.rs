//! Resizable pane and toast queue lifecycle boundaries.

use apex::components::widgets::{ResizableModel, ToastState, Variant};

#[test]
fn resizable_drag_clamps_ratios_and_rejects_invalid_motion() {
    let mut model = ResizableModel::new(0.5, 0.2, 0.8);
    assert_eq!(model.split_extents(100.0, 10.0), (45.0, 45.0));
    for (delta, extent) in [(f32::NAN, 100.0), (10.0, f32::INFINITY), (10.0, 1.0)] {
        model.drag_by(delta, extent);
    }
    assert_eq!(model.ratio(), 0.5);
    model.drag_by(1000.0, 100.0);
    assert_eq!(model.ratio(), 0.8);
    model.drag_by(-1000.0, 100.0);
    assert_eq!(model.ratio(), 0.2);
    assert_eq!(model.split_extents(1.0, 10.0), (0.0, 0.0));
    assert_eq!(ResizableModel::new(-1.0, -1.0, 2.0).ratio(), 0.05);
}

#[test]
fn toast_queue_evicts_oldest_and_expires_at_exact_deadline() {
    let mut state = ToastState::new(0);
    assert!(state.is_empty());
    let first = state.push("first", Variant::Success, 0);
    assert_eq!(state.len(), 1);
    assert_eq!(state.items()[0].remaining_ms(), 1);
    let second = state.push("second", Variant::Danger, 10);
    assert!(second > first);
    assert!(!state.dismiss(first));
    assert_eq!(state.items()[0].id(), second);
    assert_eq!(state.items()[0].message(), "second");
    assert_eq!(state.items()[0].variant(), Variant::Danger);
    state.tick(9);
    assert_eq!(state.items()[0].remaining_ms(), 1);
    state.tick(1);
    assert!(state.is_empty());
    let id = state.push("third", Variant::Primary, 10);
    assert!(state.dismiss(id));
    assert!(!state.dismiss(id));
    state.push("fourth", Variant::Primary, 10);
    state.tick(u64::MAX);
    assert!(state.is_empty());
}
