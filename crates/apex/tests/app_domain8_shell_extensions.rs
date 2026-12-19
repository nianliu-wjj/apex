//! Tests for Domain 8 (`apex-app`): Pinia-grade store (lazy creation, deep patch, flush modes,
//! action hooks, testing harness, 5+ diagnostics, SSR hydration), AppBus shared registry/snapshot/
//! Owner binding, Navigator dynamic routes/named views/aliases/redirects/link aria-current/scroll,
//! AppPluginShell, RBAC dual-mode, TabStrip tear-off/merge, PreferencesCenter, LockedSettingsFile,
//! StreamingRpcChannel, TileEngineProtocol, NamespacedI18n, and BoundedWatcherPolicy.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use apex::app::{
    AppBus, AppPluginShell, BoundedWatcherPolicy, HydrationPolicy, LockedSettingsFile,
    ManagedStoreRegistry, NamespacedI18n, NavNode, Navigator, PatchKind, PreferencesCenter,
    RbacMode, RbacRoute, RbacRouter, RouteLinkState, ScrollBehavior, ShellLayoutPreset,
    StoreDiagnosticCode, StreamingRpcChannel, SubscribeFlush, TabStripItem, TabStripManager,
    TestingStoreHarness, TileEngineProtocol,
};
use apex::reactive::Owner;

#[test]
fn pinia_store_bus_registry_owner_and_navigator_extensions_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Pinia 级命名惰性创建 Store + 深合并 patch + 变更标签 + flush + action hooks + 诊断 + 水合。
    let mut stores = ManagedStoreRegistry::new();
    stores.get_or_create("user", || {
        BTreeMap::from([
            (String::from("name"), String::from("Ada")),
            (String::from("role"), String::from("guest")),
        ])
    });
    let seen_patches = Rc::new(Cell::new(0usize));
    let seen_ref = Rc::clone(&seen_patches);
    stores.subscribe("user", SubscribeFlush::Sync, move |kind, _state| {
        if kind == PatchKind::PatchObject {
            seen_ref.set(seen_ref.get() + 1);
        }
    });
    stores.patch_object(
        "user",
        BTreeMap::from([(String::from("role"), String::from("admin"))]),
    )?;
    assert_eq!(seen_patches.get(), 1);
    assert_eq!(
        stores
            .get_state("user")
            .and_then(|m| m.get("role"))
            .map(String::as_str),
        Some("admin")
    );

    let after_hits = Rc::new(Cell::new(0usize));
    let error_hits = Rc::new(Cell::new(0usize));
    let a = Rc::clone(&after_hits);
    let e = Rc::clone(&error_hits);
    stores.on_action(
        "user",
        move |_name| a.set(a.get() + 1),
        move |_name, _err| e.set(e.get() + 1),
    );
    stores.run_action("user", "save", |_| Ok(()))?;
    assert!(
        stores
            .run_action("user", "fail", |_| Err(String::from("boom")))
            .is_err()
    );
    assert_eq!(after_hits.get(), 1);
    assert_eq!(error_hits.get(), 1);
    assert!(StoreDiagnosticCode::ALL.len() >= 5);

    let mut testing = TestingStoreHarness::new(true);
    testing.record_stubbed_action("user.save");
    assert_eq!(testing.spy_calls(), &["user.save"]);

    let mut hydration = HydrationPolicy::new();
    hydration.mark_skip_hydrate("ephemeral_cache");
    assert!(!hydration.should_hydrate("ephemeral_cache"));
    assert!(hydration.should_hydrate("user"));

    // 2. AppBus：可注入共享注册表 + 可枚举快照 + Owner 生命周期绑定自动退订。
    let shared_reg = AppBus::<String, &'static str>::new_shared_registry();
    let bus_a = AppBus::with_shared_registry_and_tag(shared_reg.clone(), |_| "ready");
    let bus_b = AppBus::with_shared_registry_and_tag(shared_reg, |_| "ready");
    let owner = Owner::default();
    let count = Rc::new(Cell::new(0usize));
    let c = Rc::clone(&count);
    bus_a.subscribe_owned(&owner, "ready", move |_evt| {
        c.set(c.get() + 1);
        Ok(())
    });
    assert!(bus_b.snapshot_tags().contains(&"ready"));
    bus_b.emit(&String::from("hello"));
    assert_eq!(count.get(), 1);
    drop(owner);
    bus_b.emit(&String::from("after-dispose"));
    assert_eq!(count.get(), 1);

    // 3. Navigator 动态路由增删 + routes_version + 别名/重定向/命名视图 + 链接 aria-current + 滚动恢复。
    let mut nav = Navigator::new(vec![NavNode::new("/", "Home")], "/");
    let v0 = nav.routes_version();
    nav.add_route(
        NavNode::new("/settings", "Settings")
            .with_alias("/prefs")
            .with_named_view("sidebar", "SettingsNav"),
    );
    nav.add_redirect("/old-settings", "/settings");
    assert!(nav.routes_version() > v0);
    let resolved_alias = nav.resolve_path("/prefs").ok_or("alias")?;
    assert_eq!(resolved_alias.path(), "/settings");
    let resolved_redirect = nav.resolve_path("/old-settings").ok_or("redirect")?;
    assert_eq!(resolved_redirect.path(), "/settings");
    assert!(nav.remove_route("/settings"));
    assert!(nav.resolve_path("/settings").is_none());

    let link = RouteLinkState::resolve("/settings", "/settings/profile", false, false);
    assert!(link.is_active());
    assert!(!link.is_exact_active());
    assert_eq!(link.aria_current(), None);
    assert!(link.should_intercept_click());
    let meta_link = RouteLinkState::resolve("/settings", "/settings", true, false);
    assert!(!meta_link.should_intercept_click());

    let mut scroll = ScrollBehavior::new();
    scroll.save_position("/docs", 0.0, 420.0);
    assert_eq!(scroll.resolve_target("/docs", None), (0.0, 420.0));
    Ok(())
}

#[test]
fn app_shell_rbac_tabs_preferences_locked_settings_rpc_tiles_i18n_and_watcher_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. 插件壳 install / resolve_options / 按语言激活 / 随 Owner 统一 dispose。
    let mut shell = AppPluginShell::new();
    let owner = Owner::default();
    shell.install_with_owner(&owner, "lang-rust", vec!["rust".into()], |opts| {
        opts.insert("theme".into(), "dark".into());
    });
    assert!(shell.should_activate_for_language("lang-rust", "rust"));
    assert_eq!(
        shell.resolved_options().get("theme").map(String::as_str),
        Some("dark")
    );
    drop(owner);
    shell.sweep_disposed();
    assert_eq!(shell.active_plugin_count(), 0);

    // 2. RBAC 静态/后端双模式 + 菜单自动生成。
    let mut rbac = RbacRouter::new(RbacMode::FrontendStatic);
    rbac.register_route(RbacRoute::new("/admin", "Admin", vec!["admin".into()]));
    rbac.register_route(RbacRoute::new("/home", "Home", vec![]));
    let guest_menu = rbac.generate_menu(&["user"]);
    assert_eq!(guest_menu.len(), 1);
    assert_eq!(guest_menu[0].path(), "/home");
    rbac.set_mode(RbacMode::BackendDynamic);
    let admin_menu = rbac.generate_menu(&["admin"]);
    assert_eq!(admin_menu.len(), 2);

    // 3. 多页签管理（固定页守卫 + 关闭精准清缓存 + 撕离新窗 + 拖回合并）。
    let mut tabs = TabStripManager::new();
    tabs.open(TabStripItem::new("t1", "Home", "/").with_pinned(true));
    tabs.open(TabStripItem::new("t2", "Editor", "/edit"));
    tabs.put_view_cache("t2", "cached-editor-scroll=80");
    assert!(!tabs.close("t1"));
    assert!(tabs.close("t2"));
    assert!(tabs.view_cache("t2").is_none());
    tabs.open(TabStripItem::new("t3", "Logs", "/logs"));
    let detached = tabs.tear_off("t3").ok_or("tear_off")?;
    assert!(tabs.tab("t3").is_none());
    tabs.drop_merge(detached);
    assert!(tabs.tab("t3").is_some());

    // 4. 偏好中心（7 布局 + 种子色 + 灰度/色弱 + 导出 JSON + 重置默认）。
    let mut prefs = PreferencesCenter::default();
    prefs.set_layout(ShellLayoutPreset::MixedNav);
    prefs.set_seed_hex("#005fb8");
    prefs.set_grayscale(true);
    let exported = prefs.export_json();
    assert!(exported.contains("#005fb8"));
    prefs.reset_defaults();
    assert!(!prefs.is_grayscale());

    // 5. 跨进程 .settings.lock 锁内读改写 + fsync 持久化。
    let path = std::env::temp_dir().join("apex_locked_settings_test.ini");
    let _ = std::fs::remove_file(&path);
    let store = LockedSettingsFile::new(&path);
    store.update_locked(|map| {
        map.insert("theme".into(), "dark".into());
    })?;
    let loaded = store.read_locked()?;
    assert_eq!(loaded.get("theme").map(String::as_str), Some("dark"));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("lock"));

    // 6. 按 call_id 取消的背压流式 RPC + 外部引擎图块代数失效 + 命名空间 i18n + 文件监听限额。
    let mut rpc = StreamingRpcChannel::new(4);
    let call_id = rpc.open_call("query.stream");
    assert!(rpc.push_chunk(call_id, b"chunk1".to_vec()).is_ok());
    assert!(rpc.cancel(call_id));
    assert!(rpc.push_chunk(call_id, b"late".to_vec()).is_err());

    let mut tiles = TileEngineProtocol::new();
    tiles.advance_generation("doc1", 2);
    assert!(!tiles.accept_tile("doc1", 1, (0, 0)));
    assert!(tiles.accept_tile("doc1", 2, (0, 0)));

    let mut ns_i18n = NamespacedI18n::new("en");
    ns_i18n.register("en", "table", "empty", "No data");
    ns_i18n.register("zh-CN", "table", "empty", "暂无数据");
    assert_eq!(ns_i18n.tr("table", "empty"), Some("No data"));
    ns_i18n.set_locale("zh-CN");
    assert_eq!(ns_i18n.tr("table", "empty"), Some("暂无数据"));

    let watcher = BoundedWatcherPolicy::default();
    assert_eq!(watcher.max_depth(), 10);
    assert_eq!(watcher.max_entries(), 20_000);
    assert!(watcher.should_ignore(".git"));
    assert!(watcher.should_ignore("node_modules"));
    Ok(())
}
