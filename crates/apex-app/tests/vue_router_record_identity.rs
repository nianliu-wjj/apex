//! Compare record identity, decoded params, and history against Vue Router 5.6.1.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::{Result, bail};
use apex_app::{
    NavigationFailureKind, RoutePropsMode, RouteRecord, RouterV2, RouterV2GuardOutcome,
};

const STEPS: &str = include_str!("../../../evidence/parity/vue-router/record-steps.tsv");
const REFERENCE: &str =
    include_str!("../../../evidence/parity/vue-router/vue-router-record-identity.tsv");

#[test]
fn aliases_and_parameter_encodings_keep_canonical_record_identity() -> Result<()> {
    let account = RouteRecord::new("/account/:id", "Account")
        .with_alias("/profile/:id")
        .with_name("account");
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home").with_name("home"),
            account,
            RouteRecord::new("/archive/:id", "Account").with_name("archive"),
            RouteRecord::new("/documents/:folder", "Documents")
                .with_name("documents")
                .with_child(
                    RouteRecord::new("page/:id", "Page")
                        .with_name("page")
                        .with_alias("/entry/:folder/:id"),
                ),
        ],
        "/",
    );
    let guard_calls = Rc::new(Cell::new(0));
    let calls = Rc::clone(&guard_calls);
    router.add_guard(move |_, _, _| {
        calls.set(calls.get() + 1);
        RouterV2GuardOutcome::Allow
    });

    assert_eq!(STEPS.lines().count(), REFERENCE.lines().count());
    for (step, expected) in STEPS.lines().zip(REFERENCE.lines()) {
        let (operation, input) = step.split_once('\t').unwrap_or((step, ""));
        let previous_calls = guard_calls.get();
        let result = match operation {
            "push" => router.navigate(input),
            "back" => router.back(),
            "forward" => router.forward(),
            _ => bail!("unrecognized step: {step}"),
        };
        let status = match result {
            Ok(_) => "ok",
            Err(NavigationFailureKind::Duplicated(_)) => {
                assert_eq!(guard_calls.get(), previous_calls);
                "duplicated"
            }
            Err(error) => bail!("{step}: {error:?}"),
        };
        let state = router.current();
        let name = state
            .matched()
            .last()
            .and_then(|record| record.name())
            .unwrap_or_default();
        let param = |key| state.params().get(key).map_or("", String::as_str);
        let actual = format!(
            "{operation}\t{status}\t{name}\t{:?}\t{:?}\t{:?}\t{}",
            state.full_path(),
            param("id"),
            param("folder"),
            state.matched().len()
        );
        assert_eq!(actual, expected, "{step}");
    }
    Ok(())
}

#[test]
fn decodes_atomically_after_matching_and_before_projecting_props_and_loading() -> Result<()> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home"),
            RouteRecord::new(r"/digits/:id(\d+)", "Digits"),
            RouteRecord::new("/record/:id", "Record")
                .with_props_mode(RoutePropsMode::Params)
                .with_loader(|params, _| Ok(params["id"].clone())),
        ],
        "/",
    );
    assert!(matches!(
        router.navigate("/digits/%31"),
        Err(NavigationFailureKind::MatcherNotFound(_))
    ));
    let state = router.navigate("/record/a%2Fb%2Bc")?;
    assert_eq!(state.params()["id"], "a/b+c");
    assert_eq!(state.matched()[0].props()["id"], "a/b+c");
    assert_eq!(state.matched()[0].loaded_data(), Some("a/b+c"));
    Ok(())
}
