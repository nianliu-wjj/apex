//! Compare active link classes and aria-current with Vue Router 5.6.1.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::{Context, Result};
use apex_app::{RouteMatchOptions, RouteRecord, RouterV2, RouterV2GuardOutcome};

const STEPS: &str = include_str!("../../../evidence/parity/vue-router/link-steps.tsv");
const REFERENCE: &str = include_str!("../../../evidence/parity/vue-router/vue-router-links.tsv");

#[test]
fn link_activity_matches_vue_router() -> Result<()> {
    let mut router = RouterV2::with_match_options(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/docs/:folder", "Docs")
                .with_alias("/manual/:folder")
                .with_child(RouteRecord::new("", "Overview").with_alias("intro"))
                .with_child(RouteRecord::new("topics/:id", "Topic").with_alias("read/:id"))
                .with_child(
                    RouteRecord::new("/reader/:folder/:id", "Reader").with_alias("article/:id"),
                ),
            RouteRecord::new("/docs/:folder/single", "Standalone"),
            RouteRecord::new("/legacy/:folder", "Legacy").with_redirect("/docs/a"),
            RouteRecord::new("/strict", "Strict")
                .with_alias("/Strict")
                .with_strict(true)
                .with_sensitive(true),
            RouteRecord::new("/strict", "Loose")
                .with_strict(false)
                .with_sensitive(false),
            RouteRecord::new("/root", "Root")
                .with_alias("/r")
                .with_child(
                    RouteRecord::new("/root", "Default")
                        .with_alias("default")
                        .with_sensitive(true),
                )
                .with_child(
                    RouteRecord::new("", "Summary")
                        .with_alias("summary")
                        .with_sensitive(false),
                ),
        ],
        "/",
        RouteMatchOptions::default(),
    );
    assert_eq!(STEPS.lines().count(), REFERENCE.lines().count());
    for (step, expected) in STEPS.lines().zip(REFERENCE.lines()) {
        let (current, target) = step.split_once('\t').context("missing link target")?;
        if router.current().full_path() != current {
            router.navigate(current)?;
        }
        let state = router.link_state(target, false, false);
        let actual = format!(
            "{step}\t{}\t{}\t{}",
            u8::from(state.is_active()),
            u8::from(state.is_exact_active()),
            state.aria_current().unwrap_or("-")
        );
        assert_eq!(actual, expected, "{step}");
    }
    Ok(())
}

#[test]
fn link_activity_follows_restored_history_without_loading_targets() -> Result<()> {
    let load_calls = Rc::new(Cell::new(0));
    let calls = Rc::clone(&load_calls);
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/record/:id", "Record")
                .with_alias("/alias/:id")
                .with_loader(move |_, _| {
                    calls.set(calls.get() + 1);
                    Ok(String::new())
                }),
        ],
        "/alias/one",
    );
    router.navigate("/")?;
    let guard_calls = Rc::new(Cell::new(0));
    let calls = Rc::clone(&guard_calls);
    router.add_guard(move |_, _, _| {
        calls.set(calls.get() + 1);
        RouterV2GuardOutcome::Allow
    });
    router.back()?;
    let plain = router.link_state("/record/one", false, false);
    assert!(plain.is_exact_active());
    assert!(plain.should_intercept_click());
    for (meta, ctrl) in [(true, false), (false, true), (true, true)] {
        let modified = router.link_state("/record/one", meta, ctrl);
        assert!(modified.is_exact_active());
        assert!(!modified.should_intercept_click());
    }
    assert!(!router.link_state("/record/two", false, false).is_active());
    router.forward()?;
    assert!(!router.link_state("/record/one", false, false).is_active());
    assert_eq!(load_calls.get(), 1);
    assert_eq!(guard_calls.get(), 0);
    Ok(())
}
