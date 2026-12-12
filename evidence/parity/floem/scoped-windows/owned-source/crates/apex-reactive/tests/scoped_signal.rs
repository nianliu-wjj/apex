//! Owned signal values support borrowed reads, reentrant replacement and disposal.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use apex_reactive::{Owner, Reactive};

struct NonClone(u8);

#[test]
fn arbitrary_signal_replace_notifies_each_write_without_clone_or_eq() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let signal = graph.signal(NonClone(1));
    let seen = Rc::new(RefCell::new(Vec::new()));
    graph.effect(&owner, {
        let (signal, seen) = (signal.clone(), Rc::clone(&seen));
        move || signal.with(|value| seen.borrow_mut().push(value.0))
    });
    let _ = graph.flush(8);
    signal.replace(NonClone(1));
    let _ = graph.flush(8);
    signal.replace(NonClone(2));
    let _ = graph.flush(8);
    assert_eq!(*seen.borrow(), [1, 1, 2]);
}

#[test]
fn with_callback_can_replace_and_dispose_without_a_stored_borrow() {
    let graph = Reactive::default();
    let signal = graph.signal(NonClone(1));
    signal.with(|value| {
        signal.replace(NonClone(2));
        assert_eq!(value.0, 1);
    });
    signal.with(|value| {
        signal.dispose();
        assert_eq!(value.0, 2);
    });
    assert!(signal.try_with(|value| value.is_none()));
    signal.replace(NonClone(3));
    assert!(signal.try_with(|value| value.is_none()));
}

#[test]
fn owner_disposal_drops_value_and_cancels_dependency_nodes() {
    struct Counted(Rc<Cell<usize>>);
    impl Drop for Counted {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let graph = Reactive::default();
    let owner = Owner::default();
    let dropped = Rc::new(Cell::new(0));
    let signal = graph.signal_owned(&owner, Counted(Rc::clone(&dropped)));
    let seen = Rc::new(Cell::new(0));
    graph.effect(&owner, {
        let (signal, seen) = (signal.clone(), Rc::clone(&seen));
        move || signal.with(|_| seen.set(seen.get() + 1))
    });
    let _ = graph.flush(8);
    owner.dispose();
    assert_eq!(dropped.get(), 1);
    assert!(signal.try_with(|value| value.is_none()));
    assert_eq!(*graph.flush(8).ran(), 0);
    assert_eq!(seen.get(), 1);
    signal.dispose();
    assert_eq!(dropped.get(), 1);
}

#[test]
fn ordinary_signal_still_reads_after_graph_drop_and_set_still_coalesces_equal_values() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let signal = graph.signal(1u8);
    let seen = Rc::new(Cell::new(0));
    graph.effect(&owner, {
        let (signal, seen) = (signal.clone(), Rc::clone(&seen));
        move || {
            let _ = signal.get();
            seen.set(seen.get() + 1);
        }
    });
    let _ = graph.flush(8);
    signal.set(1);
    assert_eq!(*graph.flush(8).ran(), 0);
    drop(graph);
    assert_eq!(signal.try_get(), Some(1));
    assert_eq!(seen.get(), 1);
}
