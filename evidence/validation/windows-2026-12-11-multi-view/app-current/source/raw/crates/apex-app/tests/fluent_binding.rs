//! Tracked Fluent reads in real retained ViewHosts; native wake is a separate example.
#![cfg(feature = "i18n-fluent")]

use std::cell::RefCell;
use std::rc::Rc;
use std::thread;
use std::time::Instant;

use apex_app::{FluentArgs, FluentBinding, FluentCatalog, FluentI18n, Translations};
use apex_runtime::{Element, PhysicalSize, Reactive, Scene, ViewHost, ViewObserver};

fn catalog(en: &str, fr: &str) -> FluentCatalog {
    let mut inputs = Translations::new();
    assert!(inputs.add("en", en).is_ok());
    assert!(inputs.add("fr", fr).is_ok());
    match inputs.build() {
        Ok(catalog) => catalog,
        Err(errors) => unreachable!("{errors:?}"),
    }
}

fn state() -> FluentI18n {
    FluentI18n::new(catalog("title = English\n", "title = Français\n"), &["en"])
}

fn host(binding: FluentBinding, graph: Reactive, built: Rc<RefCell<Vec<String>>>) -> ViewHost {
    // The bound Message is created once, before any language changes. Actual
    // Display, rather than handle construction, must subscribe the build.
    let message = binding.message("title");
    ViewHost::new(graph, move || {
        let text = message.to_string();
        built.borrow_mut().push(text.clone());
        Element::text(text).padding(16.0)
    })
}

fn sync(host: &mut ViewHost, scene: &mut Scene) {
    assert!(host.sync(scene, PhysicalSize::new(320, 160), 1.0).is_ok());
}

#[test]
fn retained_view_and_preexisting_message_rebuild_on_ui_thread_after_worker_change() {
    let graph = Reactive::default();
    let i18n = state();
    let binding = FluentBinding::new(i18n.clone(), &graph);
    let mut observer = binding.observer();
    let built = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(binding, graph, Rc::clone(&built));
    let mut scene = Scene::default();
    sync(&mut host, &mut scene);
    let worker = thread::spawn(move || i18n.set_locale(&["fr"]));
    assert!(matches!(worker.join(), Ok(true)));
    // The worker cannot touch the local Signal or build the view itself.
    sync(&mut host, &mut scene);
    assert_eq!(built.borrow().as_slice(), ["English"]);
    assert!(observer.on_frame(Instant::now()));
    sync(&mut host, &mut scene);
    assert_eq!(built.borrow().as_slice(), ["English", "Français"]);
}

#[test]
fn direct_format_tracks_numeric_arguments_namespace_and_attribute() {
    let graph = Reactive::default();
    let mut inputs = Translations::new();
    assert!(
        inputs
            .add_namespaced(
                "window.toolbar",
                "en",
                "count = { $n } English\n    .label = EN\n"
            )
            .is_ok()
    );
    assert!(
        inputs
            .add_namespaced(
                "window.toolbar",
                "fr",
                "count = { $n } Français\n    .label = FR\n"
            )
            .is_ok()
    );
    let catalog = match inputs.build() {
        Ok(catalog) => catalog,
        Err(errors) => unreachable!("{errors:?}"),
    };
    let i18n = FluentI18n::new(catalog, &["en"]);
    let binding = FluentBinding::new(i18n.clone(), &graph);
    let mut observer = binding.observer();
    let built = Rc::new(RefCell::new(Vec::new()));
    let mut host = ViewHost::new(graph, {
        let built = Rc::clone(&built);
        move || {
            let mut args = FluentArgs::new();
            args.set("n", 2);
            let text = format!(
                "{} / {}",
                binding
                    .format("window.toolbar", "count", Some(&args))
                    .value(),
                binding.message_namespaced("window.toolbar", "count.label")
            );
            built.borrow_mut().push(text.clone());
            Element::text(text)
        }
    });
    let mut scene = Scene::default();
    sync(&mut host, &mut scene);
    assert!(i18n.set_locale(&["fr"]));
    assert!(observer.on_frame(Instant::now()));
    sync(&mut host, &mut scene);
    assert_eq!(
        built.borrow().as_slice(),
        ["2 English / EN", "2 Français / FR"]
    );
}

#[test]
fn equivalent_unmatched_and_identical_resource_changes_stay_idle_without_polling() {
    let graph = Reactive::default();
    let i18n = state();
    let binding = FluentBinding::new(i18n.clone(), &graph);
    let mut observer = binding.observer();
    let built = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(binding, graph, Rc::clone(&built));
    let mut scene = Scene::default();
    sync(&mut host, &mut scene);
    assert!(i18n.set_locale(&["EN"]));
    assert!(!i18n.set_locale(&["invalid!", "de"]));
    assert!(!i18n.replace_catalog(catalog("title = English\n", "title = Français\n")));
    assert!(!observer.on_frame(Instant::now()));
    assert_eq!(observer.next_frame_deadline(Instant::now()), None);
    sync(&mut host, &mut scene);
    assert_eq!(built.borrow().as_slice(), ["English"]);
}

#[test]
fn changes_before_observer_registration_are_not_lost_by_initial_revision_read() {
    let graph = Reactive::default();
    let i18n = state();
    let binding = FluentBinding::new(i18n.clone(), &graph);
    let built = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(binding.clone(), graph, Rc::clone(&built));
    let mut scene = Scene::default();
    sync(&mut host, &mut scene);
    assert!(matches!(
        thread::spawn(move || i18n.set_locale(&["fr"])).join(),
        Ok(true)
    ));
    let mut observer = binding.observer();
    // observer registers and reads under the same core lock, then updates the
    // UI Signal. The already mounted host now has a pending tracked rebuild.
    sync(&mut host, &mut scene);
    assert_eq!(built.borrow().as_slice(), ["English", "Français"]);
    assert!(!observer.on_frame(Instant::now()));
}

#[test]
fn registered_change_before_native_handle_is_installed_is_seen_at_next_ui_frame() {
    let graph = Reactive::default();
    let i18n = state();
    let binding = FluentBinding::new(i18n.clone(), &graph);
    let mut observer = binding.observer();
    let built = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(binding, graph, Rc::clone(&built));
    let mut scene = Scene::default();
    sync(&mut host, &mut scene);
    // No native requester exists in this headless test. The native example's
    // --register-race mode checks on_frame_requester compensation itself.
    assert!(i18n.set_locale(&["fr"]));
    assert!(observer.on_frame(Instant::now()));
    sync(&mut host, &mut scene);
    assert_eq!(built.borrow().as_slice(), ["English", "Français"]);
}

#[test]
fn separate_window_graphs_synchronize_independently_without_cross_thread_signals() {
    let i18n = state();
    let graph_a = Reactive::default();
    let graph_b = Reactive::default();
    let a = FluentBinding::new(i18n.clone(), &graph_a);
    let b = FluentBinding::new(i18n.clone(), &graph_b);
    let mut observer_a = a.observer();
    let mut observer_b = b.observer();
    let built_a = Rc::new(RefCell::new(Vec::new()));
    let built_b = Rc::new(RefCell::new(Vec::new()));
    let mut host_a = host(a, graph_a, Rc::clone(&built_a));
    let mut host_b = host(b, graph_b, Rc::clone(&built_b));
    let mut scene_a = Scene::default();
    let mut scene_b = Scene::default();
    sync(&mut host_a, &mut scene_a);
    sync(&mut host_b, &mut scene_b);
    assert!(matches!(
        thread::spawn(move || i18n.set_locale(&["fr"])).join(),
        Ok(true)
    ));
    assert!(observer_a.on_frame(Instant::now()));
    sync(&mut host_a, &mut scene_a);
    sync(&mut host_b, &mut scene_b);
    assert_eq!(built_a.borrow().as_slice(), ["English", "Français"]);
    assert_eq!(built_b.borrow().as_slice(), ["English"]);
    assert!(observer_b.on_frame(Instant::now()));
    sync(&mut host_b, &mut scene_b);
    assert_eq!(built_b.borrow().as_slice(), ["English", "Français"]);
}

#[test]
fn existing_bound_messages_observe_replacement_and_closed_observer_stays_unsubscribed() {
    let graph = Reactive::default();
    let i18n = state();
    let binding = FluentBinding::new(i18n.clone(), &graph);
    let mut observer = binding.observer();
    let built = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(binding.clone(), graph, Rc::clone(&built));
    let mut scene = Scene::default();
    sync(&mut host, &mut scene);
    assert!(i18n.replace_catalog(catalog("title = Updated English\n", "title = Français\n")));
    assert!(observer.on_frame(Instant::now()));
    sync(&mut host, &mut scene);
    drop(observer);
    assert!(i18n.set_locale(&["fr"]));
    sync(&mut host, &mut scene);
    assert_eq!(built.borrow().as_slice(), ["English", "Updated English"]);
    let _new_observer = binding.observer();
    sync(&mut host, &mut scene);
    assert_eq!(
        built.borrow().as_slice(),
        ["English", "Updated English", "Français"]
    );
}

#[test]
fn repeated_registration_and_worker_races_end_with_latest_tracked_language() {
    for _ in 0..64 {
        let graph = Reactive::default();
        let i18n = state();
        let binding = FluentBinding::new(i18n.clone(), &graph);
        let worker = thread::spawn(move || i18n.set_locale(&["fr"]));
        let mut observer = binding.observer();
        assert!(matches!(worker.join(), Ok(true)));
        let _ = observer.on_frame(Instant::now());
        let built = Rc::new(RefCell::new(Vec::new()));
        let mut host = host(binding, graph, Rc::clone(&built));
        sync(&mut host, &mut Scene::default());
        assert_eq!(built.borrow().as_slice(), ["Français"]);
    }
}
