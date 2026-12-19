//! Typed event fanout, fallible listeners, shared handles, and RAII unsubscribe.
use apex::app::AppBus;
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

#[test]
fn wildcard_observers_run_after_listeners_and_clear_affects_only_later_emissions() {
    use std::cell::RefCell;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Event {
        Saved(u32),
    }

    let bus = AppBus::<Event>::new();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let observation = Rc::clone(&seen);
    let _observer = bus.observe(move |event| {
        observation.borrow_mut().push(("observer", *event));
        Ok(())
    });
    let listener_bus = bus.clone();
    let listener = Rc::clone(&seen);
    let _listener = bus.subscribe(move |event| {
        listener.borrow_mut().push(("listener", *event));
        listener_bus.clear();
        Ok(())
    });
    assert!(bus.emit(&Event::Saved(5)).is_empty());
    assert_eq!(
        *seen.borrow(),
        [("listener", Event::Saved(5)), ("observer", Event::Saved(5))]
    );
    assert_eq!(bus.subscriber_count(), 0);
    assert!(bus.emit(&Event::Saved(6)).is_empty());
    assert_eq!(seen.borrow().len(), 2);
}

#[test]
fn panicking_listener_does_not_prevent_observation() {
    let bus = AppBus::<u8>::new();
    let seen = Rc::new(Cell::new(0));
    let sink = Rc::clone(&seen);
    let _observer = bus.observe(move |event| {
        sink.set(*event);
        Ok(())
    });
    let _listener = bus.subscribe(|_| std::panic::resume_unwind(Box::new("listener panic")));
    assert_eq!(bus.emit(&9), ["event listener panicked"]);
    assert_eq!(bus.error_count(), 1);
    assert_eq!(seen.get(), 9);
}

#[test]
fn tagged_listeners_match_exactly_and_remove_only_the_first_registration() {
    use apex::app::BusHandler;
    use std::cell::RefCell;

    let bus = AppBus::with_tag(|event: &(&'static str, usize)| event.0);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&seen);
    let _observer = bus.observe(move |event| {
        sink.borrow_mut().push(("observer", event.1));
        Ok(())
    });
    let sink = Rc::clone(&seen);
    let handler: BusHandler<(&str, usize)> = Rc::new(move |event| {
        sink.borrow_mut().push(("typed", event.1));
        Ok(())
    });
    let first = bus.subscribe_tag("Saved", handler.clone());
    let second = bus.subscribe_tag("Saved", handler.clone());
    let _lowercase = bus.subscribe_tag("saved", handler.clone());
    assert!(bus.emit(&("Saved", 1)).is_empty());
    assert_eq!(
        *seen.borrow(),
        [("typed", 1), ("typed", 1), ("observer", 1)]
    );
    seen.borrow_mut().clear();
    assert!(bus.unsubscribe_tag(&"Saved", &handler));
    assert!(!bus.unsubscribe_tag(&"not-saved", &handler));
    drop(first);
    assert!(bus.emit(&("Saved", 2)).is_empty());
    drop(second);
    assert!(bus.emit(&("Saved", 3)).is_empty());
    assert!(bus.emit(&("saved", 4)).is_empty());
    bus.clear_tag(&"saved");
    assert!(bus.emit(&("saved", 5)).is_empty());
    assert_eq!(
        *seen.borrow(),
        [
            ("typed", 2),
            ("observer", 2),
            ("observer", 3),
            ("typed", 4),
            ("observer", 4),
            ("observer", 5)
        ]
    );

    #[derive(PartialEq, Eq)]
    enum Tag {
        Saved,
    }
    let enum_bus = AppBus::with_tag(|_: &u8| Tag::Saved);
    let _enum_subscription =
        enum_bus.subscribe_tag(Tag::Saved, Rc::new(|_| Err("enum matched".into())));
    assert_eq!(enum_bus.emit(&7), ["enum matched"]);
}
