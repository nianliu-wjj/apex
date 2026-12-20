use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use super::ExternalEvents;
use crate::runtime::{Owner, Reactive};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn until(mut ready: impl FnMut() -> bool) -> TestResult {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !ready() {
        if Instant::now() >= deadline {
            return Err("bounded worker test timed out".into());
        }
        thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

fn drain(events: &mut ExternalEvents, graph: &Reactive) -> usize {
    events.drain(graph, 64, Instant::now(), Duration::from_secs(1))
}

#[test]
fn before_ready_worker_action_delivers_local_callback_once_on_ui() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let ui_thread = thread::current().id();
    let seen = Rc::new(Cell::new(0));
    let send = events.create_ext_action(&owner, {
        let seen = Rc::clone(&seen);
        move |value: u8| {
            assert_eq!(thread::current().id(), ui_thread);
            seen.set(value);
        }
    });
    thread::spawn(move || send(7))
        .join()
        .map_err(|_| "sender panicked")??;
    assert_eq!(seen.get(), 0);
    assert_eq!(drain(&mut events, &graph), 1);
    assert_eq!(seen.get(), 7);
    assert!(events.callbacks.is_empty());
    assert_eq!(drain(&mut events, &graph), 0);
    Ok(())
}

struct Counted(Arc<AtomicUsize>);
impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn owner_cancel_rejects_late_sender_and_releases_accepted_payload() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let dropped = Arc::new(AtomicUsize::new(0));
    let called = Rc::new(Cell::new(0));
    let mut events = ExternalEvents::default();
    let send = events.create_ext_action(&owner, {
        let called = Rc::clone(&called);
        move |_: Counted| called.set(called.get() + 1)
    });
    assert!(send(Counted(Arc::clone(&dropped))).is_ok());
    owner.dispose();
    assert_eq!(dropped.load(Ordering::Relaxed), 1);
    assert_eq!(drain(&mut events, &graph), 0);
    assert_eq!(called.get(), 0);
    let send = events.create_ext_action(&owner, {
        let called = Rc::clone(&called);
        move |_: Counted| called.set(called.get() + 1)
    });
    assert!(send(Counted(Arc::clone(&dropped))).is_err());
    assert_eq!(dropped.load(Ordering::Relaxed), 2);
    assert_eq!(called.get(), 0);
}

#[test]
fn callback_can_dispose_parent_without_a_live_state_borrow() -> TestResult {
    let graph = Reactive::default();
    let owner = Rc::new(Owner::default());
    let seen = Rc::new(Cell::new(0));
    let mut events = ExternalEvents::default();
    let send = events.create_ext_action(&owner, {
        let (owner, seen) = (Rc::clone(&owner), Rc::clone(&seen));
        move |value: u8| {
            owner.dispose();
            seen.set(value);
        }
    });
    send(9)?;
    assert_eq!(drain(&mut events, &graph), 1);
    assert_eq!(seen.get(), 9);
    assert!(events.callbacks.is_empty());
    Ok(())
}

#[test]
fn zero_budget_preserves_payload_and_one_budget_advances_each_action() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut events = ExternalEvents::default();
    for value in [1, 2] {
        let send = events.create_ext_action(&owner, {
            let seen = Rc::clone(&seen);
            move |value| seen.borrow_mut().push(value)
        });
        send(value)?;
    }
    assert_eq!(
        events.drain(&graph, 0, Instant::now(), Duration::from_secs(1)),
        0
    );
    assert!(seen.borrow().is_empty());
    assert!(events.has_pending());
    assert_eq!(
        events.drain(&graph, 1, Instant::now(), Duration::from_secs(1)),
        1
    );
    assert_eq!(*seen.borrow(), [1]);
    assert!(events.has_pending());
    assert_eq!(
        events.drain(&graph, 1, Instant::now(), Duration::from_secs(1)),
        1
    );
    assert_eq!(*seen.borrow(), [1, 2]);
    assert!(!events.has_pending());
    Ok(())
}

#[derive(Debug)]
struct NonClone(u8);

#[test]
fn channel_preserves_non_clone_non_eq_fifo_and_each_equal_write() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let (sender, receiver) = mpsc::channel();
    let signal = events.create_signal_from_channel(&graph, &owner, receiver)?;
    let seen = Rc::new(RefCell::new(Vec::new()));
    graph.effect(&owner, {
        let (signal, seen) = (signal.clone(), Rc::clone(&seen));
        move || {
            signal.with(|value: &Option<NonClone>| {
                seen.borrow_mut().push(value.as_ref().map(|v| v.0))
            })
        }
    });
    for value in [1, 1, 2] {
        sender.send(NonClone(value))?;
    }
    until(|| {
        drain(&mut events, &graph);
        seen.borrow().len() == 4
    })?;
    assert_eq!(*seen.borrow(), [None, Some(1), Some(1), Some(2)]);
    assert!(signal.try_with(|value| value.is_some()));
    owner.dispose();
    assert!(signal.try_with(|value| value.is_none()));
    Ok(())
}

#[test]
fn disconnect_disposes_created_signal_after_last_value_observers() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let (sender, receiver) = mpsc::channel();
    let signal = events.create_signal_from_channel(&graph, &owner, receiver)?;
    let seen = Rc::new(RefCell::new(Vec::new()));
    graph.effect(&owner, {
        let (signal, seen) = (signal.clone(), Rc::clone(&seen));
        move || seen.borrow_mut().push(signal.get())
    });
    sender.send(4u8)?;
    sender.send(8u8)?;
    drop(sender);
    until(|| {
        drain(&mut events, &graph);
        events.callbacks.is_empty()
    })?;
    assert_eq!(*seen.borrow(), [None, Some(4), Some(8)]);
    assert_eq!(signal.try_get(), None);
    assert!(!graph.has_pending());
    Ok(())
}

#[test]
fn disconnect_closes_update_delivery_without_disposing_existing_writer() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let signal = graph.signal(None);
    let mut events = ExternalEvents::default();
    let (sender, receiver) = mpsc::channel();
    events.update_signal_from_channel(&owner, signal.clone(), receiver)?;
    let seen = Rc::new(RefCell::new(Vec::new()));
    graph.effect(&owner, {
        let (signal, seen) = (signal.clone(), Rc::clone(&seen));
        move || seen.borrow_mut().push(signal.get())
    });
    sender.send(3u8)?;
    sender.send(3u8)?;
    drop(sender);
    until(|| {
        drain(&mut events, &graph);
        events.callbacks.is_empty()
    })?;
    assert_eq!(*seen.borrow(), [None, Some(3), Some(3)]);
    assert_eq!(signal.try_get(), Some(Some(3)));
    signal.set(Some(5));
    let _ = graph.flush(8);
    assert_eq!(seen.borrow().last(), Some(&Some(5)));
    Ok(())
}

#[test]
fn observer_disposal_stops_remaining_channel_values_and_retires_worker() -> TestResult {
    let graph = Reactive::default();
    let owner = Rc::new(Owner::default());
    let signal = graph.signal(None);
    let mut events = ExternalEvents::default();
    let (sender, receiver) = mpsc::channel();
    events.update_signal_from_channel(&owner, signal.clone(), receiver)?;
    graph.effect(&owner, {
        let (signal, owner) = (signal.clone(), Rc::clone(&owner));
        move || {
            if signal.get().is_some() {
                owner.dispose();
            }
        }
    });
    sender.send(1u8)?;
    sender.send(2u8)?;
    until(|| {
        drain(&mut events, &graph);
        events.callbacks.is_empty()
    })?;
    assert_eq!(signal.get(), Some(1));
    until(|| sender.send(9).is_err())?;
    assert_eq!(signal.get(), Some(1));
    Ok(())
}

#[test]
fn already_disposed_owner_closes_input_without_a_worker() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    owner.dispose();
    let mut events = ExternalEvents::default();
    let (sender, receiver) = mpsc::channel();
    let signal = events.create_signal_from_channel(&graph, &owner, receiver)?;
    assert!(sender.send(1u8).is_err());
    assert_eq!(signal.try_get(), None);
    assert!(events.callbacks.is_empty());
    Ok(())
}

#[test]
fn post_initial_idle_action_is_pending_before_any_new_drain() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let seen = Rc::new(Cell::new(0));
    let send = events.create_ext_action(&owner, {
        let seen = Rc::clone(&seen);
        move |value: u8| seen.set(value)
    });
    assert_eq!(drain(&mut events, &graph), 0);
    assert!(!events.has_pending());
    thread::spawn(move || send(7))
        .join()
        .map_err(|_| "sender panicked")??;
    assert!(
        events.has_pending(),
        "Frame must choose host synchronization"
    );
    assert_eq!(drain(&mut events, &graph), 1);
    assert_eq!(seen.get(), 7);
    assert!(!events.has_pending());
    Ok(())
}

#[test]
fn new_notification_during_ui_drain_survives_consumption_of_old_request() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let seen = Rc::new(Cell::new(0));
    let second = events.create_ext_action(&owner, {
        let seen = Rc::clone(&seen);
        move |value: u8| seen.set(value)
    });
    let first = events.create_ext_action(&owner, move |value| {
        assert!(second(value).is_ok());
    });
    first(9)?;
    assert_eq!(drain(&mut events, &graph), 2);
    assert_eq!(seen.get(), 9);
    assert!(
        events.has_pending(),
        "notification racing the drain is preserved"
    );
    assert_eq!(drain(&mut events, &graph), 0);
    assert!(
        !events.has_pending(),
        "notification does not create idle polling"
    );
    Ok(())
}

#[test]
fn dropping_external_events_cancels_sender_with_external_owner_still_alive() {
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let seen = Rc::new(Cell::new(0));
    let send = events.create_ext_action(&owner, {
        let seen = Rc::clone(&seen);
        move |value: u8| seen.set(value)
    });
    drop(events);
    assert!(send(8).is_err());
    assert_eq!(seen.get(), 0);
}
