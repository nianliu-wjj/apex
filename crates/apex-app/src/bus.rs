//! Narrow typed [`AppBus`] with RAII [`Subscription`] handles and per-listener panic/error isolation.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::{Rc, Weak};

/// Shared callback; keyed unsubscription compares handles by identity, not by their contents.
pub type BusHandler<E> = Rc<dyn Fn(&E) -> Result<(), String>>;

enum ListenerKind<K> {
    Ordinary,
    Tagged(K),
    Observer,
}

struct Listener<E, K> {
    id: u64,
    kind: ListenerKind<K>,
    handler: BusHandler<E>,
}

struct BusInner<E, K> {
    next_id: u64,
    listeners: Vec<Listener<E, K>>,
    error_count: u64,
}

/// RAII subscription token that automatically removes its listener from [`AppBus`] on drop.
pub struct Subscription<E, K = ()> {
    id: u64,
    inner: Weak<RefCell<BusInner<E, K>>>,
}

impl<E, K> Drop for Subscription<E, K> {
    fn drop(&mut self) {
        if let Some(inner) = self.inner.upgrade() {
            let removed = {
                let mut inner = inner.borrow_mut();
                inner
                    .listeners
                    .iter()
                    .position(|listener| listener.id == self.id)
                    .map(|position| inner.listeners.remove(position))
            };
            drop(removed);
        }
    }
}

/// Typed event bus with error isolation so one failing listener never breaks sibling subscribers.
pub struct AppBus<E, K = ()> {
    inner: Rc<RefCell<BusInner<E, K>>>,
    tag_for: Rc<dyn Fn(&E) -> K>,
}

impl<E> Default for AppBus<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E, K> Clone for AppBus<E, K> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
            tag_for: Rc::clone(&self.tag_for),
        }
    }
}

impl<E> AppBus<E> {
    /// Creates an empty event bus.
    #[must_use]
    pub fn new() -> Self {
        Self::with_tag(|_| ())
    }
}

impl<E, K: Eq> AppBus<E, K> {
    /// Creates a bus with a function extracting a tag from each event (an enum or a string, for example).
    #[must_use]
    pub fn with_tag(tag_for: impl Fn(&E) -> K + 'static) -> Self {
        Self {
            tag_for: Rc::new(tag_for),
            inner: Rc::new(RefCell::new(BusInner {
                next_id: 1,
                listeners: Vec::new(),
                error_count: 0,
            })),
        }
    }

    /// Subscribes a fallible listener and returns an RAII [`Subscription`] handle.
    #[must_use]
    pub fn subscribe(
        &self,
        handler: impl Fn(&E) -> Result<(), String> + 'static,
    ) -> Subscription<E, K> {
        self.register(ListenerKind::Ordinary, Rc::new(handler))
    }

    /// Registers a callback for `tag`. The same callback may be registered multiple times.
    #[must_use]
    pub fn subscribe_tag(&self, tag: K, handler: BusHandler<E>) -> Subscription<E, K> {
        self.register(ListenerKind::Tagged(tag), handler)
    }

    /// Removes the first registration of this callback under `tag`.
    pub fn unsubscribe_tag(&self, tag: &K, handler: &BusHandler<E>) -> bool {
        let removed = self
            .inner
            .borrow_mut()
            .listeners
            .extract_if(.., |listener| {
                matches!(&listener.kind, ListenerKind::Tagged(key) if key == tag)
                    && Rc::ptr_eq(&listener.handler, handler)
            })
            .next();
        removed.is_some()
    }

    /// Removes every registration under `tag`, without removing general listeners or observers.
    pub fn clear_tag(&self, tag: &K) {
        let removed = self
            .inner
            .borrow_mut()
            .listeners
            .extract_if(
                ..,
                |listener| matches!(&listener.kind, ListenerKind::Tagged(key) if key == tag),
            )
            .collect::<Vec<_>>();
        drop(removed);
    }

    /// Observes every event after ordinary listeners, regardless of registration order.
    /// Applications can use an enum for `E` to carry each event's tag and payload together.
    #[must_use]
    pub fn observe(
        &self,
        handler: impl Fn(&E) -> Result<(), String> + 'static,
    ) -> Subscription<E, K> {
        self.register(ListenerKind::Observer, Rc::new(handler))
    }

    fn register(&self, kind: ListenerKind<K>, handler: BusHandler<E>) -> Subscription<E, K> {
        let mut inner = self.inner.borrow_mut();
        let id = inner.next_id;
        inner.next_id = inner.next_id.saturating_add(1);
        inner.listeners.push(Listener { id, kind, handler });
        Subscription {
            id,
            inner: Rc::downgrade(&self.inner),
        }
    }

    /// Removes all listeners and observers. An emission already in progress keeps its snapshot.
    pub fn clear(&self) {
        let removed = std::mem::take(&mut self.inner.borrow_mut().listeners);
        drop(removed);
    }

    /// Publishes `event` to a snapshot of listeners and observers, isolating errors and unwinding panics.
    /// Changes to subscriptions during a callback take effect on the next emission.
    pub fn emit(&self, event: &E) -> Vec<String> {
        let tag = (self.tag_for)(event);
        let listeners = {
            let inner = self.inner.borrow();
            inner
                .listeners
                .iter()
                .filter(|listener| match &listener.kind {
                    ListenerKind::Ordinary => true,
                    ListenerKind::Tagged(key) => *key == tag,
                    ListenerKind::Observer => false,
                })
                .chain(
                    inner
                        .listeners
                        .iter()
                        .filter(|listener| matches!(listener.kind, ListenerKind::Observer)),
                )
                .map(|listener| Rc::clone(&listener.handler))
                .collect::<Vec<_>>()
        };
        let mut errors = Vec::new();
        for listener in listeners {
            match catch_unwind(AssertUnwindSafe(|| listener(event))) {
                Ok(Ok(())) => {}
                Ok(Err(message)) => errors.push(message),
                Err(_) => errors.push(String::from("event listener panicked")),
            }
        }
        if !errors.is_empty() {
            let mut inner = self.inner.borrow_mut();
            inner.error_count = inner.error_count.saturating_add(errors.len() as u64);
        }
        errors
    }

    /// Returns active subscriber count.
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.inner.borrow().listeners.len()
    }

    /// Returns total isolated listener errors observed.
    #[must_use]
    pub fn error_count(&self) -> u64 {
        self.inner.borrow().error_count
    }
}
