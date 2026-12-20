//! Window registry invariants independent of the native event loop.

extern crate apex as apex_desktop;
use std::time::{Duration, Instant};

use apex_desktop::platform::WindowSlotTracker;

#[test]
fn rebinding_a_slot_removes_both_old_reverse_mappings() {
    let mut windows = WindowSlotTracker::default();
    let first = windows.allocate_id();
    let second = windows.allocate_id();
    assert_eq!((first, second), (1, 2));
    windows.register(first, 100);
    windows.register(second, 200);
    windows.register(first, 200);
    windows.register(first, 200);
    assert_eq!(windows.len(), 1);
    assert_eq!(windows.remove_by_native(100), None);
    assert_eq!(windows.remove_by_logical(second), None);
    assert_eq!(windows.remove_by_logical(first), Some(200));
    assert_eq!(windows.remove_by_native(200), None);
    assert!(windows.is_empty());
}

#[test]
fn deadlines_ignore_inactive_windows_and_support_empty_loops() {
    let now = Instant::now();
    let later = now + Duration::from_millis(15);
    assert_eq!(WindowSlotTracker::earliest_deadline([None, None]), None);
    assert_eq!(
        WindowSlotTracker::earliest_deadline([Some(later), None, Some(now)]),
        Some(now)
    );
}
