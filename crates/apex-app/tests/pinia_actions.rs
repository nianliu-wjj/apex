//! Differential action invocation and settlement trace for Pinia 4.1.0.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::future::{Future, pending, poll_fn};
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use apex_app::{ActionPhase, ActionSubscriber, ReactiveStore, StoreValue};
use apex_reactive::{Owner, Reactive};

use StoreValue::{Int, Str};

type Events = Rc<RefCell<Vec<String>>>;
type Outcome = Result<StoreValue, String>;

fn count(store: &ReactiveStore) -> i64 {
    let Some(Int(n)) = store.field("count") else {
        unreachable!("fixture must have an integer count")
    };
    n
}

fn number(args: &[StoreValue]) -> i64 {
    let [Int(n)] = args else {
        unreachable!("fixture requires one integer argument")
    };
    *n
}

fn display(value: &StoreValue) -> String {
    match value {
        Int(n) => n.to_string(),
        Str(s) => s.clone(),
        other => format!("{other:?}"),
    }
}

fn result(outcome: Outcome) -> String {
    match outcome {
        Ok(value) => format!("ok:{}", display(&value)),
        Err(error) => format!("err:{error}"),
    }
}

fn append(events: &Events, event: impl Into<String>) {
    events.borrow_mut().push(event.into());
}

fn listener(label: &'static str, events: &Events) -> ActionSubscriber {
    let events = Rc::clone(events);
    Rc::new(move |context| {
        let name = context.name().to_owned();
        let args = context.args().iter().map(display).collect::<Vec<_>>();
        append(
            &events,
            format!(
                "{label}:before:{name}:{}:{}:{}",
                args.join(","),
                context.store().name(),
                count(context.store())
            ),
        );
        let after_events = Rc::clone(&events);
        let after_name = name.clone();
        let after: Rc<dyn Fn(&StoreValue)> = Rc::new(move |value| {
            append(
                &after_events,
                format!("{label}:after:{after_name}:{}", display(value)),
            );
        });
        let error_events = Rc::clone(&events);
        let on_error: Rc<dyn Fn(&str)> = Rc::new(move |error| {
            append(&error_events, format!("{label}:error:{name}:{error}"));
        });
        context.after(Rc::clone(&after));
        context.after(after);
        context.on_error(Rc::clone(&on_error));
        context.on_error(on_error);
    })
}

fn increment(store: &ReactiveStore, delta: i64) -> StoreValue {
    let updated = Int(count(store) + delta);
    store.patch_object(BTreeMap::from([("count".to_owned(), updated.clone())]));
    updated
}

fn add(store: &ReactiveStore, args: &[StoreValue], events: &Events) -> Outcome {
    store.run_action_with_args("add", args, |store, args| {
        let delta = number(args);
        append(events, format!("body:add:{delta}"));
        Ok(increment(store, delta))
    })
}

fn wait<'a>(
    store: &'a ReactiveStore,
    args: &'a [StoreValue],
    ready: &'a Cell<bool>,
    events: &'a Events,
) -> impl Future<Output = Outcome> + 'a {
    store.run_action_async("wait", args, move |store, args| async move {
        let delta = number(args);
        append(events, format!("body:wait:{delta}"));
        poll_fn(|_| {
            if ready.get() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
        append(events, format!("resume:wait:{delta}"));
        if delta < 0 {
            return Err(format!("negative:{delta}"));
        }
        Ok(increment(store, delta))
    })
}

#[test]
fn action_hooks_replay_pinia_4_1_0() {
    let store = ReactiveStore::new(
        Reactive::default(),
        "actions",
        BTreeMap::from([("count".to_owned(), Int(1))]),
    );
    let events = Events::default();
    let scope = Owner::default();
    let _scoped = store.subscribe_action(Some(&scope), listener("scoped", &events));
    let detached = listener("detached", &events);
    let stop = store.subscribe_action(None, Rc::clone(&detached));
    let _duplicate = store.subscribe_action(None, detached);

    let mut lines = vec!["step\tcount\tresult\tevents".to_owned()];
    let mut record = |step, result: String| {
        let notes = events.take().join("|");
        let notes = if notes.is_empty() { "-" } else { &notes };
        lines.push(format!("{step}\t{}\t{result}\t{notes}", count(&store)));
    };
    record("success", result(add(&store, &[Int(2)], &events)));
    record(
        "error",
        result(
            store.run_action_with_args("fail", &[Str("blocked".into())], |_, args| {
                let reason = display(&args[0]);
                append(&events, format!("body:fail:{reason}"));
                Err(reason)
            }),
        ),
    );
    record(
        "nested",
        result(
            store.run_action_with_args("twice", &[Int(1)], |store, args| {
                append(&events, format!("body:twice:{}", number(args)));
                add(store, args, &events)?;
                add(store, args, &events)
            }),
        ),
    );

    let success_ready = Cell::new(false);
    let error_ready = Cell::new(false);
    let success_args = [Int(4)];
    let error_args = [Int(-3)];
    let mut success = pin!(wait(&store, &success_args, &success_ready, &events));
    let mut error = pin!(wait(&store, &error_args, &error_ready, &events));
    let mut cx = Context::from_waker(Waker::noop());
    assert_eq!(success.as_mut().poll(&mut cx), Poll::Pending);
    assert_eq!(error.as_mut().poll(&mut cx), Poll::Pending);
    record("start-two", "-".into());
    scope.dispose();
    record("after-scope", result(add(&store, &[Int(1)], &events)));
    stop();
    stop();
    error_ready.set(true);
    let Poll::Ready(outcome) = error.poll(&mut cx) else {
        unreachable!("gate is open")
    };
    record("finish-error", result(outcome));
    success_ready.set(true);
    let Poll::Ready(outcome) = success.poll(&mut cx) else {
        unreachable!("gate is open")
    };
    record("finish-success", result(outcome));
    record("after-unsubscribe", result(add(&store, &[Int(0)], &events)));

    let late_events = Rc::clone(&events);
    let late: ActionSubscriber = Rc::new(move |_| append(&late_events, "late"));
    let remove_later = Rc::new(RefCell::new(None::<Box<dyn Fn()>>));
    let first_remover = Rc::clone(&remove_later);
    let first_events = Rc::clone(&events);
    let _first = store.subscribe_action(
        None,
        Rc::new(move |context| {
            append(&first_events, "first");
            if let Some(remove) = first_remover.borrow().as_ref() {
                remove();
            }
            let _late = context.store().subscribe_action(None, Rc::clone(&late));
        }),
    );
    let removed_events = Rc::clone(&events);
    remove_later.replace(Some(Box::new(store.subscribe_action(
        None,
        Rc::new(move |_| {
            append(&removed_events, "removed");
        }),
    ))));
    record(
        "mutate-subscribers",
        result(add(&store, &[Int(0)], &events)),
    );

    let expected = include_str!("../../../evidence/parity/pinia/actions.tsv");
    assert_eq!(lines, expected.lines().collect::<Vec<_>>());
}

#[test]
fn legacy_actions_notify_context_hooks_and_cancelled_futures_do_not_settle() {
    let store = ReactiveStore::new(Reactive::default(), "test", BTreeMap::new());
    let completions = Rc::new(RefCell::new(Vec::new()));
    let observed = Rc::clone(&completions);
    let _unsubscribe = store.subscribe_action(
        None,
        Rc::new(move |context| {
            assert!(context.args().is_empty());
            let observed = Rc::clone(&observed);
            context.after(Rc::new(move |returned| {
                observed.borrow_mut().push(returned.clone())
            }));
        }),
    );
    store.stub_action("stubbed", Ok(Int(7)));
    assert_eq!(
        store.run_action("stubbed", |_| Err("stub ran its body".into())),
        Ok(Int(7))
    );
    let mut cx = Context::from_waker(Waker::noop());
    {
        let mut action = pin!(store.run_action_async("pending", &[], |_, _| pending::<Outcome>()));
        assert_eq!(action.as_mut().poll(&mut cx), Poll::Pending);
    }
    assert_eq!(*completions.borrow(), [Int(7)]);
    let phases = store.timeline();
    assert_eq!(
        phases
            .iter()
            .filter_map(|entry| entry.phase())
            .cloned()
            .collect::<Vec<_>>(),
        [ActionPhase::Before, ActionPhase::After, ActionPhase::Before]
    );
}
