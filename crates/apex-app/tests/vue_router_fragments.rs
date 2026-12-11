//! Compare native path and fragment transitions against the pinned Vue Router memory history.

use anyhow::{Result, bail};
use apex_app::{NavigationFailureKind, RouteRecord, RouterV2, RouterV2GuardOutcome};
use std::fmt::Write;

const STEPS: &str = include_str!("../../../evidence/parity/vue-router/fragment-steps.tsv");
const REFERENCE: &str =
    include_str!("../../../evidence/parity/vue-router/vue-router-fragments.tsv");

#[test]
fn url_paths_and_fragments_match_vue_router_memory_history() -> Result<()> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new("/docs", "Docs"),
            RouteRecord::new("/docs/", "Docs with trailing slash"),
            RouteRecord::new("/docs/chapter", "Chapter"),
            RouteRecord::new("/docs/section", "Section"),
            RouteRecord::new("/docs/section/../chapter", "Literal"),
            RouteRecord::new("/up", "Up"),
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

#[test]
fn relative_links_and_guard_redirects_use_the_committed_route() -> Result<()> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/docs/chapter", "Chapter"),
            RouteRecord::new("/docs/section", "Section"),
        ],
        "docs/chapter",
    );
    assert_eq!(router.current().path(), "/docs/chapter");
    assert_eq!(router.current().matched().len(), 1);
    assert!(
        router
            .link_state("./chapter#anchor", false, false)
            .is_active()
    );
    assert!(!router.link_state("./section", false, false).is_active());
    router.add_guard(|from, to, _| {
        assert_eq!(from.path(), "/docs/chapter");
        if to == "/gate/blocked" {
            RouterV2GuardOutcome::Redirect(String::from("section?q=guard#target"))
        } else {
            assert_eq!(to, "/docs/section");
            RouterV2GuardOutcome::Allow
        }
    });
    let next = router.navigate("/gate/blocked")?;
    assert_eq!(next.full_path(), "/docs/section?q=guard#target");
    assert_eq!(router.back()?.path(), "/docs/chapter");
    Ok(())
}
