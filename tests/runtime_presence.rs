//! Reversible enter/exit progress and keyed mounting behavior.

use std::time::{Duration, Instant};

use apex::runtime::{Presence, PresenceList};

#[test]
fn transition_reverses_from_current_progress_and_ignores_backwards_time() {
    let now = Instant::now();
    let mut presence = Presence::new(false, Duration::from_millis(100));
    assert!(!presence.is_present());
    presence.show(true, now, false);
    assert!(presence.is_present());
    assert_eq!(presence.tick(now + Duration::from_millis(25)), 0.25);
    assert_eq!(presence.tick(now), 0.25);
    presence.show(false, now, false);
    assert!(presence.is_running());
    assert_eq!(presence.tick(now + Duration::from_millis(50)), 0.0);
    assert!(!presence.is_present());
    assert!(!presence.is_running());
    presence.show(true, now, true);
    assert_eq!(presence.tick(now), 1.0);
    assert!(!presence.is_running());
}

#[test]
fn zero_duration_presence_settles_without_animation() {
    let now = Instant::now();
    let mut presence = Presence::new(true, Duration::ZERO);
    assert_eq!(presence.tick(now), 1.0);
    presence.show(false, now, false);
    assert_eq!(presence.tick(now), 0.0);
    assert!(!presence.is_running());
    assert!(!presence.is_present());
}

#[test]
fn keyed_exit_can_be_reversed_and_duplicate_keys_mount_once() {
    let now = Instant::now();
    let mut list = PresenceList::new(Duration::from_millis(100));
    list.sync_keys(["a", "a", "b"], now, false);
    assert_eq!(list.mounted_keys(), ["a", "b"]);
    assert_eq!(list.progress_of("missing"), None);
    assert!(!list.is_running());
    list.sync_keys(["b"], now, false);
    list.tick(now + Duration::from_millis(40));
    assert_eq!(list.progress_of("a"), Some(0.6));
    list.sync_keys(["a", "b"], now + Duration::from_millis(40), false);
    list.tick(now + Duration::from_millis(80));
    assert_eq!(list.progress_of("a"), Some(1.0));
    assert!(!list.is_running());
    list.sync_keys(["b"], now + Duration::from_millis(80), true);
    assert_eq!(list.mounted_keys(), ["b"]);
    list.sync_keys([], now, true);
    assert!(list.mounted_keys().is_empty());
}

#[test]
fn zero_duration_keyed_exit_unmounts_immediately() {
    let now = Instant::now();
    let mut list = PresenceList::new(Duration::ZERO);
    list.sync_keys(["a"], now, false);
    assert_eq!(list.progress_of("a"), Some(1.0));
    list.sync_keys([], now, false);
    assert!(list.mounted_keys().is_empty());
}
