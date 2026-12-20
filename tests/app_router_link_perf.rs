//! Time nested alias link resolution with a fixed synthetic route table.

use std::hint::black_box;
use std::time::Instant;

use anyhow::Result;
use apex::app::{PathPattern, RouteRecord, RouterV2};

const GROUPS: usize = 96;
const LINKS: usize = 1024;

fn routes() -> Vec<RouteRecord> {
    let mut routes = vec![RouteRecord::new("/", "Home")];
    for group in 0..GROUPS {
        routes.push(
            RouteRecord::new(format!("/team/{group}"), "Team")
                .with_alias(format!("/t/{group}"))
                .with_child(RouteRecord::new("", "Summary").with_alias("summary"))
                .with_child(
                    RouteRecord::new("work/:id", "Work")
                        .with_alias("todo/:id")
                        .with_child(RouteRecord::new("audit", "Audit").with_alias("changes")),
                ),
        );
    }
    routes
}

#[test]
fn path_patterns_keep_public_scores_and_raw_wildcard_captures() -> Result<()> {
    for (pattern, input, score) in [
        ("/", "/", vec![5]),
        (r"/users/:id(\d+)", "/users/42", vec![4, 3, 5]),
        ("/a//b", "/a//b", vec![4, 4, 4, 5]),
        ("/files/*tail", "/files", vec![4, 1]),
        ("/files/*tail", "/files/a%2Fb/c", vec![4, 1]),
    ] {
        let matched = PathPattern::parse(pattern).match_path(input);
        let (actual, params) = matched.ok_or_else(|| anyhow::anyhow!("{pattern}: {input}"))?;
        assert_eq!(actual, score);
        if input.ends_with("/a%2Fb/c") {
            assert_eq!(params["tail"], "a%2Fb/c");
        }
    }
    Ok(())
}

#[test]
fn nested_aliases_preserve_sibling_record_identity_and_history() -> Result<()> {
    let mut router = RouterV2::new(routes(), "/");
    for group in [0, GROUPS / 2, GROUPS - 1] {
        let alias = format!("/t/{group}/todo/%31/changes");
        let canonical = format!("/team/{group}/work/1/audit");
        let state = router.navigate(&alias)?;
        let patterns: Vec<_> = state
            .matched()
            .iter()
            .map(|record| record.pattern())
            .collect();
        assert_eq!(
            patterns,
            [
                format!("/team/{group}"),
                format!("/team/{group}/work/:id"),
                format!("/team/{group}/work/:id/audit"),
            ]
        );
        assert_eq!(state.params()["id"], "1");
        assert!(
            router
                .link_state(&canonical, false, false)
                .is_exact_active()
        );
        assert!(
            router
                .link_state(&format!("/t/{group}/summary"), false, false)
                .is_active()
        );
        assert!(
            !router
                .link_state(
                    &format!("/t/{}/todo/1/changes", (group + 1) % GROUPS),
                    false,
                    false
                )
                .is_active()
        );
        router.navigate("/")?;
        assert_eq!(router.back()?.full_path(), alias);
        assert!(
            router
                .link_state(&canonical, false, false)
                .is_exact_active()
        );
        assert_eq!(router.forward()?.full_path(), "/");
        assert!(!router.link_state(&canonical, false, false).is_active());
    }
    assert!(!router.link_state("/unknown", false, false).is_active());
    Ok(())
}

#[test]
#[ignore = "local timing probe; no machine-independent threshold"]
#[expect(clippy::print_stdout, reason = "export measured timing samples")]
fn nested_alias_link_resolution() {
    let links: Vec<_> = (0..LINKS)
        .map(|i| match i % 4 {
            0 => format!("/t/{}/todo/%31/changes", GROUPS / 2),
            1 => format!("/t/{}/summary", GROUPS / 2),
            2 => format!("/team/{}/work/2/audit", (i * 17 + 1) % GROUPS),
            _ => format!("/unknown/{i}"),
        })
        .collect();
    let initial = format!("/team/{}/work/1/audit", GROUPS / 2);
    println!("sample\tinit_ns\tlookup_total_ns");
    for sample in 0..=7 {
        let records = routes();
        let start = Instant::now();
        let router = RouterV2::new(black_box(records), black_box(&initial));
        let init = start.elapsed();
        let start = Instant::now();
        let (mut active, mut exact) = (0, 0);
        for url in &links {
            let state = black_box(&router).link_state(black_box(url), false, false);
            active += usize::from(state.is_active());
            exact += usize::from(state.is_exact_active());
        }
        let lookup = start.elapsed();
        assert_eq!((active, exact), (LINKS / 2, LINKS / 4));
        if sample != 0 {
            println!("{sample}\t{}\t{}", init.as_nanos(), lookup.as_nanos());
        }
    }
}
