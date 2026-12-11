//! Compare native URL-fragment transitions against the pinned Vue Router memory history.

use anyhow::{Result, bail};
use apex_app::{NavigationFailureKind, RouteRecord, RouterV2, RouterV2GuardOutcome};
use std::fmt::Write;

const STEPS: &str = include_str!("../../../evidence/parity/vue-router/fragment-steps.tsv");
const REFERENCE: &str =
    include_str!("../../../evidence/parity/vue-router/vue-router-fragments.tsv");

#[test]
fn url_fragments_match_vue_router_memory_history() -> Result<()> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/docs", "Docs"),
            RouteRecord::new("/redirect", "Redirect").with_redirect("/docs?q=explicit#here"),
        ],
        "/",
    );
    let mut output = String::new();
    for step in STEPS.lines() {
        let (operation, target) = step.split_once('\t').unwrap_or((step, ""));
        let result = match operation {
            "push" => router.navigate(target),
            "back" => router.back(),
            "forward" => router.forward(),
            _ => bail!("unrecognized step: {step}"),
        };
        let status = match result {
            Ok(_) => "ok",
            Err(NavigationFailureKind::Duplicated(_)) => "duplicated",
            Err(error) => bail!("{step}: {error:?}"),
        };
        let state = router.current();
        writeln!(
            output,
            "{operation}\t{status}\t{:?}\t{:?}\t{:?}\t{:?}\t{}",
            state.path(),
            state.full_path(),
            state.hash(),
            state.query().get("q").unwrap_or_default(),
            state.matched().len(),
        )?;
    }
    assert!(output.lines().eq(REFERENCE.lines()), "{output}");
    Ok(())
}

#[test]
fn initial_url_guards_and_links_separate_fragment_from_route_path() -> Result<()> {
    let mut router = RouterV2::new(
        vec![RouteRecord::new("/docs", "Docs")],
        "/docs?q=start#one%20two",
    );
    let initial = router.current();
    assert_eq!(initial.path(), "/docs");
    assert_eq!(initial.full_path(), "/docs?q=start#one%20two");
    assert_eq!(initial.hash(), "#one two");
    assert_eq!(initial.query().get("q"), Some("start"));
    assert_eq!(initial.matched().len(), 1);
    assert!(router.link_state("#other", false, false).is_active());
    let link = router.link_state("/docs?q=another#anchor", false, true);
    assert_eq!(link.aria_current(), Some("page"));
    assert!(!link.should_intercept_click());
    router.add_guard(|from, path, query| {
        assert_eq!(from.hash(), "#one two");
        assert_eq!(path, "/docs");
        assert_eq!(query.get("q"), Some("guard"));
        RouterV2GuardOutcome::Allow
    });
    let next = router.navigate("?q=guard#third")?;
    assert_eq!(next.hash(), "#third");
    Ok(())
}
