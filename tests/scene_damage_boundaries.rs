//! Empty damage and invalid shadow-radius normalization.

extern crate apex as apex_base;
use apex_base::core::Rect;
use apex_base::scene::{DamageTracker, DirtyFlags};

#[test]
fn empty_changes_full_redraw_and_invalid_expansion_are_stable()
-> Result<(), Box<dyn std::error::Error>> {
    assert!(DirtyFlags::NONE.is_empty());
    let flags = DirtyFlags::STYLE
        .union(DirtyFlags::PAINT)
        .union(DirtyFlags::CHILD_NEEDS_PAINT);
    assert!(flags.contains(DirtyFlags::STYLE));
    assert!(!flags.contains(DirtyFlags::LAYOUT));
    let bounds = Rect::from_xywh(1.0, 1.0, 2.0, 2.0).ok_or("bounds")?;
    for radius in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let mut tracker = DamageTracker::default();
        tracker.record_change(None, None, radius);
        assert!(tracker.rects().is_empty());
        tracker.record_change(Some(bounds), None, radius);
        assert_eq!(tracker.rects()[0].edges(), [0.0, 0.0, 16.0, 16.0]);
        tracker.mark_full();
        tracker.record_change(None, Some(bounds), radius);
        assert!(tracker.is_full_redraw());
        assert!(tracker.rects().is_empty());
        tracker.clear();
        assert!(!tracker.is_full_redraw());
    }
    Ok(())
}
