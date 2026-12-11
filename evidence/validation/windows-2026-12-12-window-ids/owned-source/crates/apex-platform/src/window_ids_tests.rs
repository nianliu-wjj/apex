use super::{DispatchError, WindowIds, WindowSlotTracker, reserve_open};
use std::collections::HashSet;
use std::sync::{Arc, Barrier, Mutex};

#[test]
fn initial_ids_are_reserved_and_duplicates_keep_one_identity() {
    let ids = Mutex::new(WindowIds::initial([0, 5, 5]));
    let calls = std::cell::Cell::new(0);
    assert_eq!(
        reserve_open(&ids, Some(5), |_| {
            calls.set(calls.get() + 1);
            Ok(())
        }),
        Err(DispatchError::WindowIdInUse(5))
    );
    assert_eq!(calls.get(), 0);
    assert_eq!(reserve_open(&ids, None, |_| Ok(())), Ok(6));
    let state = ids.lock().unwrap_or_else(|error| error.into_inner());
    assert_eq!(state.reserved, HashSet::from([0, 5, 6]));
    assert_eq!(state.next, Some(7));
}

#[test]
fn automatic_max_is_accepted_once_without_zero_or_wrap() {
    let ids = Mutex::new(WindowIds {
        next: Some(u64::MAX - 1),
        reserved: HashSet::new(),
        closed: false,
    });
    let accepted = std::cell::RefCell::new(Vec::new());
    for expected in [u64::MAX - 1, u64::MAX] {
        assert_eq!(
            reserve_open(&ids, None, |id| {
                accepted.borrow_mut().push(id);
                Ok(())
            }),
            Ok(expected)
        );
    }
    assert_eq!(
        reserve_open(&ids, None, |id| {
            accepted.borrow_mut().push(id);
            Ok(())
        }),
        Err(DispatchError::WindowIdExhausted)
    );
    assert_eq!(&*accepted.borrow(), &[u64::MAX - 1, u64::MAX]);
    assert_eq!(
        ids.lock().unwrap_or_else(|error| error.into_inner()).next,
        None
    );
}

#[test]
fn initial_max_exhausts_auto_but_closed_explicit_max_can_reopen() {
    let ids = Mutex::new(WindowIds::initial([2, u64::MAX]));
    assert_eq!(
        reserve_open(&ids, None, |_| Ok(())),
        Err(DispatchError::WindowIdExhausted)
    );
    assert_eq!(
        reserve_open(&ids, Some(u64::MAX), |_| Ok(())),
        Err(DispatchError::WindowIdInUse(u64::MAX))
    );
    ids.lock()
        .unwrap_or_else(|error| error.into_inner())
        .reserved
        .remove(&u64::MAX);
    assert_eq!(reserve_open(&ids, Some(u64::MAX), |_| Ok(())), Ok(u64::MAX));
    assert_eq!(
        reserve_open(&ids, None, |_| Ok(())),
        Err(DispatchError::WindowIdExhausted)
    );
    assert_eq!(reserve_open(&ids, Some(0), |_| Ok(())), Ok(0));
}

#[test]
fn explicit_and_auto_requests_share_one_monotonic_reservation_space() {
    let ids = Mutex::new(WindowIds::initial([]));
    assert_eq!(reserve_open(&ids, Some(9), |_| Ok(())), Ok(9));
    assert_eq!(reserve_open(&ids, None, |_| Ok(())), Ok(10));
    assert_eq!(
        reserve_open(&ids, Some(10), |_| Ok(())),
        Err(DispatchError::WindowIdInUse(10))
    );
    assert_eq!(reserve_open(&ids, Some(0), |_| Ok(())), Ok(0));
    assert_eq!(reserve_open(&ids, None, |_| Ok(())), Ok(11));
}

#[test]
fn rejected_queue_transactions_leave_every_state_field_unchanged() {
    for requested in [None, Some(99), Some(u64::MAX)] {
        for failure in [DispatchError::Full, DispatchError::Closed] {
            let ids = Mutex::new(WindowIds::initial([3]));
            let before = ids
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone();
            let expected = if failure == DispatchError::Full {
                DispatchError::Full
            } else {
                DispatchError::Closed
            };
            assert_eq!(
                reserve_open(&ids, requested, |_| Err(failure)),
                Err(expected)
            );
            assert_eq!(
                *ids.lock().unwrap_or_else(|error| error.into_inner()),
                before
            );
            assert_eq!(reserve_open(&ids, None, |_| Ok(())), Ok(4));
        }
    }
}

#[test]
fn auto_explicit_race_never_enqueues_the_same_id_twice() -> Result<(), Box<dyn std::error::Error>> {
    let ids = Arc::new(Mutex::new(WindowIds::initial([8])));
    let accepted = Arc::new(Mutex::new(Vec::new()));
    let start = Arc::new(Barrier::new(3));
    let mut handles = Vec::new();
    for requested in [None, Some(9)] {
        let ids = Arc::clone(&ids);
        let accepted = Arc::clone(&accepted);
        let start = Arc::clone(&start);
        handles.push(std::thread::spawn(move || {
            start.wait();
            reserve_open(&ids, requested, |id| {
                accepted
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .push(id);
                Ok(())
            })
        }));
    }
    start.wait();
    let auto = handles.remove(0).join().map_err(|_| "auto worker failed")?;
    let explicit = handles
        .remove(0)
        .join()
        .map_err(|_| "explicit worker failed")?;
    assert!(
        (auto == Ok(9) && explicit == Err(DispatchError::WindowIdInUse(9)))
            || (auto == Ok(10) && explicit == Ok(9))
    );
    let accepted = accepted.lock().unwrap_or_else(|error| error.into_inner());
    assert_eq!(
        accepted.iter().copied().collect::<HashSet<_>>().len(),
        accepted.len()
    );
    assert!(accepted.iter().all(|id| matches!(*id, 9 | 10)));
    Ok(())
}

#[test]
fn simultaneous_explicit_requests_reserve_only_one_pending_slot()
-> Result<(), Box<dyn std::error::Error>> {
    let ids = Arc::new(Mutex::new(WindowIds::initial([])));
    let accepted = Arc::new(Mutex::new(0));
    let start = Arc::new(Barrier::new(9));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let ids = Arc::clone(&ids);
        let accepted = Arc::clone(&accepted);
        let start = Arc::clone(&start);
        handles.push(std::thread::spawn(move || {
            start.wait();
            reserve_open(&ids, Some(42), |_| {
                *accepted.lock().unwrap_or_else(|error| error.into_inner()) += 1;
                Ok(())
            })
        }));
    }
    start.wait();
    let mut successes = 0;
    for handle in handles {
        match handle.join().map_err(|_| "explicit worker failed")? {
            Ok(42) => successes += 1,
            Err(DispatchError::WindowIdInUse(42)) => {}
            other => assert_eq!(other, Ok(42)),
        }
    }
    assert_eq!(successes, 1);
    assert_eq!(
        *accepted.lock().unwrap_or_else(|error| error.into_inner()),
        1
    );
    Ok(())
}

#[test]
fn concurrent_auto_requests_have_unique_nonzero_ids() -> Result<(), Box<dyn std::error::Error>> {
    let ids = Arc::new(Mutex::new(WindowIds::initial([])));
    let start = Arc::new(Barrier::new(9));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let ids = Arc::clone(&ids);
        let start = Arc::clone(&start);
        handles.push(std::thread::spawn(move || {
            start.wait();
            (0..8)
                .map(|_| reserve_open(&ids, None, |_| Ok(())))
                .collect::<Vec<_>>()
        }));
    }
    start.wait();
    let mut assigned = HashSet::new();
    for handle in handles {
        for result in handle.join().map_err(|_| "auto worker failed")? {
            assert!(assigned.insert(result?));
        }
    }
    assert_eq!(assigned, (1..=64).collect::<HashSet<_>>());
    assert_eq!(
        ids.lock().unwrap_or_else(|error| error.into_inner()).next,
        Some(65)
    );
    Ok(())
}

#[test]
fn native_release_allows_explicit_reuse_without_rewinding_auto() {
    let ids = Mutex::new(WindowIds::initial([2]));
    assert_eq!(reserve_open(&ids, Some(8), |_| Ok(())), Ok(8));
    ids.lock()
        .unwrap_or_else(|error| error.into_inner())
        .reserved
        .remove(&8);
    assert_eq!(reserve_open(&ids, Some(8), |_| Ok(())), Ok(8));
    assert_eq!(reserve_open(&ids, None, |_| Ok(())), Ok(9));
}

#[test]
fn shutdown_clears_reservations_and_closed_precedes_other_errors() {
    let ids = Mutex::new(WindowIds::initial([u64::MAX]));
    {
        let mut state = ids.lock().unwrap_or_else(|error| error.into_inner());
        state.shutdown();
        state.shutdown();
        assert!(state.reserved.is_empty());
    }
    let calls = std::cell::Cell::new(0);
    for requested in [None, Some(u64::MAX), Some(1)] {
        assert_eq!(
            reserve_open(&ids, requested, |_| {
                calls.set(calls.get() + 1);
                Ok(())
            }),
            Err(DispatchError::Closed)
        );
    }
    assert_eq!(calls.get(), 0);
}

#[test]
fn dispatch_error_display_keeps_old_messages_and_identifies_new_errors() {
    assert_eq!(
        DispatchError::Closed.to_string(),
        "The desktop event loop is closed."
    );
    assert_eq!(
        DispatchError::Full.to_string(),
        "The desktop dispatch queue is full."
    );
    assert_eq!(
        DispatchError::WindowIdExhausted.to_string(),
        "Automatic logical window IDs are exhausted."
    );
    assert_eq!(
        DispatchError::WindowIdInUse(42).to_string(),
        "Logical window ID 42 is already pending or live."
    );
}

#[test]
fn legacy_tracker_retains_its_documented_saturating_api() {
    let mut tracker = WindowSlotTracker {
        next_id: u64::MAX - 1,
        ..WindowSlotTracker::default()
    };
    assert_eq!(tracker.allocate_id(), u64::MAX);
    assert_eq!(tracker.allocate_id(), u64::MAX);
}
