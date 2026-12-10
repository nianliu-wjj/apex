//! Differential tests against the complete runtime module from the Atlas mitt snapshot.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use anyhow::{Context, Result, anyhow};
use apex_app::MittTopic::{Event, Wildcard};
use apex_app::{Mitt, MittHandler, MittRegistry};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Name(&'static str),
    Symbol(u8),
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(name) => f.write_str(name),
            Self::Symbol(id) => write!(f, "symbol#{id}"),
        }
    }
}

type Payload = Option<&'static str>;
type Fault = Rc<Cell<u8>>;
type Handler = MittHandler<Key, Payload, Fault>;
type Emitter = Mitt<Key, Payload, Fault>;
type Trace = Rc<RefCell<Vec<String>>>;

fn listener(trace: &Trace, label: &'static str, wildcard: bool) -> Handler {
    let trace = Rc::clone(trace);
    Rc::new(move |key, value| {
        let value = value.unwrap_or("undefined");
        trace.borrow_mut().push(if wildcard {
            format!("{label}:{key}:{value}")
        } else {
            format!("{label}:{value}")
        });
        Ok(())
    })
}

fn emit(bus: &Emitter, key: Key, value: Payload) -> Result<()> {
    bus.emit(&key, &value)
        .map_err(|_| anyhow!("unexpected listener fault for {key}"))
}

#[test]
fn ordered_registry_and_dispatch_match_frozen_mitt_trace() -> Result<()> {
    let trace: Trace = Rc::default();
    let all: MittRegistry<Key, Payload, Fault> = Rc::default();
    let upper = Key::Name("Ready");
    let lower = Key::Name("ready");
    let ctor = Key::Name("constructor");
    let first = Key::Symbol(1);
    let second = Key::Symbol(2);
    all.borrow_mut().insert(
        Event(upper),
        Rc::new(RefCell::new(vec![listener(&trace, "seed", false)])),
    );
    let bus = Mitt::with_registry(Rc::clone(&all));
    let peer = Mitt::with_registry(Rc::clone(&all));
    assert!(Rc::ptr_eq(bus.all(), &all));
    let dup = listener(&trace, "dup", false);
    bus.on(Event(upper), Rc::clone(&dup));
    bus.on(Event(upper), Rc::clone(&dup));
    for (key, label) in [
        (lower, "case"),
        (ctor, "ctor"),
        (first, "s1"),
        (second, "s2"),
    ] {
        bus.on(Event(key), listener(&trace, label, false));
    }
    let observer = listener(&trace, "wild", true);
    bus.on(Wildcard, Rc::clone(&observer));
    bus.on(Wildcard, Rc::clone(&observer));
    bus.off(&Wildcard, Some(&observer));
    emit(&bus, upper, Some("one"))?;
    bus.off(&Event(upper), Some(&listener(&trace, "never", false)));
    bus.off(&Event(Key::Name("absent")), None);
    bus.off(&Event(upper), Some(&dup));
    emit(&peer, upper, Some("two"))?;
    emit(&bus, lower, Some("case"))?;
    emit(&bus, ctor, None)?;
    emit(&bus, first, Some("first"))?;
    emit(&bus, second, Some("second"))?;
    let old = all
        .borrow()
        .get(&Event(upper))
        .cloned()
        .context("Ready missing")?;
    bus.off(&Event(upper), None);
    let fresh = all
        .borrow()
        .get(&Event(upper))
        .cloned()
        .context("Ready was deleted")?;
    assert!(!Rc::ptr_eq(&old, &fresh));
    trace.borrow_mut().push(format!(
        "lists:{}/{}",
        old.borrow().len(),
        fresh.borrow().len()
    ));
    let keys = all
        .borrow()
        .keys()
        .map(|topic| match topic {
            Event(key) => key.to_string(),
            Wildcard => "*".into(),
        })
        .collect::<Vec<_>>()
        .join("|");
    trace.borrow_mut().push(format!("keys:{keys}"));
    fresh.borrow_mut().push(listener(&trace, "external", false));
    emit(&peer, upper, Some("map"))?;
    all.borrow_mut().clear();
    emit(&bus, upper, Some("not delivered"))?;
    trace
        .borrow_mut()
        .push(format!("cleared:{}", all.borrow().len()));

    reentrant_dispatch(&bus, &trace)?;
    aborts_on_error(&bus, &trace);
    same_payload_identity(&trace);
    let expected = include_str!("../../../evidence/parity/mitt/dispatch.txt");
    assert_eq!(&*trace.borrow(), &expected.lines().collect::<Vec<_>>());
    Ok(())
}

fn reentrant_dispatch(bus: &Emitter, trace: &Trace) -> Result<()> {
    let tick = Key::Name("tick");
    let pending = listener(trace, "pending", false);
    let before = listener(trace, "before", true);
    let survivor = listener(trace, "survivor", true);
    let after: Handler = {
        let all = Rc::downgrade(bus.all());
        let after = listener(trace, "after", true);
        let added = listener(trace, "added", true);
        let survivor = Rc::clone(&survivor);
        Rc::new(move |key, value| {
            after(key, value)?;
            if *value == Some("outer")
                && let Some(all) = all.upgrade()
            {
                let bus = Mitt::with_registry(all);
                bus.off(&Wildcard, Some(&survivor));
                bus.on(Wildcard, Rc::clone(&added));
            }
            Ok(())
        })
    };
    bus.on(Event(tick), {
        let all = Rc::downgrade(bus.all());
        let edit = listener(trace, "edit", false);
        let late = listener(trace, "late", false);
        let pending = Rc::clone(&pending);
        let before = Rc::clone(&before);
        Rc::new(move |key, value| {
            edit(key, value)?;
            if *value == Some("outer")
                && let Some(all) = all.upgrade()
            {
                let bus = Mitt::with_registry(all);
                bus.off(&Event(tick), Some(&pending));
                bus.on(Event(tick), Rc::clone(&late));
                bus.off(&Wildcard, Some(&before));
                bus.on(Wildcard, Rc::clone(&after));
                bus.on(Wildcard, Rc::clone(&survivor));
                bus.emit(&tick, &Some("nested"))?;
            }
            Ok(())
        })
    });
    bus.on(Event(tick), pending);
    bus.on(Wildcard, before);
    emit(bus, tick, Some("outer"))?;
    emit(bus, tick, Some("next"))?;
    bus.off(&Wildcard, None);
    emit(bus, Key::Name("unobserved"), None)?;
    bus.all().borrow_mut().clear();
    Ok(())
}

fn aborts_on_error(bus: &Emitter, trace: &Trace) {
    let fault = Rc::new(Cell::new(0));
    let key = Key::Name("fault");
    let fail = |label: &'static str| -> Handler {
        let trace = Rc::clone(trace);
        let fault = Rc::clone(&fault);
        Rc::new(move |_, _| {
            trace.borrow_mut().push(label.into());
            Err(Rc::clone(&fault))
        })
    };
    bus.on(Event(key), fail("exact-fault"));
    bus.on(Event(key), listener(trace, "never", false));
    bus.on(Wildcard, listener(trace, "never", true));
    assert!(bus.emit(&key, &None).is_err_and(|e| Rc::ptr_eq(&e, &fault)));
    trace.borrow_mut().push("caught:exact".into());
    bus.all().borrow_mut().clear();
    bus.on(
        Event(key),
        listener(trace, "exact-before-wildcard-error", false),
    );
    bus.on(Wildcard, fail("wildcard-fault"));
    bus.on(Wildcard, listener(trace, "never", true));
    assert!(
        bus.emit(&key, &Some("x"))
            .is_err_and(|e| Rc::ptr_eq(&e, &fault))
    );
    trace.borrow_mut().push("caught:wildcard".into());
}

fn same_payload_identity(trace: &Trace) {
    let bus: Mitt<Key, Rc<Cell<u8>>> = Mitt::new();
    let key = Key::Name("object");
    let payload = Rc::new(Cell::new(0));
    bus.on(Event(key), {
        let payload = Rc::clone(&payload);
        Rc::new(move |_, value| {
            assert!(Rc::ptr_eq(&payload, value));
            value.set(value.get() + 1);
            Ok(())
        })
    });
    bus.on(Wildcard, {
        let payload = Rc::clone(&payload);
        let trace = Rc::clone(trace);
        Rc::new(move |tag, value| {
            assert!(*tag == key && Rc::ptr_eq(&payload, value));
            trace.borrow_mut().push(format!("object:{}", value.get()));
            Ok(())
        })
    });
    assert_eq!(bus.emit(&key, &payload), Ok(()));
}
