//! Scheduling, dependency tracking and scope teardown contracts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use apex_reactive::{Computed, EffectPriority, Flush, Owner, Reactive, ReactiveError};

#[test]
fn branch_switch_replaces_dependencies_and_nested_batches_coalesce() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let left = graph.signal(1);
    let right = graph.signal(2);
    let use_left = graph.signal(true);
    let values = Rc::new(RefCell::new(Vec::new()));
    graph.effect(&owner, {
        let (left, right, use_left, values) = (
            left.clone(),
            right.clone(),
            use_left.clone(),
            Rc::clone(&values),
        );
        move || {
            values.borrow_mut().push(if use_left.get() {
                left.get()
            } else {
                right.get()
            })
        }
    });
    assert!(values.borrow().is_empty());
    assert_eq!(
        graph.flush(32),
        Flush {
            ran: 1,
            pending: false
        }
    );
    right.set(3);
    left.set(1);
    assert_eq!(graph.flush(32).ran, 0);
    graph.batch(|| {
        use_left.set(false);
        graph.batch(|| right.set(4));
        right.set(5);
        assert_eq!(
            graph.flush(32),
            Flush {
                ran: 0,
                pending: true
            }
        );
    });
    assert_eq!(graph.flush(32).ran, 1);
    left.set(9);
    assert_eq!(graph.flush(32).ran, 0);
    assert_eq!(&*values.borrow(), &[1, 5]);
}

#[test]
fn diamond_reads_shared_computed_once_per_revision() -> Result<(), ReactiveError> {
    let graph = Reactive::default();
    let source = graph.signal(2);
    let calls = Rc::new(Cell::new(0));
    let base = graph.computed({
        let (source, calls) = (source.clone(), Rc::clone(&calls));
        move || {
            calls.set(calls.get() + 1);
            source.get() * 2
        }
    });
    let left = graph.try_computed({
        let base = base.clone();
        move || Ok(base.get()? + 1)
    });
    let right = graph.try_computed(move || Ok(base.get()? - 1));
    let total = graph.try_computed(move || Ok(left.get()? + right.get()?));
    assert_eq!((total.get()?, total.get()?, calls.get()), (8, 8, 1));
    source.set(5);
    assert_eq!((total.get()?, total.get()?, calls.get()), (20, 20, 2));
    Ok(())
}

#[test]
fn disposal_removes_pending_effect_releases_capture_and_orders_cleanups() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let child = owner.child();
    let capture = Rc::new(());
    let log = Rc::new(RefCell::new(Vec::new()));
    for (scope, id) in [(&owner, 1), (&child, 2), (&owner, 3)] {
        let log = Rc::clone(&log);
        scope.on_cleanup(move || log.borrow_mut().push(id));
    }
    let cancelled = graph.effect(&owner, {
        let capture = Rc::clone(&capture);
        move || {
            let _held = &capture;
        }
    });
    graph.effect(&child, {
        let log = Rc::clone(&log);
        move || log.borrow_mut().push(9)
    });
    assert_eq!(Rc::strong_count(&capture), 2);
    cancelled.cancel();
    assert_eq!(Rc::strong_count(&capture), 1);
    owner.dispose();
    owner.dispose();
    owner.on_cleanup({
        let log = Rc::clone(&log);
        move || log.borrow_mut().push(4)
    });
    assert_eq!(
        graph.flush(32),
        Flush {
            ran: 0,
            pending: false
        }
    );
    assert_eq!(&*log.borrow(), &[2, 3, 1, 4]);
}

#[test]
fn priority_flush_is_bounded_reentrant_safe_and_fifo_within_priority() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let counter = graph.signal(0);
    let log = Rc::new(RefCell::new(Vec::new()));
    for (priority, id) in [
        (EffectPriority::Idle, 4),
        (EffectPriority::Input, 1),
        (EffectPriority::Normal, 3),
        (EffectPriority::Input, 2),
    ] {
        let log = Rc::clone(&log);
        graph.effect_at(&owner, priority, move || log.borrow_mut().push(id));
    }
    graph.effect(&owner, {
        let (graph, counter) = (graph.clone(), counter.clone());
        move || {
            if counter.get() < 2 {
                counter.update(|value| *value += 1);
                assert_eq!(
                    graph.flush(32),
                    Flush {
                        ran: 0,
                        pending: true
                    }
                );
            }
        }
    });
    assert_eq!(
        graph.flush(3),
        Flush {
            ran: 3,
            pending: true
        }
    );
    assert_eq!(&*log.borrow(), &[1, 2, 3]);
    assert_eq!(
        graph.flush(1),
        Flush {
            ran: 1,
            pending: true
        }
    );
    assert_eq!(counter.get(), 1);
    assert_eq!(
        graph.flush(32),
        Flush {
            ran: 3,
            pending: false
        }
    );
    assert_eq!(&*log.borrow(), &[1, 2, 3, 4]);
    assert_eq!(counter.get(), 2);
}

#[test]
fn computed_cycle_is_an_error_and_can_recover_after_branch_change() {
    let graph = Reactive::default();
    let has_cycle = graph.signal(true);
    let back_edge: Rc<RefCell<Option<Computed<i32>>>> = Rc::default();
    let first = graph.try_computed({
        let (has_cycle, back_edge) = (has_cycle.clone(), Rc::clone(&back_edge));
        move || {
            if !has_cycle.get() {
                return Ok(7);
            }
            let next = back_edge.borrow().clone().ok_or(ReactiveError::Closed)?;
            next.get()
        }
    });
    back_edge.replace(Some(graph.try_computed({
        let first = first.clone();
        move || first.get()
    })));
    assert_eq!(first.get(), Err(ReactiveError::Cycle));
    has_cycle.set(false);
    assert_eq!(first.get(), Ok(7));
    back_edge.take();
}

#[test]
fn time_budgeted_flush_defers_remaining_effects_across_turns() {
    use std::time::Duration;

    let graph = Reactive::default();
    let owner = Owner::default();
    let executed = Rc::new(RefCell::new(Vec::new()));
    for idx in 0..5 {
        let executed = Rc::clone(&executed);
        let priority = if idx < 2 {
            EffectPriority::Input
        } else {
            EffectPriority::Normal
        };
        graph.effect_at(&owner, priority, move || executed.borrow_mut().push(idx));
    }

    assert!(graph.has_pending());
    // 模拟时间预算在执行 2 个高优回调后耗尽，剩余回调留待下一帧续跑。
    let first = graph.flush_until(64, |ran| ran < 2);
    assert_eq!(
        first,
        Flush {
            ran: 2,
            pending: true,
        }
    );
    assert!(graph.has_pending());
    assert_eq!(&*executed.borrow(), &[0, 1]);

    // 零时间预算下仍允许至少检查并立即让出（不阻塞帧循环），后续给予充足预算完成续跑。
    let yielded = graph.flush_with_budget(64, Duration::ZERO);
    assert_eq!(yielded.ran, 0);
    assert!(yielded.pending);

    let finished = graph.flush_with_budget(64, Duration::from_secs(1));
    assert_eq!(
        finished,
        Flush {
            ran: 3,
            pending: false,
        }
    );
    assert!(!graph.has_pending());
    assert_eq!(&*executed.borrow(), &[0, 1, 2, 3, 4]);
}
