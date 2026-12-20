//! Tests for M5 runtime infrastructure: Owner-bound TaskScope cancellation/generations and hot-reload snapshots.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use apex::runtime::{
    AppSnapshot, Color, ColorToken, Owner, TaskError, TaskScope, Theme, WindowSnapshot,
    parse_hot_theme_overrides,
};

#[test]
fn task_scope_cancels_on_owner_dispose_and_discards_stale_generations()
-> Result<(), Box<dyn std::error::Error>> {
    let owner = Owner::default();
    let scope = TaskScope::<String>::new(&owner, 8)?;

    let seen_cancel = Arc::new(AtomicBool::new(false));
    let seen_cancel_worker = Arc::clone(&seen_cancel);

    // Spawn a task in generation 1, then immediately bump generation to 2 before it finishes.
    scope.spawn_io("stale-search", move |_token| {
        thread::sleep(Duration::from_millis(15));
        Some(String::from("old-result"))
    })?;
    let next_gen = scope.bump_generation();
    assert_eq!(next_gen, 2);

    scope.spawn_io("fresh-search", move |_token| {
        Some(String::from("new-result"))
    })?;
    thread::sleep(Duration::from_millis(40));

    let ready = scope.drain_ready(16);
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].value(), "new-result");
    assert_eq!(scope.stale_discarded_count(), 1);

    // Spawning a long task and disposing the Owner propagates cooperative cancellation.
    let started = Arc::new(AtomicBool::new(false));
    let started_worker = Arc::clone(&started);
    scope.spawn_io("cancellable", move |token| {
        started_worker.store(true, Ordering::Release);
        for _ in 0..200 {
            if token.is_cancelled() {
                seen_cancel_worker.store(true, Ordering::Release);
                return None;
            }
            thread::sleep(Duration::from_millis(2));
        }
        Some(String::from("never"))
    })?;

    for _ in 0..100 {
        if started.load(Ordering::Acquire) {
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    assert!(started.load(Ordering::Acquire));

    owner.dispose();
    for _ in 0..100 {
        if seen_cancel.load(Ordering::Acquire) {
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    assert!(seen_cancel.load(Ordering::Acquire));
    assert!(matches!(
        scope.spawn_io("after-dispose", |_| Some(String::new())),
        Err(TaskError::Cancelled)
    ));
    Ok(())
}

#[test]
fn hot_reload_snapshot_roundtrips_and_theme_overrides_hot_update()
-> Result<(), Box<dyn std::error::Error>> {
    let mut snap = AppSnapshot::new();
    snap.push_window(WindowSnapshot::new(
        "main",
        "Apex Editor\tMain",
        1280,
        720,
        40,
        20,
    ));
    snap.insert_store("editor.tab", "README.md\nline2");
    snap.push_route("/workspace/docs");

    let wire = snap.encode();
    let decoded = AppSnapshot::decode(&wire)?;
    assert_eq!(decoded, snap);

    let updated = parse_hot_theme_overrides(
        Theme::LIGHT,
        "# live palette override\naction = #FF5500\ncanvas = #101418\n",
    )?;
    assert_eq!(updated.color(ColorToken::Action), Color::rgb(255, 85, 0));
    assert_eq!(updated.color(ColorToken::Canvas), Color::rgb(16, 20, 24));
    Ok(())
}
