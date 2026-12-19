//! 生态缺口补强验收测试（Pinia / Vue Router / Anime.js / QR SVG & Alpha / Less 高阶语法）。

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use apex::app::{LazyStoreRegistry, PathPattern, ReactiveStore, RouteRecord, RouterV2, StoreValue};
use apex::components::css::expand_less_with_imports;
use apex::components::widgets::{QrCodeCorrection, QrCodeModel, QrCodeRenderOptions};
use apex::core::Color;
use apex::reactive::Reactive;
use apex::runtime::{Easing, TimeUnit, TimelineDsl};

#[test]
fn pinia_setup_error_leaves_no_half_initialized_store_and_ssr_hydrate_works() {
    let graph = Reactive::default();
    let registry = LazyStoreRegistry::new();
    let attempt = Rc::new(Cell::new(0u32));
    let attempt_clone = Rc::clone(&attempt);
    let graph_clone = graph.clone();

    registry.define_setup_fallible("auth", move || {
        let count = attempt_clone.get() + 1;
        attempt_clone.set(count);
        if count == 1 {
            return Err(String::from("token endpoint unreachable"));
        }
        let mut init = BTreeMap::new();
        init.insert(String::from("user"), StoreValue::Str(String::from("guest")));
        init.insert(String::from("visits"), StoreValue::Int(1));
        Ok(Rc::new(ReactiveStore::new(
            graph_clone.clone(),
            "auth",
            init,
        )))
    });

    // 首次 setup 失败绝不留下半成品实例。
    assert!(registry.try_store("auth").is_err());
    assert!(!registry.is_initialized("auth"));

    // 条件满足后第二次重试成功初始化。
    let store = registry
        .try_store("auth")
        .ok()
        .flatten()
        .unwrap_or_else(|| unreachable!("second attempt must succeed"));
    assert!(registry.is_initialized("auth"));
    assert_eq!(
        store.field("user"),
        Some(StoreValue::Str(String::from("guest")))
    );

    // SSR 共享根状态注水与脱水往返。
    let mut root_payload = BTreeMap::new();
    let mut auth_patch = BTreeMap::new();
    auth_patch.insert(String::from("user"), StoreValue::Str(String::from("alice")));
    auth_patch.insert(String::from("visits"), StoreValue::Int(42));
    root_payload.insert(String::from("auth"), auth_patch);
    registry.hydrate_all(root_payload);
    assert_eq!(
        store.field("user"),
        Some(StoreValue::Str(String::from("alice")))
    );
    let dehydrated = registry.dehydrate_all();
    assert_eq!(
        dehydrated.get("auth").and_then(|m| m.get("visits")),
        Some(&StoreValue::Int(42))
    );

    // 显式销毁从共享根状态中移除并标记 disposed。
    assert!(registry.dispose_store("auth"));
    assert!(store.is_disposed());
    assert!(!registry.is_initialized("auth"));
}

#[test]
fn vue_router_ranks_specificity_resolves_anchors_and_link_states() {
    let static_pat = PathPattern::parse("/users/me");
    let constrained_pat = PathPattern::parse("/users/:id(\\d+)");
    let generic_pat = PathPattern::parse("/users/:slug");
    let wildcard_pat = PathPattern::parse("/users/*rest");
    assert!(static_pat.specificity_score() > constrained_pat.specificity_score());
    assert!(constrained_pat.specificity_score() > generic_pat.specificity_score());
    assert!(generic_pat.specificity_score() > wildcard_pat.specificity_score());

    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/users/*rest", "CatchAll"),
            RouteRecord::new("/users/:slug", "UserSlug"),
            RouteRecord::new("/users/:id(\\d+)", "UserNumeric"),
            RouteRecord::new("/users/me", "CurrentUser"),
        ],
        "/users/me",
    );
    let ranked = router.rank_matching_patterns("/users/123");
    assert_eq!(
        ranked,
        vec![
            String::from("/users/:id(\\d+)"),
            String::from("/users/:slug"),
            String::from("/users/*rest"),
        ]
    );

    router.register_scroll_anchor("specs", 0.0, 480.0);
    let state = router
        .navigate("/users/123#specs")
        .unwrap_or_else(|err| unreachable!("navigation must succeed: {err:?}"));
    assert_eq!(router.resolve_scroll_target(&state), (0.0, 480.0));
}

#[test]
fn anime_nested_timelines_time_units_and_lifecycle_callbacks_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut child = TimelineDsl::new();
    child.add_in_unit(
        "opacity",
        0.0,
        1.0,
        0.5,
        TimeUnit::Seconds,
        Easing::Linear,
        None,
    )?;

    let mut parent = TimelineDsl::new();
    parent.add_in_unit(
        "x",
        0.0,
        100.0,
        500.0,
        TimeUnit::Milliseconds,
        Easing::Linear,
        None,
    )?;
    parent.add_nested(&child, Some("+=250"))?;
    assert!((parent.total_duration_milliseconds() - 1_250.0).abs() < 1e-3);

    let began = Rc::new(Cell::new(0u32));
    let updates = Rc::new(RefCell::new(Vec::<f32>::new()));
    let completed = Rc::new(Cell::new(false));
    let began_c = Rc::clone(&began);
    let updates_c = Rc::clone(&updates);
    let completed_c = Rc::clone(&completed);

    parent.on_begin(move || began_c.set(began_c.get() + 1));
    parent.on_update(move |p| updates_c.borrow_mut().push(p));
    parent
        .completion()
        .on_complete(move || completed_c.set(true));

    parent.advance(Duration::from_millis(500));
    assert_eq!(began.get(), 1);
    assert!(!completed.get());
    assert!((parent.sample_target("x").unwrap_or_default() - 100.0).abs() < 1e-2);

    parent.advance(Duration::from_millis(500));
    assert_eq!(began.get(), 1);
    // 1000ms 时子时间轴（750..1250ms）正好过半 -> opacity ≈ 0.5。
    assert!((parent.sample_target("opacity").unwrap_or_default() - 0.5).abs() < 1e-2);

    parent.advance(Duration::from_millis(300));
    assert!(completed.get());
    assert_eq!(updates.borrow().len(), 3);
    assert!((*updates.borrow().last().unwrap_or(&0.0) - 1.0).abs() < 1e-4);
    Ok(())
}

#[test]
fn qr_code_svg_exact_size_padding_alpha_and_icon_slot_work()
-> Result<(), Box<dyn std::error::Error>> {
    let model = QrCodeModel::encode_text("https://apex.dev", QrCodeCorrection::High)?;
    let opts = QrCodeRenderOptions::default()
        .with_colors(Color::rgb(17, 24, 39), Color::rgb(255, 255, 255))
        .with_alpha(230, 128)
        .with_target_size_px(240)
        .with_padding_px(16)
        .with_icon_size_pct(20);
    let svg = model.to_svg(&opts, Some("https://apex.dev/logo.png"));
    assert!(svg.contains("width=\"240\" height=\"240\""));
    assert!(svg.contains("rgba(17,24,39,"));
    assert!(svg.contains("rgba(255,255,255,"));
    assert!(svg.contains("<image href=\"https://apex.dev/logo.png\""));

    let slot_svg = model.to_svg(&opts, None);
    assert!(slot_svg.contains("data-role=\"qr-icon-slot\""));
    Ok(())
}

#[test]
fn less_imports_cycle_guard_mixins_and_extend_work() {
    let source = r#"
@import "tokens.less";
@import "cycle.less";
.pad(@n) when (@n > 10) { padding: @n; }
.base-btn { display: flex; }
.primary-btn:extend(.base-btn) { .pad(16px); .pad(4px); }
"#;
    let expanded = expand_less_with_imports(source, &|path| match path {
        "tokens.less" => Some(String::from("@brand: #2563eb;")),
        // 制造相互循环引用验证防死锁。
        "cycle.less" => Some(String::from(
            "@import \"cycle.less\";\n.cycle-ok { gap: 4px; }",
        )),
        _ => None,
    });
    assert!(expanded.contains("@brand: #2563eb;"));
    assert!(expanded.contains(".cycle-ok { gap: 4px; }"));
    assert!(expanded.contains(".base-btn, .primary-btn { display: flex; }"));
    assert!(expanded.contains("padding: 16px;"));
    assert!(!expanded.contains("padding: 4px;"));
}
