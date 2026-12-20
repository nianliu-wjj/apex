//! Vue Router 5.7.0 重定向与滚动语义回归测试：
//! 静态 `:param` 插值重定向、命名重定向（含参数覆盖与查询串）、函数式动态重定向、
//! 以及 `#hash` 锚点优先于历史滚动恢复的解析优先级。

use std::collections::BTreeMap;

use anyhow::Result;
use apex::app::{RouteRecord, RouterV2, ScrollBehavior};

fn params(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[test]
fn static_redirect_interpolates_params_into_target_path() -> Result<()> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/legacy/:slug", "Legacy").with_redirect("/docs/:slug"),
            RouteRecord::new("/docs/:slug", "Docs"),
        ],
        "/",
    );
    let state = router
        .navigate("/legacy/intro")
        .map_err(|error| anyhow::anyhow!("static redirect failed: {error:?}"))?;
    assert_eq!(state.path(), "/docs/intro");
    assert_eq!(
        state.params().get("slug").map(String::as_str),
        Some("intro")
    );
    Ok(())
}

#[test]
fn named_redirect_replaces_params_and_appends_query() -> Result<()> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/old/:id", "Old").with_named_redirect(
                "user",
                params(&[("id", "42")]),
                "tab=profile",
            ),
            RouteRecord::new("/users/:id", "User").with_name("user"),
        ],
        "/",
    );
    let state = router
        .navigate("/old/7")
        .map_err(|error| anyhow::anyhow!("named redirect failed: {error:?}"))?;
    assert_eq!(state.path(), "/users/42");
    assert_eq!(state.query().get("tab"), Some("profile"));
    Ok(())
}

#[test]
fn dynamic_redirect_can_choose_target_from_params() -> Result<()> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/g/:year/:month", "Archive").with_dynamic_redirect(
                |path, params, _query| {
                    // 月份存在时改用年份归档页，否则保持原路径。
                    let _month = params.get("month")?;
                    params
                        .get("year")
                        .map(|year| format!("/archive/{year}"))
                        .or_else(|| Some(path.to_owned()))
                },
            ),
            RouteRecord::new("/archive/:year", "Archive Year"),
        ],
        "/",
    );
    let state = router
        .navigate("/g/2026/12")
        .map_err(|error| anyhow::anyhow!("dynamic redirect failed: {error:?}"))?;
    assert_eq!(state.path(), "/archive/2026");
    Ok(())
}

#[test]
fn hash_anchor_resolves_before_saved_history_position() {
    let mut scroll = ScrollBehavior::new();
    scroll.save_position("/docs/intro", 0.0, 480.0);
    scroll.register_anchor("#install", 0.0, 120.0);

    // 1. 带 hash 且锚点已注册：锚点优先于保存位置与历史恢复。
    assert_eq!(
        scroll.resolve_navigation_scroll("/docs/intro", "#install", true),
        (0.0, 120.0)
    );
    // 2. 无 hash 且允许恢复：使用保存位置。
    assert_eq!(
        scroll.resolve_navigation_scroll("/docs/intro", "", true),
        (0.0, 480.0)
    );
    // 3. 无 hash 且不可恢复：回到原点。
    assert_eq!(
        scroll.resolve_navigation_scroll("/docs/intro", "", false),
        (0.0, 0.0)
    );
    // 4. hash 未注册时回退到历史恢复。
    assert_eq!(
        scroll.resolve_navigation_scroll("/docs/intro", "#unknown", true),
        (0.0, 480.0)
    );
}

#[test]
fn navigation_applies_registered_hash_anchor() -> Result<()> {
    let mut router = RouterV2::new(vec![RouteRecord::new("/guide", "Guide")], "/");
    router.save_scroll(0.0, 300.0);
    router.register_scroll_anchor("#step-two", 0.0, 88.0);
    let state = router
        .navigate("/guide#step-two")
        .map_err(|error| anyhow::anyhow!("hash navigation failed: {error:?}"))?;
    assert_eq!(state.hash(), "#step-two");
    assert_eq!(state.scroll(), (0.0, 88.0));
    Ok(())
}
