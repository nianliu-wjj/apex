//! Dynamic registration, removal, and history identities against Vue Router 5.7.0.

use std::{cell::Cell, collections::BTreeMap, rc::Rc};

use anyhow::{Context, Result};
use apex_app::{
    NavigationFailureKind, RouteRecord, RouteRegistrationError, RouterV2, RouterV2GuardOutcome,
};

const STEPS: &str = include_str!("../../../evidence/parity/vue-router/dynamic-steps.tsv");
const REFERENCE: &str = include_str!("../../../evidence/parity/vue-router/vue-router-dynamic.tsv");

fn record(path: &str, name: &str) -> RouteRecord {
    RouteRecord::new(path, name).with_name(name)
}

fn fixture(kind: &str) -> Result<RouteRecord> {
    Ok(match kind {
        "root-old" => record("/old", "change")
            .with_alias("/old-alias")
            .with_child(record("leaf", "leaf").with_alias("entry")),
        "root-new" => record("/new", "change")
            .with_alias("/new-alias")
            .with_child(record("leaf", "leaf").with_alias("entry")),
        "dynamic-child" => record("new", "child")
            .with_alias("alias-new")
            .with_child(record("part", "part")),
        "default-child" => record("", "overview").with_alias("overview"),
        "rank-second" => record("/rank/:key", "second"),
        "nameless" => RouteRecord::new("/loose", "Loose").with_alias("/loose-alias"),
        "duplicates" => record("/duplicates", "duplicates")
            .with_child(record("first", "shared").with_child(record("deep", "deep")))
            .with_child(record("last", "shared").with_alias("second")),
        "fallback-root" => record("/orphan", "orphan"),
        "same-old" => record("/same", "same")
            .with_alias("/s")
            .with_meta("revision", "old"),
        "same-new" => record("/same", "same")
            .with_alias("/s")
            .with_meta("revision", "new"),
        "relative-root" => record("relative", "invalid"),
        _ => anyhow::bail!("unknown fixture {kind}"),
    })
}

fn routes(router: &RouterV2) -> String {
    let entries: Vec<_> = router
        .get_routes()
        .map(|entry| {
            format!(
                "{}|{}|{}",
                entry.path(),
                entry.name().unwrap_or("-"),
                entry.alias_of().unwrap_or("-")
            )
        })
        .collect();
    if entries.is_empty() {
        String::from("-")
    } else {
        entries.join(";")
    }
}

#[test]
fn dynamic_routes_match_frozen_latest_reference() -> Result<()> {
    let mut router = RouterV2::new(
        vec![
            record("/", "home"),
            record("/p", "parent")
                .with_alias("/a")
                .with_child(record("legacy", "legacy").with_alias("old")),
            record("/rank/:id", "first"),
        ],
        "/",
    );
    let mut handles = BTreeMap::new();
    assert_eq!(STEPS.lines().count(), REFERENCE.lines().count());
    for (step, expected) in STEPS.lines().zip(REFERENCE.lines()) {
        let parts: Vec<_> = step.split('\t').collect();
        let arg = parts.get(1).context("missing argument")?;
        let outcome = match parts[0] {
            "add" => {
                let kind = parts.get(2).context("missing fixture")?;
                let parent = parts.get(3).context("missing parent")?;
                let result = if *parent == "-" {
                    router.add_route(fixture(kind)?)
                } else {
                    router.add_child_route(parent, fixture(kind)?)
                };
                match result {
                    Ok(handle) => {
                        handles.insert(*arg, handle);
                        String::from("added")
                    }
                    Err(RouteRegistrationError::RelativeRoot(_)) if *kind == "relative-root" => {
                        String::from("invalid")
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            "push" => match router.navigate(arg) {
                Ok(_) => String::from("committed"),
                Err(NavigationFailureKind::Duplicated(_)) => String::from("duplicate"),
                Err(error) => return Err(error.into()),
            },
            "missing" => {
                assert!(
                    matches!(
                        router.navigate(arg),
                        Err(NavigationFailureKind::MatcherNotFound(_))
                    ),
                    "{step}"
                );
                String::from("unmatched")
            }
            "remove-handle" => {
                router.remove_registration(handles.get(arg).context("unknown handle")?);
                String::from("removed")
            }
            "remove-name" => {
                router.remove_route(arg);
                String::from("removed")
            }
            "has" => u8::from(router.has_route(arg)).to_string(),
            "clear" => {
                router.clear_routes();
                String::from("cleared")
            }
            "back" => {
                router.back()?;
                String::from("restored")
            }
            "forward" => {
                router.forward()?;
                String::from("restored")
            }
            other => anyhow::bail!("unknown operation {other}"),
        };
        let current = router.current();
        let matched = current
            .matched()
            .iter()
            .map(|entry| entry.name().unwrap_or("-"))
            .collect::<Vec<_>>()
            .join("|");
        let actual = format!(
            "{step}\t{outcome}\t{}\t{}\t{}\t{}",
            current.full_path(),
            if matched.is_empty() { "-" } else { &matched },
            current.meta().get("revision").map_or("-", String::as_str),
            routes(&router)
        );
        assert_eq!(actual, expected, "{step}");
    }
    Ok(())
}

#[test]
fn handles_validation_and_navigation_generation_preserve_existing_routes() -> Result<()> {
    let mut router = RouterV2::new(
        vec![record("/p", "parent").with_child(record("leaf", "leaf"))],
        "/p/leaf",
    );
    let original = router.current().clone();
    let table = routes(&router);
    for invalid in [
        record("relative", "parent"),
        record("/bad", "parent").with_alias("relative"),
    ] {
        assert!(matches!(
            router.add_route(invalid),
            Err(RouteRegistrationError::RelativeRoot(_))
        ));
        assert_eq!(routes(&router), table);
    }
    for invalid in [
        record("x", "parent"),
        record("x", "new").with_child(record("y", "parent")),
    ] {
        assert!(matches!(
            router.add_child_route("parent", invalid),
            Err(RouteRegistrationError::AncestorName(_))
        ));
        assert_eq!(routes(&router), table);
    }
    assert_eq!(router.current(), &original);
    let token = router.begin_navigation();
    let handle = router.add_child_route("parent", record("new", "new"))?;
    assert_eq!(
        router.navigate_with_token(token, "/p/new")?.matched().len(),
        2
    );
    let mut foreign = RouterV2::new(vec![record("/p", "parent")], "/p");
    assert!(!foreign.remove_registration(&handle));
    assert!(foreign.has_route("parent"));
    assert!(router.remove_registration(&handle));
    assert!(!router.remove_registration(&handle));
    assert!(router.has_route("leaf"));
    Ok(())
}

#[test]
fn removed_and_replaced_records_do_not_inherit_old_activity_or_reuse_ids() -> Result<()> {
    let mut router = RouterV2::new(vec![record("/", "home")], "/");
    for revision in 0..100 {
        let first = router.add_route(
            record("/same", "same")
                .with_alias("/alias")
                .with_meta("revision", revision.to_string()),
        )?;
        router.navigate("/alias")?;
        let snapshot = router.current().clone();
        assert!(router.link_state("/same", false, false).is_exact_active());
        let second = router.add_route(record("/same", "same").with_alias("/alias"))?;
        assert_eq!(router.current(), &snapshot);
        assert!(!router.remove_registration(&first));
        assert!(!router.link_state("/same", false, false).is_active());
        router.navigate("/same")?;
        assert!(router.link_state("/alias", false, false).is_exact_active());
        assert!(router.remove_registration(&second));
        assert_eq!(router.get_routes().count(), 1);
        router.navigate("/")?;
        assert!(router.back()?.matched().is_empty());
        router.forward()?;
    }
    Ok(())
}

#[test]
fn failed_replacement_loader_does_not_move_the_history_cursor() -> Result<()> {
    let mut router = RouterV2::new(vec![record("/", "home"), record("/data", "data")], "/data");
    router.navigate("/")?;
    router.add_route(record("/data", "data").with_loader(|_, _| Err(String::from("offline"))))?;
    assert_eq!(
        router.back(),
        Err(NavigationFailureKind::Aborted(String::from("offline")))
    );
    assert_eq!(router.current().path(), "/");
    assert!(matches!(
        router.forward(),
        Err(NavigationFailureKind::Aborted(_))
    ));
    Ok(())
}

#[test]
fn unrelated_mutations_preserve_history_cache_scroll_and_pending_navigation() -> Result<()> {
    let loads = Rc::new(Cell::new(0));
    let calls = Rc::clone(&loads);
    let mut router = RouterV2::new(
        vec![
            record("/", "home"),
            record("/keep", "keep").with_loader(move |_, _| {
                calls.set(calls.get() + 1);
                Ok(String::from("cached"))
            }),
        ],
        "/keep",
    );
    let guards = Rc::new(Cell::new(0));
    let calls = Rc::clone(&guards);
    router.add_guard(move |_, _, _| {
        calls.set(calls.get() + 1);
        RouterV2GuardOutcome::Allow
    });
    router.save_scroll(4.0, 12.0);
    router.navigate("/")?;
    let snapshot = router.current().clone();
    let token = router.begin_navigation();
    router.add_route(record("/transient", "transient"))?;
    assert!(router.remove_route("transient"));
    assert_eq!(router.current(), &snapshot);
    let restored = router.back()?;
    assert_eq!(restored.scroll(), (4.0, 12.0));
    assert_eq!(restored.matched()[0].loaded_data(), Some("cached"));
    router.forward()?;
    assert_eq!(loads.get(), 1);
    assert_eq!(guards.get(), 1);
    router.clear_routes();
    assert_eq!(router.current(), &snapshot);
    router.add_route(record("/", "replacement"))?;
    assert_eq!(
        router.navigate_with_token(token, "/")?.matched()[0].name(),
        Some("replacement")
    );
    Ok(())
}
