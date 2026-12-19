//! Owner disposal, dependency replacement, and graph closure.

use apex::reactive::{Owner, Reactive, ReactiveError};
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn disposed_scopes_run_late_cleanup_and_never_schedule_late_effects() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let hits = Rc::new(Cell::new(0));
    owner.dispose();
    let child = owner.child();
    let count = Rc::clone(&hits);
    child.on_cleanup(move || count.set(count.get() + 1));
    let count = Rc::clone(&hits);
    graph.effect(&child, move || count.set(count.get() + 100));
    assert_eq!(*graph.flush(10).ran(), 0);
    drop(child);
    assert_eq!(hits.get(), 1);
    assert!(!graph.has_pending());
}

#[test]
fn computed_drops_old_dynamic_subscription_and_reports_closed_graph() -> Result<(), ReactiveError> {
    let graph = Reactive::default();
    let use_right = graph.signal(false);
    let left = graph.signal(1);
    let right = graph.signal(7);
    let reads = Rc::new(Cell::new(0));
    let computed = graph.computed({
        let (flag, left, right, reads) = (
            use_right.clone(),
            left.clone(),
            right.clone(),
            Rc::clone(&reads),
        );
        move || {
            reads.set(reads.get() + 1);
            if flag.get() { right.get() } else { left.get() }
        }
    });
    assert_eq!(computed.get()?, 1);
    use_right.set(true);
    assert_eq!(computed.get()?, 7);
    left.update(|value| *value += 1);
    assert_eq!(computed.get()?, 7);
    assert_eq!(reads.get(), 2);
    right.set(9);
    assert_eq!(computed.get()?, 9);
    drop(graph);
    assert!(matches!(computed.get(), Err(ReactiveError::Closed)));
    assert_eq!(left.get(), 2);
    Ok(())
}
