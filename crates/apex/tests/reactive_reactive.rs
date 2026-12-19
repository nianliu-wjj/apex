//! Cached errors, detached handles and explicit flush limits.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use apex::reactive::{Flush, Owner, Reactive, ReactiveError};

#[test]
fn computed_errors_are_cached_until_a_dependency_changes() {
    let graph = Reactive::default();
    let valid = graph.signal(false);
    let calls = Rc::new(Cell::new(0));
    let memo = graph.try_computed({
        let (valid, calls) = (valid.clone(), Rc::clone(&calls));
        move || {
            calls.set(calls.get() + 1);
            if valid.get() {
                Ok(42)
            } else {
                Err(ReactiveError::Cycle)
            }
        }
    });
    assert_eq!(memo.get(), Err(ReactiveError::Cycle));
    assert_eq!(memo.clone().get(), Err(ReactiveError::Cycle));
    assert_eq!(calls.get(), 1);
    valid.set(true);
    assert_eq!(memo.get(), Ok(42));
    assert_eq!(calls.get(), 2);
}

#[test]
fn detached_signal_can_be_read_updated_and_effect_cancelled_after_graph_drop() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let value = graph.signal(1);
    let effect = graph.effect(&owner, || {});
    drop(graph);
    value.set(2);
    value.update(|value| *value += 3);
    assert_eq!(value.get(), 5);
    effect.cancel();
    effect.cancel();
}

#[test]
fn flush_limits_and_nested_batches_preserve_pending_work() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let calls = Rc::new(Cell::new(0));
    graph.effect(&owner, {
        let calls = Rc::clone(&calls);
        move || calls.set(calls.get() + 1)
    });
    assert_eq!(graph.flush(0), Flush::with_all(0, true));
    assert_eq!(graph.flush_until(10, |_| false), Flush::with_all(0, true));
    let result = graph.batch(|| {
        graph.batch(|| {
            assert_eq!(
                graph.flush_with_budget(10, Duration::from_secs(1)),
                Flush::with_all(0, true)
            );
            17
        })
    });
    assert_eq!(result, 17);
    assert_eq!(graph.flush(10), Flush::with_all(1, false));
    assert_eq!(graph.flush(10), Flush::with_all(0, false));
    assert_eq!(calls.get(), 1);
}
