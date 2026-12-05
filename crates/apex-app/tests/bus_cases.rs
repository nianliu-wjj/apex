//! Typed event fanout, fallible listeners, shared handles, and RAII unsubscribe.
use apex_app::AppBus;
use std::{cell::Cell, rc::Rc};

#[test]
fn listener_errors_leave_siblings_active_and_drop_unsubscribes() {
    let bus = AppBus::<u32>::default();
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    let first = bus.subscribe(|_| Err("failure".into()));
    let second = bus.clone().subscribe(move |event| {
        count.set(count.get() + event);
        Ok(())
    });
    assert_eq!(bus.emit(&2), vec!["failure"]);
    assert_eq!(calls.get(), 2);
    assert_eq!((bus.error_count(), bus.subscriber_count()), (1, 2));
    drop(first);
    assert!(bus.emit(&3).is_empty());
    assert_eq!(calls.get(), 5);
    drop(second);
    assert_eq!(bus.subscriber_count(), 0);
    assert!(bus.emit(&1).is_empty());
}
