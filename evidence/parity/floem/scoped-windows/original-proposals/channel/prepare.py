"""Prepare separate target-only scoped-event and queued-listener patches."""

import difflib
import hashlib
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROOT = next(path for path in HERE.parents if (path / "Cargo.toml").is_file())


def identity(path, data):
    return {"path": path, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(),
            "lf_sha256": hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest()}


def write_new(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as stream:
        stream.write(data)


def main():
    paths = ["crates/apex-reactive/src/reactive.rs", "crates/apex-runtime/src/view.rs",
             "crates/apex-runtime/src/lib.rs", "crates/apex-reactive/src/cascade.rs",
             "crates/apex-reactive/tests/cascade_and_bridges.rs"]
    bases = {}
    for path in paths:
        data = (ROOT / path).read_bytes()
        write_new(HERE / "raw-base" / path, data)
        bases[path] = data.replace(b"\r\n", b"\n").decode()
    source = bases[paths[0]].replace("value: RefCell::new(Rc::new(value)),", "value: RefCell::new(Some(Rc::new(value))),", 1)
    marker = "    /// Creates a cached value that runs on first read and after its dependencies change.\n"
    assert source.count(marker) == 1
    source = source.replace(marker, '''    /// Creates a signal whose value and dependency node are disposed with `owner`.
    /// Reads after disposal use `try_get`/`try_with`; `get`/`with` then panic.
    #[must_use]
    pub fn signal_owned<T: 'static>(&self, owner: &Owner, value: T) -> Signal<T> {
        let signal = self.signal(value);
        let cleanup = signal.clone();
        owner.on_cleanup(move || cleanup.dispose());
        signal
    }

''' + marker)
    start = source.index("struct Value<T> {")
    end = source.index("/// A cloneable handle to a lazily recomputed, tracked value.", start)
    source = source[:start] + '''struct Value<T> {
    link: Link,
    value: RefCell<Option<Rc<T>>>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> Signal<T> {
    fn snapshot(&self) -> Option<Rc<T>> {
        self.0.value.borrow().clone()
    }

    /// Reads without requiring `T: Clone`, tracking the active computation.
    /// The stored borrow is released before invoking `read`.
    pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        self.try_with(|value| read(value.expect("The signal has been disposed.")))
    }

    /// Reads `None` after explicit or owner disposal, otherwise tracks this value.
    pub fn try_with<R>(&self, read: impl FnOnce(Option<&T>) -> R) -> R {
        let value = self.snapshot();
        if value.is_some() && let Some(shared) = self.0.link.shared.upgrade() {
            shared.track(self.0.link.id);
        }
        read(value.as_deref())
    }

    /// Replaces arbitrary `T` and always invalidates readers, including equal values.
    /// A disposed signal rejects later writes by dropping the supplied value.
    pub fn replace(&self, value: T) {
        if self.snapshot().is_none() {
            return;
        }
        let old = self.0.value.replace(Some(Rc::new(value)));
        if let Some(shared) = self.0.link.shared.upgrade() {
            shared.invalidate(self.0.link.id);
        }
        drop(old);
    }

    /// Releases the current value and removes dependencies. This is idempotent.
    pub fn dispose(&self) {
        let old = self.0.value.take();
        if let Some(shared) = self.0.link.shared.upgrade() {
            shared.remove(self.0.link.id);
        }
        drop(old);
    }
}

impl<T: Clone> Signal<T> {
    /// Reads the current value and tracks the active computation.
    pub fn get(&self) -> T {
        self.try_get().expect("The signal has been disposed.")
    }

    /// Returns `None` after explicit or owner disposal.
    pub fn try_get(&self) -> Option<T> {
        self.try_with(|value| value.cloned())
    }
}

impl<T: Clone + PartialEq> Signal<T> {
    /// Replaces the value and invalidates readers only when it changes.
    pub fn set(&self, value: T) {
        let Some(current) = self.snapshot() else { return };
        if *current == value {
            return;
        }
        self.replace(value);
    }

    /// Edits a copy of the current value without holding a borrow across `apply`.
    pub fn update(&self, apply: impl FnOnce(&mut T)) {
        let Some(current) = self.snapshot() else { return };
        let mut value = (*current).clone();
        apply(&mut value);
        self.set(value);
    }
}

''' + source[end:]
    scoped = {paths[0]: source}
    source = bases[paths[1]].replace("use crate::desktop::{App, run_with};", "use crate::desktop::{App, run_with};\nuse crate::ext_event::ExternalEvents;")
    source = source.replace("    pending_sync: ViewSyncTiming,", "    pending_sync: ViewSyncTiming,\n    external: ExternalEvents,")
    source = source.replace("            pending_sync: ViewSyncTiming::default(),", "            pending_sync: ViewSyncTiming::default(),\n            external: ExternalEvents::default(),")
    marker = "    /// Registers the application's window commands and bindings for [`run_view`].\n"
    assert source.count(marker) == 1
    source = source.replace(marker, '''    /// Creates a one-shot worker sender bound to this view and a child of `owner`.
    /// The callback remains on the UI thread and may capture non-Send signals.
    /// `Ok(())` acknowledges enqueueing; disposal can still cancel pending delivery.
    pub fn create_ext_action<T, F>(
        &mut self,
        owner: &crate::Owner,
        action: F,
    ) -> impl FnOnce(T) -> Result<(), std::sync::mpsc::SendError<T>> + Send + 'static + use<T, F>
    where
        T: Send + 'static,
        F: FnOnce(T) + 'static,
    {
        self.external.create_ext_action(owner, action)
    }

    /// Creates an initially empty owner-bound signal fed in FIFO order by `receiver`.
    /// Source disconnect disposes this created signal; no final None write is fabricated.
    /// # Errors
    /// Returns an OS error if the cancellable receiver thread cannot be started.
    pub fn create_signal_from_channel<T: Send + 'static>(
        &mut self,
        owner: &crate::Owner,
        receiver: std::sync::mpsc::Receiver<T>,
    ) -> std::io::Result<crate::Signal<Option<T>>> {
        self.external.create_signal_from_channel(&self.graph, owner, receiver)
    }

    /// Feeds an existing signal; disconnect closes delivery without disposing that signal.
    /// # Errors
    /// Returns an OS error if the cancellable receiver thread cannot be started.
    pub fn update_signal_from_channel<T: Send + 'static>(
        &mut self,
        owner: &crate::Owner,
        writer: crate::Signal<Option<T>>,
        receiver: std::sync::mpsc::Receiver<T>,
    ) -> std::io::Result<()> {
        self.external.update_signal_from_channel(owner, writer, receiver)
    }

''' + marker)
    old = '''        let mut remaining_callbacks = max_callbacks;
        let mut deferred = false;'''
    new = '''        let external_started = Instant::now();
        let external_callbacks = self.external.drain(&self.graph, max_callbacks, started, time_budget);
        self.last_sync.build += external_started.elapsed();
        let mut remaining_callbacks = max_callbacks.saturating_sub(external_callbacks);
        let mut deferred = self.external.has_pending();'''
    assert source.count(old) == 1
    source = source.replace(old, new)
    source = source.replace("self.graph.has_pending() || self.pending.borrow().is_some()", "self.graph.has_pending() || self.pending.borrow().is_some() || self.external.has_pending()")
    source = source.replace("                observer.on_frame_requester(window.frame_requester());", "                let requester = window.frame_requester();\n                host.external.bind(requester.clone());\n                observer.on_frame_requester(requester);")
    scoped[paths[1]] = source
    scoped[paths[2]] = bases[paths[2]].replace("mod desktop;", "mod desktop;\nmod ext_event;", 1)
    for name in ["ext_event.rs", "ext_event_tests.rs"]:
        scoped[f"crates/apex-runtime/src/{name}"] = (HERE / name).read_text(encoding="utf-8")
    scoped["crates/apex-reactive/tests/scoped_signal.rs"] = (HERE / "scoped_signal.rs").read_text(encoding="utf-8")
    shared = bases[paths[3]].replace("Box<dyn Fn(&T)>", "Rc<dyn Fn(&T)>")
    shared = shared.replace("push((id, Box::new(listener)))", "push((id, Rc::new(listener)))")
    old = '''        for item in &pending {
            let subs = self.subscribers.borrow();
            for (_, callback) in subs.iter() {
                callback(item);
            }
        }'''
    new = '''        for item in &pending {
            let subscribers = self.subscribers.borrow().clone();
            for (id, callback) in subscribers {
                let connected = self.subscribers.borrow().iter().any(|(entry, _)| *entry == id);
                if connected {
                    callback(item);
                }
            }
        }'''
    assert shared.count(old) == 1
    shared = shared.replace(old, new)
    shared_files = {paths[3]: shared, paths[4]: bases[paths[4]] + (HERE / "queued_cleanup_tests.rs").read_text(encoding="utf-8")}
    for group, files in [("scoped", scoped), ("queued-cleanup", shared_files)]:
        patch = ""
        identities = []
        for path, final in files.items():
            data = final.encode()
            write_new(HERE / group / path, data)
            identities.append(identity(path, data))
            patch += "".join(difflib.unified_diff(bases.get(path, "").splitlines(keepends=True), final.splitlines(keepends=True),
                                               fromfile="a/" + path if path in bases else "/dev/null", tofile="b/" + path))
        write_new(HERE / f"{group}.patch", patch.encode())
        write_new(HERE / f"{group}-source.json", (json.dumps(identities, indent=2) + "\n").encode())
    write_new(HERE / "base-source.json", (json.dumps([identity(path, (HERE / "raw-base" / path).read_bytes()) for path in paths], indent=2) + "\n").encode())
    print("target-only proposals prepared; not applied, compiled or executed")


if __name__ == "__main__":
    main()
