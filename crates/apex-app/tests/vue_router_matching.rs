//! Compare global and record-level options against Vue Router 5.6.1.

use anyhow::{Result, bail};
use apex_app::{NavigationFailureKind, RouteMatchOptions, RouteRecord, RouterV2};

const STEPS: &str = include_str!("../../../evidence/parity/vue-router/matching-steps.tsv");
const REFERENCE: &str = include_str!("../../../evidence/parity/vue-router/vue-router-matching.tsv");

fn routes() -> Vec<RouteRecord> {
    let record = |path: &str, name: &str| RouteRecord::new(path, name).with_name(name);
    vec![
        record("/", "home"),
        record("/Docs", "docs").with_alias("/Guide"),
        record("/Teams/", "teams"),
        record("/Account/:id", "account").with_child(record("Edit", "edit")),
        record("/Release/:tag([a-z0-9-]+)", "release"),
        record("/Choice/:mode(show|hide)", "choice"),
        record("/Entry/:id", "entry"),
        record("/Entry/fixed", "fixed"),
        record("/Middle//Tail", "middle"),
        record("/Choose", "bare"),
        record("/Choose/", "slash"),
        record("/Café", "accent"),
        record("/Σ", "sigma"),
        record("/K", "ascii"),
        record("/ß", "sharp"),
        record("/𐐀", "astral"),
        record("/Policy/", "policy")
            .with_alias("/PolicyAlias/")
            .with_strict(true),
        record("/Loose/", "loose")
            .with_alias("/Lax/")
            .with_strict(false)
            .with_sensitive(false)
            .with_child(record("Child", "child")),
        record("/Internal/:mode(on|off)", "internal")
            .with_alias("/Ops/:mode(on|off)")
            .with_sensitive(true),
        record("/Workspace", "workspace")
            .with_strict(true)
            .with_sensitive(true)
            .with_child(record("Browse", "browse"))
            .with_child(
                record("Exact", "strict-child")
                    .with_strict(true)
                    .with_sensitive(true),
            ),
        record("/Rank", "rank-loose"),
        record("/Rank", "rank-sensitive").with_sensitive(true),
        record("/Rank", "rank-strict").with_strict(true),
        record("/Multi/Rank", "multi-strict").with_strict(true),
        record("/Multi/Rank", "multi-sensitive").with_sensitive(true),
    ]
}

#[test]
fn global_and_record_options_match_vue_without_rewriting_urls_or_captures() -> Result<()> {
    assert_eq!(STEPS.lines().count(), REFERENCE.lines().count());
    for (step, expected) in STEPS.lines().zip(REFERENCE.lines()) {
        let Some((mode, input)) = step.split_once('\t') else {
            bail!("malformed step: {step}");
        };
        let mut options = RouteMatchOptions::default();
        match mode {
            "default" => {}
            "strict" => options.strict = true,
            "sensitive" => options.sensitive = true,
            "exact" => {
                options.strict = true;
                options.sensitive = true;
            }
            _ => bail!("unrecognized match options: {mode}"),
        }
        let router = RouterV2::with_match_options(routes(), input, options);
        let state = router.current();
        let name = state
            .matched()
            .last()
            .and_then(|record| record.name())
            .unwrap_or("-");
        let param = ["id", "tag", "mode"]
            .into_iter()
            .find_map(|key| state.params().get(key))
            .map_or("", String::as_str);
        let actual = format!(
            "{mode}\t{:?}\t{name}\t{param:?}\t{}",
            state.full_path(),
            state.matched().len()
        );
        assert_eq!(actual, expected, "{step}");
    }
    Ok(())
}

#[test]
fn navigation_uses_the_same_options_but_keeps_parameter_case_significant() -> Result<()> {
    let mut router = RouterV2::with_match_options(routes(), "/", RouteMatchOptions::default());
    assert_eq!(router.navigate("/ACCOUNT/Ab/edit/")?.params()["id"], "Ab");
    assert!(matches!(
        router.navigate("/account/Ab/EDIT"),
        Err(NavigationFailureKind::Duplicated(_))
    ));
    assert_eq!(router.navigate("/account/ab/Edit")?.params()["id"], "ab");
    assert_eq!(router.back()?.full_path(), "/ACCOUNT/Ab/edit/");
    assert_eq!(
        router.navigate("/policyalias/")?.full_path(),
        "/policyalias/"
    );
    assert!(matches!(
        router.navigate("/policyalias"),
        Err(NavigationFailureKind::MatcherNotFound(_))
    ));
    assert!(matches!(
        router.navigate("/Policy/"),
        Err(NavigationFailureKind::Duplicated(_))
    ));
    assert_eq!(
        RouterV2::new(routes(), "/lax/")
            .current()
            .matched()
            .first()
            .and_then(|matched| matched.name()),
        Some("loose")
    );
    assert!(matches!(
        RouterV2::new(routes(), "/").navigate("/docs/"),
        Err(NavigationFailureKind::MatcherNotFound(_))
    ));
    Ok(())
}
