//! Differential state and notification trace for Pinia 4.1.0 options stores.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use apex_app::{PatchKind, ReactiveStore, StoreValue, SubscribeFlush};
use apex_reactive::Reactive;

use StoreValue::{Int, List, Map, Set, Str};

fn fields<const N: usize>(pairs: [(&str, StoreValue); N]) -> BTreeMap<String, StoreValue> {
    pairs
        .into_iter()
        .map(|(key, value)| (key.into(), value))
        .collect()
}

fn set(values: &[&str]) -> StoreValue {
    Set(values
        .iter()
        .map(|value| (*value).into())
        .collect::<BTreeSet<_>>())
}

fn render_fields(fields: &BTreeMap<String, StoreValue>) -> String {
    let entries: Vec<_> = fields
        .iter()
        .map(|(key, value)| format!("{key}={}", render(value)))
        .collect();
    format!("{{{}}}", entries.join(","))
}

fn render(value: &StoreValue) -> String {
    match value {
        Int(n) => n.to_string(),
        Str(s) => s.clone(),
        List(items) => format!(
            "[{}]",
            items.iter().map(render).collect::<Vec<_>>().join(",")
        ),
        Set(items) => format!("<{}>", items.iter().cloned().collect::<Vec<_>>().join(",")),
        Map(items) => render_fields(items),
        other => format!("{other:?}"),
    }
}

#[test]
fn options_store_replays_pinia_4_1_0_patch_and_reset() {
    let store = ReactiveStore::new(
        Reactive::default(),
        "patch-parity",
        fields([
            ("count", Int(1)),
            (
                "prefs",
                Map(fields([
                    ("font", Int(14)),
                    ("items", List(vec![Int(1), Int(2)])),
                    ("tags", set(&["rust"])),
                    ("theme", Str("dark".into())),
                ])),
            ),
        ]),
    );
    let events = Rc::new(RefCell::new(Vec::<String>::new()));
    for (flush, label) in [
        (SubscribeFlush::Sync, "sync"),
        (SubscribeFlush::Post, "post"),
    ] {
        let events = Rc::clone(&events);
        store.subscribe(
            flush,
            true,
            None,
            Rc::new(move |kind, state| {
                let kind = match kind {
                    PatchKind::Direct => "direct",
                    PatchKind::PatchObject => "patch object",
                    PatchKind::PatchFunction => "patch function",
                };
                events
                    .borrow_mut()
                    .push(format!("{label}:{kind}:{}", render_fields(state)));
            }),
        );
    }

    let mut lines = vec!["step\tstate\tnotifications".to_owned()];
    let mut record = |label| {
        let notes = events.take().join("|");
        let notes = if notes.is_empty() { "-" } else { &notes };
        lines.push(format!(
            "{label}\t{}\t{notes}",
            render_fields(&store.snapshot())
        ));
    };
    record("initial");
    store.patch_object(fields([
        ("count", Int(5)),
        ("extra", Int(9)),
        ("remove", Int(0)),
        (
            "prefs",
            Map(fields([
                ("font", Int(16)),
                ("items", List(vec![Int(99)])),
                ("tags", set(&["ui"])),
            ])),
        ),
    ]));
    record("object");
    store.patch_fn(|state| {
        if let Some(Int(count)) = state.get_mut("count") {
            *count += 1;
        }
        state.remove("remove");
        if let Some(Map(prefs)) = state.get_mut("prefs") {
            prefs.remove("theme");
            if let Some(Set(tags)) = prefs.get_mut("tags") {
                tags.insert("native".into());
            }
        }
    });
    record("function");
    store.reset();
    record("reset");
    store.patch_object(BTreeMap::new());
    record("empty-object");
    store.patch_fn(|_| {});
    record("empty-function");

    let expected = include_str!("../../../evidence/parity/pinia/options-patch.tsv");
    assert_eq!(lines, expected.lines().collect::<Vec<_>>());
    assert_eq!(
        store.timeline()[2].patch_kind(),
        Some(PatchKind::PatchFunction)
    );
}
