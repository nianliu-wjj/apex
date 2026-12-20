//! V4 tests for Store v2 (`ReactiveStore`, `LazyStoreRegistry`, `storeToRefs`, `$patch`, `$reset`,
//! `$subscribe`, `$onAction`, HMR, stubs), Bus v2 (`WildcardBus`, `BusEvent`, backpressure), and
//! Router v2 (`PathPattern`, `Query`, nested `OutletContext`, loaders, failures, scroll restore).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use apex::app::{
    ActionPhase, BackpressurePolicy, BusEvent, LazyStoreRegistry, NavigationFailureKind,
    PathPattern, Query, ReactiveStore, RoutePropsMode, RouteRecord, RouterV2, RouterV2GuardOutcome,
    StoreValue, SubscribeFlush, TypedRoute, WildcardBus,
};
use apex::reactive::{Owner, Reactive};

#[test]
fn store_v2_lazy_factory_deep_patch_store_to_refs_actions_and_hmr()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let factory_calls = Rc::new(Cell::new(0_u32));
    let registry = LazyStoreRegistry::new();

    let calls_ref = Rc::clone(&factory_calls);
    let g_ref = graph.clone();
    registry.define_lazy("user", move || {
        calls_ref.set(calls_ref.get() + 1);
        let mut init = BTreeMap::new();
        init.insert(String::from("count"), StoreValue::Int(1));
        init.insert(
            String::from("tags"),
            StoreValue::Set(BTreeSet::from([String::from("rust")])),
        );
        init.insert(
            String::from("items"),
            StoreValue::List(vec![StoreValue::Int(1), StoreValue::Int(2)]),
        );
        init.insert(
            String::from("prefs"),
            StoreValue::Map(BTreeMap::from([
                (String::from("theme"), StoreValue::Str(String::from("dark"))),
                (String::from("font"), StoreValue::Int(14)),
            ])),
        );
        let store = ReactiveStore::new(g_ref.clone(), "user", init);
        store.define_getter("double_count", |fields| {
            match fields.get("count").map(|s| s.get()) {
                Some(StoreValue::Int(n)) => StoreValue::Int(n * 2),
                _ => StoreValue::Int(0),
            }
        });
        Rc::new(store)
    });

    assert!(!registry.is_initialized("user"));
    let s1 = registry.store("user").ok_or("missing lazy store")?;
    let s2 = registry.store("user").ok_or("missing cached store")?;
    assert!(Rc::ptr_eq(&s1, &s2));
    assert_eq!(factory_calls.get(), 1);

    // storeToRefs 严格区分 state Signal 与 getter Computed。
    let refs = s1.store_to_refs();
    assert!(refs.state("count").is_some());
    assert!(refs.getter("double_count").is_some());
    assert!(refs.state("double_count").is_none());
    assert_eq!(s1.getter("double_count"), Some(StoreValue::Int(2)));

    // $subscribe 聚合单次通知、按指针去重、区分 detached 与 Owner 绑定。
    let sub_hits = Rc::new(Cell::new(0_u32));
    let hits_a = Rc::clone(&sub_hits);
    let cb: apex::app::ReactiveStoreSubscriber = Rc::new(move |_kind, _snap| {
        hits_a.set(hits_a.get() + 1);
    });
    let scoped_owner = Owner::default();
    let id1 = s1.subscribe(
        SubscribeFlush::Sync,
        false,
        Some(&scoped_owner),
        Rc::clone(&cb),
    );
    let id2 = s1.subscribe(SubscribeFlush::Sync, false, Some(&scoped_owner), cb);
    assert_eq!(id1, id2);

    // $patch 深合并普通记录、整体替换 Set 和 List，且仅触发一次订阅。
    let mut patch = BTreeMap::new();
    patch.insert(String::from("count"), StoreValue::Int(5));
    patch.insert(
        String::from("tags"),
        StoreValue::Set(BTreeSet::from([String::from("ui")])),
    );
    patch.insert(
        String::from("items"),
        StoreValue::List(vec![StoreValue::Int(99)]),
    );
    patch.insert(
        String::from("prefs"),
        StoreValue::Map(BTreeMap::from([(
            String::from("font"),
            StoreValue::Int(16),
        )])),
    );
    s1.patch_object(patch);
    assert_eq!(sub_hits.get(), 1);
    assert_eq!(s1.getter("double_count"), Some(StoreValue::Int(10)));
    assert_eq!(
        s1.field("tags"),
        Some(StoreValue::Set(BTreeSet::from([String::from("ui")])))
    );
    assert_eq!(
        s1.field("items"),
        Some(StoreValue::List(vec![StoreValue::Int(99)]))
    );
    assert_eq!(
        s1.field("prefs"),
        Some(StoreValue::Map(BTreeMap::from([
            (String::from("theme"), StoreValue::Str(String::from("dark"))),
            (String::from("font"), StoreValue::Int(16)),
        ])))
    );

    // Owner 销毁后非 detached 订阅自动失效。
    drop(scoped_owner);
    s1.patch_fn(|map| {
        map.insert(String::from("count"), StoreValue::Int(7));
    });
    assert_eq!(sub_hits.get(), 1);

    // $onAction Before/After/Error + stub_action 测试替身 + devtools timeline。
    let phases = Rc::new(RefCell::new(Vec::<ActionPhase>::new()));
    let phases_ref = Rc::clone(&phases);
    s1.on_action(Rc::new(move |_name, phase| {
        phases_ref.borrow_mut().push(phase.clone());
    }));
    let ok_res = s1.run_action("save", |_store| Ok(StoreValue::Bool(true)))?;
    assert_eq!(ok_res, StoreValue::Bool(true));
    let err_res = s1.run_action("fail_op", |_| Err(String::from("disk full")));
    assert!(err_res.is_err());
    s1.stub_action("save", Ok(StoreValue::Str(String::from("stubbed"))));
    assert_eq!(
        s1.run_action("save", |_| Ok(StoreValue::Bool(false)))?,
        StoreValue::Str(String::from("stubbed"))
    );
    assert_eq!(
        phases.borrow().as_slice(),
        &[
            ActionPhase::Before,
            ActionPhase::After,
            ActionPhase::Before,
            ActionPhase::Error(String::from("disk full")),
            ActionPhase::Before,
            ActionPhase::After,
        ]
    );

    // HMR 保留现有字段并合并新增默认值。
    s1.hmr_accept(BTreeMap::from([
        (String::from("count"), StoreValue::Int(0)),
        (String::from("new_flag"), StoreValue::Bool(true)),
    ]));
    assert_eq!(s1.field("count"), Some(StoreValue::Int(7)));
    assert_eq!(s1.field("new_flag"), Some(StoreValue::Bool(true)));

    // $reset 回到初始值。
    registry.reset_all();
    assert_eq!(s1.field("count"), Some(StoreValue::Int(1)));
    assert!(!registry.timeline_snapshot().is_empty());
    Ok(())
}

#[test]
fn bus_v2_wildcard_ordering_off_first_and_backpressure() {
    let bus = WildcardBus::with_backpressure(
        |ev: &(String, i32)| ev.0.clone(),
        2,
        BackpressurePolicy::DropOldest,
    );
    let trace = Rc::new(RefCell::new(Vec::<String>::new()));

    let t1 = Rc::clone(&trace);
    let dup_handler: apex::app::BusHandler<(String, i32)> = Rc::new(move |ev| {
        t1.borrow_mut().push(format!("tag:{}", ev.1));
        Ok(())
    });
    let _s1 = bus.on_tag(String::from("click"), Rc::clone(&dup_handler));
    let _s2 = bus.on_tag(String::from("click"), Rc::clone(&dup_handler));

    let t2 = Rc::clone(&trace);
    let _wild = bus.on_any(Rc::new(move |ev| {
        match ev {
            BusEvent::Typed((_, n)) => t2.borrow_mut().push(format!("any:{n}")),
            BusEvent::Any(raw) => {
                if let Some(msg) = raw.downcast_ref::<String>() {
                    t2.borrow_mut().push(format!("raw:{msg}"));
                }
            }
        }
        Ok(())
    }));

    // 重复注册触发两次，且 typed 先于 wildcard。
    assert!(bus.emit(&(String::from("click"), 1)).is_empty());
    assert_eq!(trace.borrow().as_slice(), &["tag:1", "tag:1", "any:1"]);

    // off_first 仅移除首次注册，第二次注册仍保留。
    trace.borrow_mut().clear();
    assert!(bus.off_first(&String::from("click"), &dup_handler));
    assert!(bus.emit(&(String::from("click"), 2)).is_empty());
    assert_eq!(trace.borrow().as_slice(), &["tag:2", "any:2"]);

    // clear_tag 只清该 tag，保留 wildcard；emit_any 仅走 wildcard。
    trace.borrow_mut().clear();
    bus.clear_tag(&String::from("click"));
    assert!(bus.emit_any(Arc::new(String::from("ping"))).is_empty());
    assert_eq!(trace.borrow().as_slice(), &["raw:ping"]);

    // 背压队列溢出计数。
    trace.borrow_mut().clear();
    assert!(bus.enqueue(BusEvent::Typed((String::from("a"), 10))));
    assert!(bus.enqueue(BusEvent::Typed((String::from("a"), 20))));
    assert!(bus.enqueue(BusEvent::Typed((String::from("a"), 30))));
    assert_eq!(bus.dropped_count(), 1);
    assert_eq!(bus.queued_len(), 2);
    assert!(bus.drain_queue().is_empty());
    assert_eq!(trace.borrow().as_slice(), &["any:20", "any:30"]);
}

struct UserProfileRoute {
    id: u32,
    tab: &'static str,
}

impl TypedRoute for UserProfileRoute {
    fn to_path(&self) -> String {
        format!("/users/{}/{}", self.id, self.tab)
    }

    fn to_query(&self) -> Query {
        let mut q = Query::new();
        q.push("q", "hello world");
        q
    }
}

#[test]
fn router_v2_matcher_query_nested_outlets_loaders_guards_and_scroll_restore()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Tokenized matcher + param constraints
    let pat = PathPattern::parse(r"/users/:id(\d+)/:tab(profile|settings)");
    assert!(pat.match_path("/users/42/profile").is_some());
    assert!(pat.match_path("/users/abc/profile").is_none());
    assert!(pat.match_path("/users/42/unknown").is_none());

    // 2. Query parse & encode
    let q = Query::parse("?q=hello%20world&tag=a&tag=b");
    assert_eq!(q.get("q"), Some("hello world"));
    assert_eq!(q.get_all("tag"), &["a", "b"]);
    assert_eq!(q.encode(), "q=hello+world&tag=a&tag=b");

    // 3. Nested RouteRecords with alias, redirect, meta merge, named views, loader & lazy component
    let lazy_calls = Rc::new(Cell::new(0_u32));
    let lazy_ref = Rc::clone(&lazy_calls);
    let records = vec![
        RouteRecord::new("/", "Home")
            .with_name("home")
            .with_meta("layout", "root"),
        RouteRecord::new("/legacy", "Legacy").with_redirect("/users/7/profile"),
        RouteRecord::new("/users", "UsersShell")
            .with_meta("layout", "shell")
            .with_meta("auth", "required")
            .with_named_view("default", "UsersLayout")
            .with_named_view("sidebar", "UsersSidebar")
            .with_child(
                RouteRecord::new(r":id(\d+)/:tab(profile|settings)", "UserDetail")
                    .with_name("user_detail")
                    .with_alias("/u/:id(\\d+)/:tab(profile|settings)")
                    .with_meta("auth", "owner")
                    .with_props_mode(RoutePropsMode::Params)
                    .with_named_view("default", "ProfilePane")
                    .with_loader(|params, query| {
                        let id = params.get("id").map_or("0", String::as_str);
                        let filter = query.get("q").unwrap_or("");
                        Ok(format!("loaded:{id}:{filter}"))
                    })
                    .with_lazy_component(move || {
                        lazy_ref.set(lazy_ref.get() + 1);
                        String::from("LazyProfileChunk")
                    }),
            ),
    ];

    let mut router = RouterV2::new(records, "/");
    router.add_guard(|_from, to, _q| {
        if to == "/forbidden" {
            RouterV2GuardOutcome::Abort(String::from("no access"))
        } else {
            RouterV2GuardOutcome::Allow
        }
    });

    router.save_scroll(0.0, 240.0);

    // Typed route navigation + nested outlet depth/matched + meta override + loader + lazy cache
    let state = router.navigate_typed(&UserProfileRoute {
        id: 42,
        tab: "profile",
    })?;
    assert_eq!(state.path(), "/users/42/profile");
    assert_eq!(state.full_path(), "/users/42/profile?q=hello+world");
    assert_eq!(state.query().get("q"), Some("hello world"));
    assert_eq!(
        state.meta().get("layout").map(String::as_str),
        Some("shell")
    );
    assert_eq!(state.meta().get("auth").map(String::as_str), Some("owner"));
    assert_eq!(state.matched().len(), 2);

    let root_outlet = state.root_outlet();
    assert_eq!(root_outlet.depth(), 0);
    assert_eq!(root_outlet.view_for_slot("sidebar"), Some("UsersSidebar"));
    let child_outlet = root_outlet.child();
    assert_eq!(child_outlet.depth(), 1);
    assert_eq!(child_outlet.view_for_slot("default"), Some("ProfilePane"));
    let leaf = child_outlet.active_match().ok_or("missing child match")?;
    assert_eq!(leaf.loaded_data(), Some("loaded:42:hello world"));
    assert_eq!(leaf.component_id(), Some("LazyProfileChunk"));
    assert_eq!(leaf.props().get("id").map(String::as_str), Some("42"));
    assert_eq!(lazy_calls.get(), 1);

    // Duplicated navigation classification
    assert!(matches!(
        router.navigate("/users/42/profile?q=hello%20world"),
        Err(NavigationFailureKind::Duplicated(_))
    ));

    // Record redirect + lazy component already cached (still 1 invocation)
    let redirected = router.navigate("/legacy")?;
    assert_eq!(redirected.path(), "/users/7/profile");
    assert_eq!(lazy_calls.get(), 1);

    // Guard abort, unknown matcher, and superseded generation token cancellation
    assert!(matches!(
        router.navigate("/forbidden"),
        Err(NavigationFailureKind::Aborted(_))
    ));
    assert!(matches!(
        router.navigate("/does-not-exist"),
        Err(NavigationFailureKind::MatcherNotFound(_))
    ));
    let stale_token = router.begin_navigation();
    let _fresh_token = router.begin_navigation();
    assert!(matches!(
        router.navigate_with_token(stale_token, "/"),
        Err(NavigationFailureKind::Cancelled { .. })
    ));

    // History back restores saved scroll position & link aria-current works
    let _ = router.back()?;
    let back_home = router.back()?;
    assert_eq!(back_home.path(), "/");
    assert_eq!(back_home.scroll(), (0.0, 240.0));
    let link = router.link_state("/", false, false);
    assert_eq!(link.aria_current(), Some("page"));
    assert!(link.should_intercept_click());
    assert!(!router.link_state("/", true, false).should_intercept_click());
    Ok(())
}
