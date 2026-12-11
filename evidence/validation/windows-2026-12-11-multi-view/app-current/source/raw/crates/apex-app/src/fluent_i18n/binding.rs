//! A local tracked language signal and an observer-owned weak frame subscription.

use std::borrow::Cow;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use apex_reactive::{Reactive, Signal};
use apex_runtime::{FrameRequester, ViewObserver};

use super::{FluentArgs, FluentFormat, FluentI18n, FluentValue, Message};

pub(super) struct BindingWake {
    requester: Mutex<Option<FrameRequester>>,
}

impl BindingWake {
    pub(super) fn request_frame(&self) {
        let requester = self
            .requester
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(requester) = requester {
            let _ = requester.request_frame();
        }
    }
}

/// UI-thread language binding for one reactive graph and desktop window.
///
/// Format within a tracked view build, and give [`Self::observer`] to the native
/// view runner. The observer owns the subscription; binding/message clones do
/// not keep a window or subscription alive. Use a separate binding per window.
#[derive(Clone)]
pub struct FluentBinding {
    i18n: FluentI18n,
    revision: Signal<u64>,
}

impl FluentBinding {
    /// Creates a local tracked signal. Native wake starts when its observer is attached.
    pub fn new(i18n: FluentI18n, graph: &Reactive) -> Self {
        let revision = graph.signal(i18n.revision());
        Self { i18n, revision }
    }

    /// Registers an observer-owned weak subscription and reads its initial revision atomically.
    ///
    /// The observer must run on this binding's UI thread. Drop it to unsubscribe;
    /// a retained binding alone does not subscribe. No polling deadline is used.
    pub fn observer(&self) -> FluentObserver {
        let wake = Arc::new(BindingWake {
            requester: Mutex::new(None),
        });
        let revision = {
            let mut state = self
                .i18n
                .state
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.bindings.retain(|binding| binding.strong_count() > 0);
            state.bindings.push(Arc::downgrade(&wake));
            state.revision
        };
        self.revision.set(revision);
        FluentObserver {
            binding: self.clone(),
            wake,
        }
    }

    /// Tracks the local revision, then formats with the existing Fluent core.
    pub fn format(&self, namespace: &str, id: &str, args: Option<&FluentArgs<'_>>) -> FluentFormat {
        let _ = self.revision.get();
        self.i18n.format(namespace, id, args)
    }

    /// Creates a tracked application-namespace message with the existing Message semantics.
    pub fn message<'args>(&self, id: impl Into<String>) -> FluentBoundMessage<'args> {
        FluentBoundMessage {
            revision: self.revision.clone(),
            message: self.i18n.message(id),
        }
    }

    /// Creates a tracked message in an independent namespace.
    pub fn message_namespaced<'args>(
        &self,
        namespace: impl Into<String>,
        id: impl Into<String>,
    ) -> FluentBoundMessage<'args> {
        FluentBoundMessage {
            revision: self.revision.clone(),
            message: self.i18n.message_namespaced(namespace, id),
        }
    }
}

/// A Message that reads a UI-thread revision signal at actual formatting time.
///
/// Argument and formatting behavior delegate to the existing Message. Store or
/// build this handle before a locale change; its later Display still tracks the view.
pub struct FluentBoundMessage<'args> {
    revision: Signal<u64>,
    message: Message<'args>,
}

impl<'args> FluentBoundMessage<'args> {
    /// Adds a real Fluent value, preserving numeric plural/select arguments.
    pub fn arg(
        mut self,
        key: impl Into<Cow<'args, str>>,
        value: impl Into<FluentValue<'args>>,
    ) -> Self {
        self.message = self.message.arg(key, value);
        self
    }

    /// Tracks the binding revision and keeps the existing formatting diagnostics.
    pub fn format(&self) -> FluentFormat {
        let _ = self.revision.get();
        self.message.format()
    }
}

impl fmt::Display for FluentBoundMessage<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.format().value())
    }
}

/// A UI-thread observer that transfers background language changes into a tracked signal.
///
/// Its private token is strongly owned here and weakly held by the core. The
/// token stores only FrameRequester, which itself weakly refers to the window.
/// Native frames update the signal before ViewHost synchronizes; presentation
/// callbacks never mutate it and no periodic deadline is scheduled.
pub struct FluentObserver {
    binding: FluentBinding,
    wake: Arc<BindingWake>,
}

impl ViewObserver for FluentObserver {
    fn on_frame_requester(&mut self, requester: FrameRequester) {
        *self
            .wake
            .requester
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(requester.clone());
        // Changes after registration but before the native handle exists may
        // have had no place to wake. Install first, then sample and compensate.
        if self.binding.revision.get() != self.binding.i18n.revision() {
            let _ = requester.request_frame();
        }
    }

    fn on_frame(&mut self, _now: Instant) -> bool {
        let revision = self.binding.i18n.revision();
        if revision == self.binding.revision.get() {
            return false;
        }
        self.binding.revision.set(revision);
        true
    }
}

impl Drop for FluentObserver {
    fn drop(&mut self) {
        let subscription = Arc::downgrade(&self.wake);
        let mut state = self
            .binding
            .i18n
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state
            .bindings
            .retain(|binding| !binding.ptr_eq(&subscription) && binding.strong_count() > 0);
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use super::{Arc, FluentBinding, FluentI18n, Reactive};
    use crate::Translations;

    fn language_state() -> FluentI18n {
        let mut inputs = Translations::new();
        assert!(inputs.add("en", "title = English\n").is_ok());
        assert!(inputs.add("fr", "title = Français\n").is_ok());
        let catalog = match inputs.build() {
            Ok(catalog) => catalog,
            Err(errors) => unreachable!("{errors:?}"),
        };
        FluentI18n::new(catalog, &["en"])
    }

    #[test]
    fn dropping_observer_releases_subscription_even_with_retained_binding() {
        let i18n = language_state();
        let graph = Reactive::default();
        let binding = FluentBinding::new(i18n.clone(), &graph);
        let observer = binding.observer();
        let subscription = Arc::downgrade(&observer.wake);
        assert_eq!(
            i18n.state
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .bindings
                .len(),
            1
        );
        drop(observer);
        assert!(subscription.upgrade().is_none());
        assert!(
            i18n.state
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .bindings
                .is_empty()
        );
        assert!(i18n.set_locale(&["fr"]));
        assert!(
            i18n.state
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .bindings
                .is_empty()
        );
        assert_eq!(binding.message("title").to_string(), "Français");
        let _observer = binding.observer();
        assert_eq!(
            i18n.state
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .bindings
                .len(),
            1
        );
    }

    #[test]
    fn core_write_lock_is_released_before_wake_waits_on_its_requester() {
        let graph = Reactive::default();
        let i18n = language_state();
        let binding = FluentBinding::new(i18n.clone(), &graph);
        let observer = binding.observer();
        let requester_guard = observer
            .wake
            .requester
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let changed = i18n.clone();
        let worker = thread::spawn(move || changed.set_locale(&["fr"]));
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut accessible = false;
        while Instant::now() < deadline {
            if let Ok(state) = i18n.state.try_read()
                && state.revision == 1
            {
                accessible = true;
                break;
            }
            thread::yield_now();
        }
        // Release the blocker before asserting or joining, even on failure.
        drop(requester_guard);
        assert!(matches!(worker.join(), Ok(true)));
        assert!(accessible, "wake retained the core write lock");
    }
}
