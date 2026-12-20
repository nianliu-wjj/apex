//! A current frame is resolved before it becomes a successfully presented history entry.

extern crate apex as apex_base;
use apex_base::core::Rect;
use apex_base::scene::{DamageTracker, MultiBufferDamage};

fn damage(x: f32) -> Result<DamageTracker, Box<dyn std::error::Error>> {
    let mut tracker = DamageTracker::default();
    tracker.record_change(
        Some(Rect::from_xywh(x, 0.0, 16.0, 16.0).ok_or("rect")?),
        None,
        0.0,
    );
    Ok(tracker)
}

#[test]
fn current_and_four_missed_frames_include_empty_successful_frames()
-> Result<(), Box<dyn std::error::Error>> {
    let mut history = MultiBufferDamage::new(4);
    let a = damage(0.0)?;
    let b = damage(64.0)?;
    let current = damage(128.0)?;
    history.record_presented_frame(&a);
    history.record_presented_frame(&b);
    assert_eq!(
        history.resolve_with_current(&current, 1).rects(),
        current.rects()
    );
    assert_eq!(history.resolve_with_current(&current, 3).rects().len(), 3);
    assert!(history.resolve_with_current(&current, 4).is_full_redraw());
    // Read-only resolution must not accidentally record the unpresented current frame.
    assert_eq!(history.resolve_for_age(2).rects().len(), 2);
    history.record_presented_frame(&DamageTracker::default());
    let aged = history.resolve_with_current(&current, 4);
    assert!(!aged.is_full_redraw());
    assert_eq!(
        aged.rects().len(),
        3,
        "age four needs exactly three completed frames"
    );
    assert!(history.resolve_with_current(&current, 0).is_full_redraw());
    assert!(history.resolve_with_current(&current, 5).is_full_redraw());
    history.record_presented_frame(&DamageTracker::default());
    let aged = history.resolve_with_current(&current, 5);
    assert!(
        !aged.is_full_redraw(),
        "age five needs four completed frames"
    );
    assert_eq!(aged.rects().len(), 3);
    assert_eq!(history.resolve_for_age(4).rects().len(), 2);
    assert!(history.resolve_with_current(&current, 6).is_full_redraw());
    assert!(
        history
            .resolve_with_current(&current, usize::MAX)
            .is_full_redraw()
    );
    // The oldest entry expires only when another successful frame is recorded.
    history.record_presented_frame(&DamageTracker::default());
    let aged = history.resolve_with_current(&current, 5);
    assert!(!aged.is_full_redraw());
    assert_eq!(aged.rects().len(), 2);
    assert!(history.resolve_with_current(&current, 6).is_full_redraw());
    Ok(())
}

#[test]
fn current_full_and_historical_full_propagate_without_a_hash()
-> Result<(), Box<dyn std::error::Error>> {
    let mut history = MultiBufferDamage::new(3);
    let empty = DamageTracker::default();
    let mut full = DamageTracker::default();
    full.mark_full();
    assert!(history.resolve_with_current(&full, 1).is_full_redraw());
    history.record_presented_frame(&full);
    assert!(history.resolve_with_current(&empty, 2).is_full_redraw());
    assert!(!history.resolve_with_current(&empty, 1).is_full_redraw());
    history.record_presented_frame(&empty);
    history.record_presented_frame(&empty);
    assert!(!history.resolve_with_current(&empty, 3).is_full_redraw());
    assert!(history.resolve_with_current(&empty, 4).is_full_redraw());
    history.record_presented_frame(&empty);
    assert!(!history.resolve_with_current(&empty, 4).is_full_redraw());
    let mut one = MultiBufferDamage::new(0);
    one.record_presented_frame(&damage(0.0)?);
    assert!(!one.resolve_with_current(&empty, 1).is_full_redraw());
    assert_eq!(
        one.resolve_with_current(&empty, 2).rects(),
        damage(0.0)?.rects()
    );
    assert!(one.resolve_with_current(&empty, 3).is_full_redraw());
    Ok(())
}

#[test]
fn legacy_commit_skip_and_resolve_keep_their_original_semantics()
-> Result<(), Box<dyn std::error::Error>> {
    let mut history = MultiBufferDamage::new(3);
    let dirty = damage(0.0)?;
    let empty = DamageTracker::default();
    assert!(history.commit_frame(&dirty, 7));
    assert!(!history.commit_frame(&empty, 7));
    assert!(history.resolve_for_age(2).is_full_redraw());
    history.record_presented_frame(&empty);
    // A real successful frame clears an old hash identity; it is not an unchanged hash skip.
    assert!(history.commit_frame(&empty, 7));
    assert!(!history.commit_frame(&empty, 7));
    let aged = history.resolve_for_age(3);
    assert!(!aged.is_full_redraw());
    assert_eq!(aged.rects(), dirty.rects());
    Ok(())
}
