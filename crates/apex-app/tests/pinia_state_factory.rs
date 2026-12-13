//! Pinia 4.1.0 state factories and reset traces; JS registry failure remains outside this stage.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use apex_app::{LazyStoreRegistry, PatchKind, ReactiveStore, StoreValue, SubscribeFlush};
use apex_reactive::Reactive;

use StoreValue::{Int, List, Map, Str};

type Fields = BTreeMap<String, StoreValue>;
type Events = Rc<RefCell<Vec<String>>>;
type WeakSlot = Rc<RefCell<Option<Weak<ReactiveStore>>>>;
type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fields<const N: usize>(pairs: [(&str, StoreValue); N]) -> Fields {
    pairs
        .into_iter()
        .map(|(key, value)| (key.into(), value))
        .collect()
}

fn next(calls: &Cell<i64>) -> i64 {
    let invocation = calls.get() + 1;
    calls.set(invocation);
    invocation
}

fn render_fields(values: &Fields) -> String {
    format!(
        "{{{}}}",
        values
            .iter()
            .map(|(key, value)| format!("{key}={}", render(value)))
            .collect::<Vec<_>>()
            .join(",")
    )
}

fn render(value: &StoreValue) -> String {
    match value {
        Int(value) => value.to_string(),
        Str(value) => value.clone(),
        List(values) => format!(
            "[{}]",
            values.iter().map(render).collect::<Vec<_>>().join(",")
        ),
        Map(values) => render_fields(values),
        other => format!("{other:?}"),
    }
}

fn subscribe(store: &ReactiveStore) -> Events {
    let events = Rc::new(RefCell::new(Vec::new()));
    let received = Rc::clone(&events);
    store.subscribe(
        SubscribeFlush::Sync,
        true,
        None,
        Rc::new(move |kind, state| {
            let kind = match kind {
                PatchKind::Direct => "direct",
                PatchKind::PatchObject => "patch object",
                PatchKind::PatchFunction => "patch function",
            };
            received
                .borrow_mut()
                .push(format!("{kind}:{}", render_fields(state)));
        }),
    );
    events
}

fn record(label: &str, calls: i64, store: &ReactiveStore, events: &Events) -> String {
    let notifications = events.take().join("|");
    format!(
        "{label}\t{calls}\t{}\t{}",
        render_fields(&store.snapshot()),
        if notifications.is_empty() {
            "-"
        } else {
            &notifications
        }
    )
}

fn state_factory(
    calls: &Rc<Cell<i64>>,
    initial: Option<Fields>,
    build: impl Fn(i64) -> Fields + 'static,
) -> ReactiveStore {
    let calls = Rc::clone(calls);
    ReactiveStore::new_with_state_factory(Reactive::default(), "factory", initial, move || {
        build(next(&calls))
    })
}

fn dynamic_fields(invocation: i64) -> Fields {
    let mut state = fields([
        ("count", Int(invocation)),
        (
            "prefs",
            Map(fields([
                ("items", List(vec![Int(invocation)])),
                ("theme", Str(format!("theme-{invocation}"))),
            ])),
        ),
    ]);
    if invocation == 1 {
        state.insert("firstOnly".into(), Int(10));
    }
    if invocation == 3 {
        state.insert("later".into(), Int(30));
    }
    state
}

fn attached(slot: &WeakSlot) -> Option<Rc<ReactiveStore>> {
    slot.borrow().as_ref().and_then(Weak::upgrade)
}

fn assert_fault<T>(result: std::thread::Result<T>, expected: &Arc<String>) -> TestResult {
    let payload = result.err().ok_or("factory did not propagate its panic")?;
    let actual = payload
        .downcast_ref::<Arc<String>>()
        .ok_or("unexpected panic payload")?;
    assert!(Arc::ptr_eq(actual, expected));
    Ok(())
}

#[test]
fn state_factory_matches_twenty_one_mappable_official_scenarios() -> TestResult {
    let mut lines = vec!["step\tcalls\tstate\tnotifications".to_owned()];
    {
        let calls = Rc::new(Cell::new(0));
        let live = Rc::new(RefCell::new(None::<Weak<ReactiveStore>>));
        let create = {
            let calls = Rc::clone(&calls);
            let live = Rc::clone(&live);
            move || {
                let calls = Rc::clone(&calls);
                let live = Rc::clone(&live);
                Rc::new(ReactiveStore::new_with_state_factory(
                    Reactive::default(),
                    "dynamic",
                    None,
                    move || {
                        let invocation = next(&calls);
                        if let Some(store) = attached(&live) {
                            assert_eq!(store.field("count"), Some(Int(invocation - 1)));
                        }
                        dynamic_fields(invocation)
                    },
                ))
            }
        };
        let first = LazyStoreRegistry::new();
        let second = LazyStoreRegistry::new();
        first.define_lazy("dynamic", create.clone());
        second.define_lazy("dynamic", create);
        assert_eq!(calls.get(), 0);
        let store = first.store("dynamic").ok_or("missing first store")?;
        *live.borrow_mut() = Some(Rc::downgrade(&store));
        let held_count = store
            .store_to_refs()
            .state("count")
            .ok_or("missing count signal")?;
        let events = subscribe(&store);
        lines.push(record("first", calls.get(), &store, &events));
        let same = first.store("dynamic").ok_or("missing cached store")?;
        assert!(Rc::ptr_eq(&same, &store));
        lines.push(record("same-pinia", calls.get(), &store, &events));
        store.patch_fn(|state| {
            state.insert("extra".into(), Int(9));
            if let Some(Map(prefs)) = state.get_mut("prefs") {
                prefs.insert("theme".into(), Str("edited".into()));
                prefs.insert("nestedExtra".into(), Int(8));
            }
            state.remove("firstOnly");
        });
        lines.push(record("edited", calls.get(), &store, &events));
        store.reset();
        assert_eq!(held_count.get(), Int(2));
        lines.push(record("reset-1", calls.get(), &store, &events));
        store.reset();
        assert_eq!(held_count.get(), Int(3));
        lines.push(record("reset-2", calls.get(), &store, &events));
        let other = second.store("dynamic").ok_or("missing second store")?;
        assert!(!Rc::ptr_eq(&other, &store));
        lines.push(record(
            "second-pinia",
            calls.get(),
            &other,
            &subscribe(&other),
        ));
    }
    {
        let calls = Rc::new(Cell::new(0));
        let store = state_factory(
            &calls,
            Some(fields([
                ("count", Int(99)),
                ("extra", Int(9)),
                ("prefs", Map(fields([("local", Int(8))]))),
            ])),
            |invocation| {
                fields([
                    ("count", Int(invocation)),
                    ("prefs", Map(fields([("fresh", Int(invocation))]))),
                    ("newField", Int(7)),
                ])
            },
        );
        let events = subscribe(&store);
        let held_count = store
            .store_to_refs()
            .state("count")
            .ok_or("missing seeded count")?;
        lines.push(record("seeded-first", calls.get(), &store, &events));
        store.reset();
        assert_eq!(held_count.get(), Int(1));
        lines.push(record("seeded-reset", calls.get(), &store, &events));
    }
    {
        let store = ReactiveStore::new(Reactive::default(), "no-factory", Fields::new());
        let events = subscribe(&store);
        lines.push(record("no-factory-first", 0, &store, &events));
        store.patch_object(fields([("extra", Int(9))]));
        lines.push(record("no-factory-edited", 0, &store, &events));
        store.reset();
        lines.push(record("no-factory-reset", 0, &store, &events));
    }
    {
        let calls = Rc::new(Cell::new(0));
        let fail = Rc::new(Cell::new(false));
        let fault = Arc::new("factory-fault".to_owned());
        let store = state_factory(&calls, None, {
            let fail = Rc::clone(&fail);
            let fault = Arc::clone(&fault);
            move |invocation| {
                if fail.get() {
                    resume_unwind(Box::new(Arc::clone(&fault)));
                }
                fields([
                    ("count", Int(invocation)),
                    ("prefs", Map(fields([("fresh", Int(invocation))]))),
                ])
            }
        });
        let events = subscribe(&store);
        lines.push(record("error-first", calls.get(), &store, &events));
        let before = store.snapshot();
        let timeline = store.timeline().len();
        fail.set(true);
        assert_fault(catch_unwind(AssertUnwindSafe(|| store.reset())), &fault)?;
        assert_eq!(store.snapshot(), before);
        assert_eq!(store.timeline().len(), timeline);
        lines.push(record("error-reset", calls.get(), &store, &events));
        fail.set(false);
        store.reset();
        lines.push(record("error-recovery", calls.get(), &store, &events));
    }
    // The official first-error row also describes a partial JS root registry. It is retained
    // in the full fixture, explicitly excluded here, and is not implemented by this stage.
    {
        let calls = Rc::new(Cell::new(0));
        let fault = Arc::new("seeded-fault".to_owned());
        let store = state_factory(
            &calls,
            Some(fields([("count", Int(99)), ("extra", Int(9))])),
            {
                let fault = Arc::clone(&fault);
                move |_| resume_unwind(Box::new(Arc::clone(&fault)))
            },
        );
        let events = subscribe(&store);
        lines.push(record("seeded-error-first", calls.get(), &store, &events));
        assert_fault(catch_unwind(AssertUnwindSafe(|| store.reset())), &fault)?;
        assert!(store.timeline().is_empty());
        lines.push(record("seeded-error-reset", calls.get(), &store, &events));
    }
    {
        let calls = Rc::new(Cell::new(0));
        let store = state_factory(&calls, None, |invocation| match invocation {
            1 => fields([
                ("firstOnly", Int(10)),
                ("prefs", Map(fields([("old", Int(1))]))),
            ]),
            2 => fields([
                ("later", Int(20)),
                ("prefs", Map(fields([("fresh", Int(2))]))),
            ]),
            _ => Fields::new(),
        });
        let events = subscribe(&store);
        lines.push(record("schema-first", calls.get(), &store, &events));
        store.reset();
        lines.push(record("schema-reset", calls.get(), &store, &events));
        store.reset();
        lines.push(record("schema-empty", calls.get(), &store, &events));
    }
    {
        let calls = Rc::new(Cell::new(0));
        let store = state_factory(&calls, Some(Fields::new()), |invocation| {
            fields([("count", Int(invocation))])
        });
        let events = subscribe(&store);
        lines.push(record("empty-seeded-first", calls.get(), &store, &events));
        store.reset();
        lines.push(record("empty-seeded-reset", calls.get(), &store, &events));
    }
    let full = include_str!("../../../evidence/parity/pinia/state-factory.tsv");
    assert_eq!(full.lines().count(), 23);
    assert!(full.lines().any(|line| line.starts_with("first-error\t")));
    // JS-only detail cells (this, state object identity and partial registry) are not asserted
    // by injecting strings into a native trace. Native signal and registry checks are above.
    let expected: Vec<_> = full
        .lines()
        .filter(|line| !line.starts_with("first-error\t"))
        .map(|line| line.split('\t').take(4).collect::<Vec<_>>().join("\t"))
        .collect();
    assert_eq!(expected.len(), 22);
    assert_eq!(lines, expected);
    Ok(())
}

#[test]
fn constructor_factory_panic_propagates_the_same_payload() -> TestResult {
    let calls = Rc::new(Cell::new(0));
    let fault = Arc::new("first-fault".to_owned());
    let result = catch_unwind(AssertUnwindSafe(|| {
        state_factory(&calls, None, {
            let fault = Arc::clone(&fault);
            move |_| resume_unwind(Box::new(Arc::clone(&fault)))
        })
    }));
    assert_fault(result, &fault)?;
    assert_eq!(calls.get(), 1);
    Ok(())
}

fn effects_record(
    label: &str,
    calls: i64,
    store: &ReactiveStore,
    events: &Events,
    reads: &Events,
) -> String {
    let received = reads.take().join("|");
    format!(
        "{}\t{}",
        record(label, calls, store, events),
        if received.is_empty() { "-" } else { &received }
    )
}

#[test]
fn factory_reads_writes_panics_and_reset_reentry_match_official_effects() -> TestResult {
    let mut lines = vec!["step\tcalls\tstate\tnotifications\treads".to_owned()];
    {
        let calls = Rc::new(Cell::new(0));
        let fail = Rc::new(Cell::new(false));
        let fault = Arc::new("after-write".to_owned());
        let live = Rc::new(RefCell::new(None::<Weak<ReactiveStore>>));
        let reads = Rc::new(RefCell::new(Vec::new()));
        let store = Rc::new(state_factory(&calls, None, {
            let live = Rc::clone(&live);
            let reads = Rc::clone(&reads);
            let fail = Rc::clone(&fail);
            let fault = Arc::clone(&fault);
            move |invocation| {
                if let Some(store) = attached(&live) {
                    let before = store
                        .field("count")
                        .map(|value| render(&value))
                        .unwrap_or_default();
                    reads
                        .borrow_mut()
                        .push(format!("{invocation}:before:{before}"));
                    store.patch_object(fields([
                        ("count", Int(invocation * 100)),
                        ("during", Int(invocation)),
                    ]));
                    let after = store
                        .field("count")
                        .map(|value| render(&value))
                        .unwrap_or_default();
                    reads
                        .borrow_mut()
                        .push(format!("{invocation}:after:{after}"));
                }
                if fail.get() {
                    resume_unwind(Box::new(Arc::clone(&fault)));
                }
                fields([
                    ("count", Int(invocation)),
                    ("prefs", Map(fields([("base", Int(invocation))]))),
                ])
            }
        }));
        *live.borrow_mut() = Some(Rc::downgrade(&store));
        let held_count = store
            .store_to_refs()
            .state("count")
            .ok_or("missing effects count")?;
        let events = subscribe(&store);
        lines.push(effects_record(
            "write-first",
            calls.get(),
            &store,
            &events,
            &reads,
        ));
        store.reset();
        lines.push(effects_record(
            "write-reset",
            calls.get(),
            &store,
            &events,
            &reads,
        ));
        fail.set(true);
        let timeline = store.timeline().len();
        assert_fault(catch_unwind(AssertUnwindSafe(|| store.reset())), &fault)?;
        assert_eq!(held_count.get(), Int(300));
        assert_eq!(store.timeline().len(), timeline + 1);
        assert_eq!(
            store.timeline().last().and_then(|entry| entry.patch_kind()),
            Some(PatchKind::PatchObject)
        );
        lines.push(effects_record(
            "write-error",
            calls.get(),
            &store,
            &events,
            &reads,
        ));
        fail.set(false);
        store.reset();
        assert_eq!(held_count.get(), Int(4));
        lines.push(effects_record(
            "write-recovery",
            calls.get(),
            &store,
            &events,
            &reads,
        ));
    }
    {
        let calls = Rc::new(Cell::new(0));
        let nested = Rc::new(Cell::new(false));
        let live = Rc::new(RefCell::new(None::<Weak<ReactiveStore>>));
        let reads = Rc::new(RefCell::new(Vec::new()));
        let store = Rc::new(state_factory(&calls, None, {
            let live = Rc::clone(&live);
            let reads = Rc::clone(&reads);
            let nested = Rc::clone(&nested);
            move |invocation| {
                if let Some(store) = attached(&live) {
                    let before = store
                        .field("count")
                        .map(|value| render(&value))
                        .unwrap_or_default();
                    reads
                        .borrow_mut()
                        .push(format!("{invocation}:before:{before}"));
                    if invocation == 2 && !nested.get() {
                        nested.set(true);
                        store.reset();
                        nested.set(false);
                        let after = store
                            .field("count")
                            .map(|value| render(&value))
                            .unwrap_or_default();
                        reads
                            .borrow_mut()
                            .push(format!("{invocation}:after:{after}"));
                    }
                }
                fields([("count", Int(invocation))])
            }
        }));
        *live.borrow_mut() = Some(Rc::downgrade(&store));
        let events = subscribe(&store);
        lines.push(effects_record(
            "reentry-first",
            calls.get(),
            &store,
            &events,
            &reads,
        ));
        store.reset();
        lines.push(effects_record(
            "reentry-reset",
            calls.get(),
            &store,
            &events,
            &reads,
        ));
        store.reset();
        lines.push(effects_record(
            "reentry-next",
            calls.get(),
            &store,
            &events,
            &reads,
        ));
    }
    let expected = include_str!("../../../evidence/parity/pinia/state-factory-effects.tsv");
    assert_eq!(lines, expected.lines().collect::<Vec<_>>());
    Ok(())
}

#[test]
fn legacy_new_and_lazy_reset_all_keep_the_real_call_chain() -> TestResult {
    let registry = LazyStoreRegistry::new();
    let fixed_instances = Rc::new(Cell::new(0));
    let dynamic_instances = Rc::new(Cell::new(0));
    let dynamic_states = Rc::new(Cell::new(0));
    registry.define_lazy("fixed", {
        let instances = Rc::clone(&fixed_instances);
        move || {
            next(&instances);
            Rc::new(ReactiveStore::new(
                Reactive::default(),
                "fixed",
                fields([("count", Int(10))]),
            ))
        }
    });
    registry.define_lazy("dynamic", {
        let instances = Rc::clone(&dynamic_instances);
        let states = Rc::clone(&dynamic_states);
        move || {
            next(&instances);
            Rc::new(state_factory(&states, None, |invocation| {
                fields([("count", Int(invocation))])
            }))
        }
    });
    registry.reset_all();
    assert_eq!(fixed_instances.get(), 0);
    assert_eq!(dynamic_instances.get(), 0);
    assert_eq!(dynamic_states.get(), 0);
    let fixed = registry.store("fixed").ok_or("missing fixed store")?;
    fixed.patch_object(fields([("count", Int(99)), ("extra", Int(9))]));
    fixed.hmr_accept(fields([
        ("count", Int(0)),
        ("new_flag", StoreValue::Bool(true)),
    ]));
    assert_eq!(fixed.field("count"), Some(Int(99)));
    registry.reset_all();
    assert_eq!(fixed.field("count"), Some(Int(10)));
    assert_eq!(fixed.field("extra"), Some(Int(9)));
    assert_eq!(fixed.field("new_flag"), Some(StoreValue::Bool(true)));
    assert_eq!(dynamic_instances.get(), 0);
    let dynamic = registry.store("dynamic").ok_or("missing dynamic store")?;
    let cached = registry
        .store("dynamic")
        .ok_or("missing cached dynamic store")?;
    assert!(Rc::ptr_eq(&dynamic, &cached));
    assert_eq!(dynamic_states.get(), 1);
    dynamic.patch_object(fields([("count", Int(99)), ("extra", Int(18))]));
    let fixed_events = subscribe(&fixed);
    let dynamic_events = subscribe(&dynamic);
    registry.reset_all();
    assert_eq!(fixed_instances.get(), 1);
    assert_eq!(dynamic_instances.get(), 1);
    assert_eq!(dynamic_states.get(), 2);
    assert_eq!(dynamic.field("count"), Some(Int(2)));
    assert_eq!(dynamic.field("extra"), Some(Int(18)));
    assert_eq!(fixed_events.borrow().len(), 1);
    assert_eq!(dynamic_events.borrow().len(), 1);
    assert!(fixed_events.borrow()[0].starts_with("patch function:"));
    assert!(dynamic_events.borrow()[0].starts_with("patch function:"));
    Ok(())
}

#[test]
fn dispose_makes_the_store_inert_and_is_idempotent() -> Result<(), Box<dyn std::error::Error>> {
    use apex_app::{ReactiveStore, StoreValue};
    use apex_reactive::Reactive;
    use std::collections::BTreeMap;

    let graph = Reactive::default();
    let store = ReactiveStore::new(
        graph,
        "counter",
        BTreeMap::from([("count".to_owned(), StoreValue::Int(3))]),
    );
    assert_eq!(store.field("count"), Some(StoreValue::Int(3)));
    assert!(!store.is_disposed());

    store.dispose();
    assert!(store.is_disposed());

    // 释放后写入全部是空操作：读回仍是空（字段已清空）。
    store.patch_object(BTreeMap::from([("count".to_owned(), StoreValue::Int(99))]));
    assert_eq!(
        store.field("count"),
        None,
        "disposed store must ignore patches"
    );

    store.reset();
    assert_eq!(
        store.field("count"),
        None,
        "disposed store must ignore reset"
    );

    // 幂等。
    store.dispose();
    assert!(store.is_disposed());
    Ok(())
}
