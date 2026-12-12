"""Prepare review fixes in this new target only; never apply/build/run native."""

import ast
import difflib
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
ORIGINAL = HERE.parent / "floem-scoped-channel-proposed"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def write(path, data):
    path = HERE / path
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as stream:
        stream.write(data if isinstance(data, bytes) else data.encode("utf-8"))


def read(path):
    return path.read_bytes().replace(b"\r\n", b"\n").decode("utf-8")


def change(source, before, after):
    assert source.count(before) == 1, before[:120]
    return source.replace(before, after, 1)


def patch(name, before, after):
    result = ""
    for path, source in after.items():
        previous = before.get(path, "")
        if previous == source:
            continue
        result += "".join(difflib.unified_diff(
            previous.splitlines(keepends=True), source.splitlines(keepends=True),
            fromfile="a/" + path if path in before else "/dev/null", tofile="b/" + path,
        ))
    write(name, result)


def main():
    old_raw = (ORIGINAL / "manifest.json").read_bytes()
    old = json.loads(old_raw)
    members = {item["path"] for item in old["artifacts"]}
    assert members | {"manifest.json"} == {
        item.relative_to(ORIGINAL).as_posix() for item in ORIGINAL.rglob("*") if item.is_file()
    }
    for item in old["artifacts"]:
        data = (ORIGINAL / item["path"]).read_bytes()
        assert len(data) == item["bytes"] and digest(data) == item["sha256"], item["path"]
    write("observed/original-manifest.json", old_raw)
    base = {}
    scoped = {}
    queued = {}
    for group, destination in [("scoped", scoped), ("queued-cleanup", queued)]:
        for item in (ORIGINAL / group).rglob("*.rs"):
            path = item.relative_to(ORIGINAL / group).as_posix()
            destination[path] = read(item)
            raw_base = ORIGINAL / "raw-base" / path
            if raw_base.exists():
                base[path] = read(raw_base)
                current = (ROOT / path).read_bytes()
                assert current.replace(b"\r\n", b"\n").decode("utf-8") == base[path], path
                write("observed/current-source/" + path, current)
    # The final public test was appended after prepare.py's initial files.
    public_path = "crates/apex-runtime/tests/scoped_channels.rs"
    assert public_path in scoped
    for name in ["scoped.patch", "queued-cleanup.patch"]:
        write("observed/" + name, (ORIGINAL / name).read_bytes())

    cascade_path = "crates/apex-reactive/src/cascade.rs"
    queued_test_path = "crates/apex-reactive/tests/cascade_and_bridges.rs"
    fixed_queued = dict(queued)
    source = queued[cascade_path]
    source = change(source, '''        self.subscribers
            .borrow_mut()
            .retain(|(entry_id, _)| *entry_id != self.id);''', '''        let removed = {
            let mut subscribers = self.subscribers.borrow_mut();
            let mut removed = Vec::new();
            let mut index = 0;
            while index < subscribers.len() {
                if subscribers[index].0 == self.id {
                    removed.push(subscribers.remove(index));
                } else {
                    index += 1;
                }
            }
            removed
        };
        drop(removed);''')
    source = change(source, "    next_sub_id: Cell<u64>,", "    next_sub_id: Cell<u64>,\n    draining: Cell<bool>,")
    source = change(source, "            next_sub_id: Cell::new(1),", "            next_sub_id: Cell::new(1),\n            draining: Cell::new(false),")
    source = change(source, '''    /// Delivers all queued cross-thread messages on the UI thread and returns the delivered count.
    pub fn drain_on_ui_thread(&self) -> usize {
        let pending: Vec<T>''', '''    /// Delivers the messages queued at entry and returns that batch's delivered count.
    /// A nested drain returns zero; newly enqueued messages remain for the next outer drain.
    pub fn drain_on_ui_thread(&self) -> usize {
        if self.draining.replace(true) {
            return 0;
        }
        let _guard = QueuedDrainGuard(&self.draining);
        let pending: Vec<T>''')
    marker = "/// Identifier of an object tracked inside a [`ValidityGraph`]."
    source = change(source, marker, '''struct QueuedDrainGuard<'a>(&'a Cell<bool>);

impl Drop for QueuedDrainGuard<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

''' + marker)
    fixed_queued[cascade_path] = source
    source = queued[queued_test_path]
    start = source.index("#[test]\nfn queued_listener_can_emit_and_drain_reentrantly_without_a_subscription_borrow()")
    source = source[:start] + '''#[test]
fn queued_nested_drain_preserves_preexisting_fifo_before_new_message() {
    let channel = Rc::new(QueuedChannel::<u8>::new());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let _subscription = channel.subscribe({
        let (channel, seen) = (Rc::clone(&channel), Rc::clone(&seen));
        move |value| {
            seen.borrow_mut().push(*value);
            if *value == 1 {
                channel.sender().emit(3);
                assert_eq!(channel.drain_on_ui_thread(), 0);
            }
        }
    });
    channel.sender().emit(1);
    channel.sender().emit(2);
    assert_eq!(channel.drain_on_ui_thread(), 2);
    assert_eq!(*seen.borrow(), [1, 2]);
    assert_eq!(channel.drain_on_ui_thread(), 1);
    assert_eq!(*seen.borrow(), [1, 2, 3]);
}

#[test]
fn dropping_last_callback_outside_delivery_may_dispose_another_subscription() {
    struct DisconnectOnDrop(Rc<RefCell<Option<apex_reactive::QueuedSubscription<u8>>>>);
    impl Drop for DisconnectOnDrop {
        fn drop(&mut self) {
            let token = self.0.borrow_mut().take();
            drop(token);
        }
    }
    let channel = QueuedChannel::<u8>::new();
    let sibling = Rc::new(RefCell::new(None));
    let destructor = DisconnectOnDrop(Rc::clone(&sibling));
    let first = channel.subscribe(move |_| {
        let _ = &destructor;
    });
    sibling.replace(Some(channel.subscribe(|_| {})));
    assert_eq!(channel.subscriber_count(), 2);
    drop(first);
    assert_eq!(channel.subscriber_count(), 0);
    assert!(sibling.borrow().is_none());
}
'''
    fixed_queued[queued_test_path] = source
    patch("queued-review.patch", queued, fixed_queued)

    ext_path = "crates/apex-runtime/src/ext_event.rs"
    ext_tests_path = "crates/apex-runtime/src/ext_event_tests.rs"
    fixed_scoped = dict(scoped)
    source = scoped[ext_path]
    source = change(source, "type WakeSlot = Arc<Mutex<Option<FrameRequester>>>;", '''#[derive(Default)]
struct WakeState {
    requester: Mutex<Option<FrameRequester>>,
    notified: AtomicBool,
}

type WakeSlot = Arc<WakeState>;''')
    source = change(source, '''fn wake(slot: &WakeSlot) {
    let requester = slot
        .lock()''', '''fn wake(slot: &WakeSlot) {
    // Enqueue precedes this store. The UI consumes the flag before polling mailboxes,
    // so a send racing that poll remains visible even when the native request coalesces.
    slot.notified.store(true, Ordering::Release);
    let requester = slot
        .requester
        .lock()''')
    source = change(source, '''            .wake
            .lock()''', '''            .wake
            .requester
            .lock()''')
    source = change(source, '''        self.pending
    }

    /// Runs''', '''        self.pending || self.wake.notified.load(Ordering::Acquire)
    }

    /// Runs''')
    source = change(source, '''    ) -> usize {
        if self.callbacks.is_empty()''', '''    ) -> usize {
        self.wake.notified.swap(false, Ordering::AcqRel);
        if self.callbacks.is_empty()''')
    fixed_scoped[ext_path] = source
    fixed_scoped[ext_tests_path] += '''
#[test]
fn post_initial_idle_action_is_pending_before_any_new_drain() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let seen = Rc::new(Cell::new(0));
    let send = events.create_ext_action(&owner, {
        let seen = Rc::clone(&seen);
        move |value: u8| seen.set(value)
    });
    assert_eq!(drain(&mut events, &graph), 0);
    assert!(!events.has_pending());
    thread::spawn(move || send(7))
        .join().map_err(|_| "sender panicked")??;
    assert!(events.has_pending(), "Frame must choose host synchronization");
    assert_eq!(drain(&mut events, &graph), 1);
    assert_eq!(seen.get(), 7);
    assert!(!events.has_pending());
    Ok(())
}

#[test]
fn new_notification_during_ui_drain_survives_consumption_of_old_request() -> TestResult {
    let graph = Reactive::default();
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let seen = Rc::new(Cell::new(0));
    let second = events.create_ext_action(&owner, {
        let seen = Rc::clone(&seen);
        move |value: u8| seen.set(value)
    });
    let first = events.create_ext_action(&owner, move |value| {
        assert!(second(value).is_ok());
    });
    first(9)?;
    assert_eq!(drain(&mut events, &graph), 2);
    assert_eq!(seen.get(), 9);
    assert!(events.has_pending(), "notification racing the drain is preserved");
    assert_eq!(drain(&mut events, &graph), 0);
    assert!(!events.has_pending(), "notification does not create idle polling");
    Ok(())
}

#[test]
fn dropping_external_events_cancels_sender_with_external_owner_still_alive() {
    let owner = Owner::default();
    let mut events = ExternalEvents::default();
    let seen = Rc::new(Cell::new(0));
    let send = events.create_ext_action(&owner, {
        let seen = Rc::clone(&seen);
        move |value: u8| seen.set(value)
    });
    drop(events);
    assert!(send(8).is_err());
    assert_eq!(seen.get(), 0);
}
'''
    fixed_scoped[public_path] += '''
#[test]
fn post_initial_sync_worker_send_selects_sync_and_updates_mounted_label()
-> anyhow::Result<()> {
    let graph = Reactive::default();
    let owner = Owner::default();
    let value = graph.signal(0u8);
    let mut host = ViewHost::new(graph, {
        let value = value.clone();
        move || Element::text(format!("value {}", value.get())).key("status")
    });
    let send = host.create_ext_action(&owner, {
        let value = value.clone();
        move |next| value.set(next)
    });
    let mut scene = Scene::default();
    host.sync(&mut scene, PhysicalSize::new(320, 180), 1.0)?;
    assert!(!host.has_pending_work());
    thread::spawn(move || send(7))
        .join().map_err(|_| anyhow::anyhow!("worker panic"))??;
    assert!(host.has_pending_work(), "quiet Frame predicate must synchronize");
    host.sync(&mut scene, PhysicalSize::new(320, 180), 1.0)?;
    let label = host.ui().and_then(|ui| ui.find_by_key("status").and_then(|id| ui.label(id)));
    assert_eq!(label, Some("value 7"));
    assert!(!host.has_pending_work());
    host.unmount(&mut scene)?;
    Ok(())
}

#[test]
fn independent_hosts_route_notifications_and_closing_one_keeps_the_other_live()
-> anyhow::Result<()> {
    fn make_host() -> (ViewHost, Owner, apex_runtime::Signal<u8>) {
        let graph = Reactive::default();
        let owner = Owner::default();
        let value = graph.signal(0u8);
        let host = ViewHost::new(graph, {
            let value = value.clone();
            move || Element::text(format!("value {}", value.get())).key("status")
        });
        (host, owner, value)
    }
    let (mut first, first_owner, first_value) = make_host();
    let (mut second, second_owner, second_value) = make_host();
    let mut first_scene = Scene::default();
    let mut second_scene = Scene::default();
    let first_send = first.create_ext_action(&first_owner, move |next| first_value.set(next));
    let second_send = second.create_ext_action(&second_owner, move |next| second_value.set(next));
    first.sync(&mut first_scene, PhysicalSize::new(320, 180), 1.0)?;
    second.sync(&mut second_scene, PhysicalSize::new(320, 180), 1.0)?;
    first.unmount(&mut first_scene)?;
    assert!(first_send(1).is_err(), "host closure cancels its external child");
    thread::spawn(move || second_send(2))
        .join().map_err(|_| anyhow::anyhow!("worker panic"))??;
    assert!(second.has_pending_work());
    second.sync(&mut second_scene, PhysicalSize::new(320, 180), 1.0)?;
    let label = second.ui().and_then(|ui| ui.find_by_key("status").and_then(|id| ui.label(id)));
    assert_eq!(label, Some("value 2"));
    assert!(!second.has_pending_work());
    second.unmount(&mut second_scene)?;
    Ok(())
}
'''
    patch("scoped-notification-review.patch", scoped, fixed_scoped)

    graph_checked = dict(fixed_scoped)
    reactive_path = "crates/apex-reactive/src/reactive.rs"
    view_path = "crates/apex-runtime/src/view.rs"
    marker = "    /// Creates a cached value that runs on first read and after its dependencies change."
    graph_checked[reactive_path] = change(graph_checked[reactive_path], marker, '''    /// Returns whether this graph owns a signal which has not been disposed.
    /// This check does not track a read or invoke a user callback.
    #[must_use]
    pub fn owns_signal<T>(&self, signal: &Signal<T>) -> bool {
        Weak::ptr_eq(&signal.0.link.shared, &Rc::downgrade(&self.0))
            && signal.0.value.borrow().is_some()
    }

''' + marker)
    graph_checked[view_path] = change(graph_checked[view_path], '''    /// Feeds an existing signal; disconnect closes delivery without disposing that signal.
    /// # Errors
    /// Returns an OS error if the cancellable receiver thread cannot be started.''', '''    /// Feeds an existing live signal owned by this host's reactive graph.
    /// Disconnect closes delivery without disposing that signal.
    /// # Errors
    /// Returns `InvalidInput` for a foreign or disposed writer, or an OS error if the
    /// cancellable receiver thread cannot be started.''')
    graph_checked[view_path] = change(graph_checked[view_path], '''    ) -> std::io::Result<()> {
        self.external
            .update_signal_from_channel(owner, writer, receiver)
    }''', '''    ) -> std::io::Result<()> {
        if !self.graph.owns_signal(&writer) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "channel writer must be a live signal in this host's reactive graph",
            ));
        }
        self.external
            .update_signal_from_channel(owner, writer, receiver)
    }''')
    graph_checked[public_path] += '''
#[test]
fn update_channel_rejects_foreign_and_disposed_writers_before_starting_delivery()
-> anyhow::Result<()> {
    let graph = Reactive::default();
    let owner = Owner::default();
    let local = graph.signal(None::<u8>);
    let foreign_graph = Reactive::default();
    let foreign = foreign_graph.signal(None::<u8>);
    let mut host = ViewHost::new(graph, || Element::text("local"));
    let (foreign_sender, foreign_receiver) = mpsc::channel();
    let error = host.update_signal_from_channel(&owner, foreign.clone(), foreign_receiver);
    assert!(matches!(error, Err(ref error) if error.kind() == std::io::ErrorKind::InvalidInput));
    assert!(foreign_sender.send(1).is_err());
    assert_eq!(foreign.get(), None);
    local.dispose();
    let (local_sender, local_receiver) = mpsc::channel();
    let error = host.update_signal_from_channel(&owner, local, local_receiver);
    assert!(matches!(error, Err(ref error) if error.kind() == std::io::ErrorKind::InvalidInput));
    assert!(local_sender.send(2).is_err());
    Ok(())
}
'''
    patch("scoped-graph-review.patch", fixed_scoped, graph_checked)
    final = fixed_queued | graph_checked
    patch("combined-production.patch", base, final)
    for path, source in final.items():
        write("candidate/" + path, source)
    write("review-source.json", json.dumps([
        {"path": path, "bytes": len(source.encode()), "lf_sha256": digest(source.encode())}
        for path, source in final.items()
    ], indent=2) + "\n")
    write("preparation.json", json.dumps({
        "original_manifest_sha256": digest(old_raw), "original_artifact_count": old["artifact_count"],
        "original_artifacts_verified": True, "current_existing_bases_lf_equal": True,
        "candidate_paths": len(final), "production_modified": False, "cargo_executed": False,
        "native_executed": False, "original_candidate_modified": False,
    }, indent=2) + "\n")
    ast.parse(Path(__file__).read_text(encoding="utf-8"))
    print(json.dumps({"target_prepared": True, "candidate_paths": len(final),
                      "original_manifest_sha256": digest(old_raw), "cargo_executed": False,
                      "native_executed": False}, indent=2))


if __name__ == "__main__":
    main()
