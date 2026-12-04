//! Comprehensive integration tests for `apex-app` (M6 application framework & M7 plugins/host-driver).

use std::cell::Cell;
use std::rc::Rc;

use apex_app::{
    AppBus, CommandEntry, CommandError, CommandRegistry, GuardOutcome, HostDriver, HostEvent,
    HostSurfaceKind, I18n, LocaleCatalog, NavNode, NavTarget, Navigator, Plugin, PluginCapability,
    PluginContext, PluginError, PluginHost, PluralForms, SettingsStore, Store, StorePlugin,
    StoreRegistry, WorkspaceManager,
};
use apex_components::{Direction, Element};
use apex_core::{Color, PhysicalSize, Point};
use apex_reactive::Reactive;

#[test]
fn navigator_enforces_guards_redirects_generation_cancellation_and_history_recovery() {
    let tree = vec![
        NavNode::new("/", "Home"),
        NavNode::new("/editor", "Editor").with_child(NavNode::new("/editor/settings", "Settings")),
        NavNode::new("/login", "Login"),
    ];
    let mut nav = Navigator::new(tree, "/");
    let dirty = Rc::new(Cell::new(false));
    let dirty_guard = Rc::clone(&dirty);
    nav.add_guard(move |from, to| {
        if from.path() == "/editor" && dirty_guard.get() && to.path() != "/editor" {
            return GuardOutcome::Abort(String::from("unsaved document"));
        }
        if to.path() == "/editor/settings" && !from.params().contains_key("authed") {
            return GuardOutcome::Redirect(NavTarget::new("/login"));
        }
        GuardOutcome::Continue
    });

    // Generation cancellation supersedes older pending token.
    let stale_token = nav.begin_navigation();
    let fresh_token = nav.begin_navigation();
    assert_eq!(
        nav.navigate_with_token(stale_token, NavTarget::new("/editor")),
        GuardOutcome::Superseded
    );
    assert_eq!(
        nav.navigate_with_token(fresh_token, NavTarget::new("/editor")),
        GuardOutcome::Continue
    );
    assert_eq!(nav.current().path(), "/editor");

    // Unsaved changes block leaving `/editor`.
    dirty.set(true);
    assert_eq!(
        nav.navigate(NavTarget::new("/")),
        GuardOutcome::Abort(String::from("unsaved document"))
    );
    dirty.set(false);

    // Guard redirect routes `/editor/settings` -> `/login`.
    assert_eq!(
        nav.navigate(NavTarget::new("/editor/settings")),
        GuardOutcome::Continue
    );
    assert_eq!(nav.current().path(), "/login");

    assert_eq!(nav.back(), GuardOutcome::Continue);
    assert_eq!(nav.current().path(), "/editor");
    assert_eq!(nav.forward(), GuardOutcome::Continue);
    assert_eq!(nav.current().path(), "/login");

    nav.restore_routes(&[String::from("/"), String::from("/editor")]);
    assert_eq!(nav.current().path(), "/editor");
}

#[test]
fn store_bus_commands_workspace_i18n_and_settings_work_together()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Store on top of apex-reactive + plugin + selector.
    struct CountPlugin(Cell<usize>);
    impl StorePlugin for CountPlugin {
        fn id(&self) -> &str {
            "audit"
        }
        fn on_mutation(&self, _store_name: &str, _action: &str) {
            self.0.set(self.0.get() + 1);
        }
    }
    let graph = Reactive::default();
    let mut store = Store::new(graph, "counter", 10_i32);
    let plugin = Rc::new(CountPlugin(Cell::new(0)));
    store.add_plugin(Rc::clone(&plugin) as Rc<dyn StorePlugin>);
    let doubled = store.select(|v| v * 2);
    store.mutate("increment", |v| *v += 5);
    assert_eq!(store.get(), 15);
    assert_eq!(doubled.get()?, 30);
    assert_eq!(plugin.0.get(), 1);

    let mut reg = StoreRegistry::new();
    reg.register(Rc::new(store));
    assert_eq!(reg.get::<i32>("counter").map(|s| s.get()), Some(15));

    // 2. Typed AppBus with RAII drop and error isolation.
    let bus = AppBus::<String>::new();
    let received = Rc::new(Cell::new(0usize));
    let r2 = Rc::clone(&received);
    let _bad = bus.subscribe(|_| Err(String::from("boom")));
    let good = bus.subscribe(move |_| {
        r2.set(r2.get() + 1);
        Ok(())
    });
    let errs = bus.emit(&String::from("save"));
    assert_eq!(errs, vec!["boom"]);
    assert_eq!(received.get(), 1);
    drop(good);
    assert_eq!(bus.subscriber_count(), 1);

    // 3. CommandRegistry conflict detection & fuzzy Command Palette search.
    let mut cmds = CommandRegistry::new();
    let ran = Rc::new(Cell::new(false));
    let ran_cb = Rc::clone(&ran);
    cmds.register(
        CommandEntry::new("file.save", "Save File", "File", "Persist active buffer")
            .with_shortcut("Ctrl+S", "editor"),
        move || ran_cb.set(true),
    )?;
    assert!(matches!(
        cmds.register(
            CommandEntry::new("file.dup", "Dup", "File", "Conflict")
                .with_shortcut("ctrl+s", "editor"),
            || {}
        ),
        Err(CommandError::ShortcutConflict { .. })
    ));
    assert_eq!(cmds.search("persist").len(), 1);
    cmds.execute("file.save")?;
    assert!(ran.get());

    // 4. Multi-window WorkspaceManager with resident tabs and unsaved guard.
    let mut ws = WorkspaceManager::new();
    ws.open_window("main", "Studio");
    ws.open_window("aux", "Preview");
    assert!(ws.open_tab("main", "doc-1", "README.md", "/doc/1"));
    assert!(ws.open_tab("main", "doc-2", "DESIGN.md", "/doc/2"));
    ws.set_tab_dirty("doc-1", true);
    assert!(ws.has_unsaved_changes());
    assert!(ws.close_tab("doc-1", false).is_err());
    assert!(ws.close_tab("doc-1", true).is_ok());
    assert!(!ws.has_unsaved_changes());

    // 5. Runtime I18n switching + pluralization + RTL direction.
    let en = LocaleCatalog::new("en-US", Direction::Ltr)
        .with_message("save", "Save")
        .with_plural(
            "files",
            PluralForms::new("{n} file", "{n} files").with_zero("No files"),
        );
    let ar = LocaleCatalog::new("ar-SA", Direction::Rtl).with_message("save", "حفظ");
    let mut i18n = I18n::new(en);
    i18n.register(ar);
    assert_eq!(i18n.tr("save"), "Save");
    assert_eq!(i18n.plural("files", 0), "No files");
    assert_eq!(i18n.plural("files", 3), "3 files");
    assert_eq!(i18n.format_int(1_234_567), "1,234,567");
    assert!(i18n.set_locale("ar-SA"));
    assert_eq!(i18n.direction(), Direction::Rtl);
    assert_eq!(i18n.tr("save"), "حفظ");

    // 6. Atomic settings persistence.
    let path = std::env::temp_dir().join(format!("apex-settings-{}.cfg", std::process::id()));
    let mut settings = SettingsStore::open(&path)?;
    settings.set("theme", "dark");
    settings.set("locale", "zh-CN");
    settings.flush()?;
    let reloaded = SettingsStore::open(&path)?;
    assert_eq!(reloaded.get("theme"), Some("dark"));
    assert_eq!(reloaded.get("locale"), Some("zh-CN"));
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn plugin_acl_and_host_driver_validate_m7_extensibility_and_portability()
-> Result<(), Box<dyn std::error::Error>> {
    struct ThemePlugin {
        uninstalled: Rc<Cell<bool>>,
    }
    impl Plugin for ThemePlugin {
        fn id(&self) -> &str {
            "apex.nord-theme"
        }
        fn install(&mut self, ctx: &mut PluginContext<'_>) -> Result<(), PluginError> {
            ctx.register_theme("nord-dark")?;
            ctx.register_command(
                CommandEntry::new("theme.nord", "Apply Nord", "Theme", "Dark palette"),
                || {},
            )?;
            Ok(())
        }
        fn uninstall(&mut self) {
            self.uninstalled.set(true);
        }
    }

    let mut cmds = CommandRegistry::new();
    let mut host = PluginHost::new();
    let uninstalled = Rc::new(Cell::new(false));

    // Missing RegisterCommands capability must fail cleanly.
    let denied = host.install(
        Box::new(ThemePlugin {
            uninstalled: Rc::clone(&uninstalled),
        }),
        [PluginCapability::RegisterThemes],
        &mut cmds,
    );
    assert!(matches!(denied, Err(PluginError::PermissionDenied { .. })));

    // Granting both required capabilities succeeds.
    host.install(
        Box::new(ThemePlugin {
            uninstalled: Rc::clone(&uninstalled),
        }),
        [
            PluginCapability::RegisterThemes,
            PluginCapability::RegisterCommands,
        ],
        &mut cmds,
    )?;
    assert_eq!(host.len(), 1);
    assert_eq!(host.themes(), &["nord-dark"]);
    assert!(host.uninstall("apex.nord-theme"));
    assert!(uninstalled.get());

    // Mobile/Web HostDriver runs externally driven ticks with zero frames when idle/suspended.
    let graph = Reactive::default();
    let taps = graph.signal(0_u32);
    let taps_r = taps.clone();
    let mut driver = HostDriver::new(
        HostSurfaceKind::WebCanvas,
        PhysicalSize {
            width: 300,
            height: 160,
        },
        1.0,
        Color::rgb(245, 248, 252),
        graph,
        move || {
            let t = taps_r.clone();
            Element::button(format!("Taps: {}", taps_r.get()), move || {
                t.update(|v| *v += 1)
            })
            .width(120.0)
            .height(40.0)
        },
    );
    assert!(driver.tick()?.rendered());
    assert!(!driver.tick()?.rendered()); // idle zero frame

    driver.push_event(HostEvent::Suspend)?;
    driver.push_event(HostEvent::Tap(Point { x: 40.0, y: 20.0 }))?;
    let suspended_tick = driver.tick()?;
    assert!(suspended_tick.is_suspended());
    assert!(!suspended_tick.rendered());

    driver.push_event(HostEvent::Resume)?;
    let resumed_tick = driver.tick()?;
    assert!(resumed_tick.rendered());
    assert_eq!(taps.get(), 1);
    Ok(())
}
