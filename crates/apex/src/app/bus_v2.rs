//! Bus v2 (GAP-ANALYSIS-V2 §12.2 & §18.11): typed + wildcard `BusEvent` (`Typed` / `Any`),
//! duplicate listener support where `off_first` removes only the first registration,
//! typed-before-wildcard delivery ordering, per-tag clearing, bounded backpressure queue with
//! drop accounting, and per-listener panic/error isolation.

use std::any::Any;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use crate::app::BusHandler;

/// Event envelope delivered to wildcard (`on_any`) listeners on [`WildcardBus`].
#[derive(Clone)]
pub enum BusEvent<E> {
    /// Strongly typed application event.
    Typed(E),
    /// Dynamically typed cross-module / cross-process payload.
    Any(Arc<dyn Any + Send + Sync>),
}

/// Queue overflow behavior for [`WildcardBus::enqueue`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum BackpressurePolicy {
    /// Evicts the oldest queued event to admit the newest one.
    #[default]
    DropOldest,
    /// Rejects the incoming event while preserving already queued items.
    DropNewest,
}

/// Shared callback invoked for wildcard (`*`) subscriptions.
pub type AnyBusHandler<E> = Rc<dyn Fn(&BusEvent<E>) -> Result<(), String>>;

struct TaggedEntry<E, K> {
    id: u64,
    tag: K,
    handler: BusHandler<E>,
}

struct AnyEntry<E> {
    id: u64,
    handler: AnyBusHandler<E>,
}

struct WildcardBusInner<E, K> {
    next_id: u64,
    tagged: Vec<TaggedEntry<E, K>>,
    wildcard: Vec<AnyEntry<E>>,
    queue: VecDeque<BusEvent<E>>,
    max_queue_depth: usize,
    policy: BackpressurePolicy,
    dropped_count: u64,
    error_count: u64,
}

/// RAII token unsubscribing a [`WildcardBus`] tagged or wildcard listener on drop.
pub struct WildcardSubscription<E, K = String> {
    id: u64,
    inner: Weak<RefCell<WildcardBusInner<E, K>>>,
}

impl<E, K> Drop for WildcardSubscription<E, K> {
    fn drop(&mut self) {
        if let Some(inner) = self.inner.upgrade() {
            let mut guard = inner.borrow_mut();
            guard.tagged.retain(|e| e.id != self.id);
            guard.wildcard.retain(|e| e.id != self.id);
        }
    }
}

/// Mitt-inspired typed + wildcard event bus with bounded backpressure accounting and panic isolation.
pub struct WildcardBus<E, K = String> {
    inner: Rc<RefCell<WildcardBusInner<E, K>>>,
    tag_for: Rc<dyn Fn(&E) -> K>,
}

impl<E, K> Clone for WildcardBus<E, K> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
            tag_for: Rc::clone(&self.tag_for),
        }
    }
}

impl<E: Clone + 'static, K: Eq + Clone + 'static> WildcardBus<E, K> {
    /// Creates a bus with default backpressure depth (`256`, `DropOldest`).
    #[must_use]
    pub fn new(tag_for: impl Fn(&E) -> K + 'static) -> Self {
        Self::with_backpressure(tag_for, 256, BackpressurePolicy::DropOldest)
    }

    /// Creates a bus with explicit queue capacity and [`BackpressurePolicy`].
    #[must_use]
    pub fn with_backpressure(
        tag_for: impl Fn(&E) -> K + 'static,
        max_queue_depth: usize,
        policy: BackpressurePolicy,
    ) -> Self {
        Self {
            tag_for: Rc::new(tag_for),
            inner: Rc::new(RefCell::new(WildcardBusInner {
                next_id: 1,
                tagged: Vec::new(),
                wildcard: Vec::new(),
                queue: VecDeque::new(),
                max_queue_depth: max_queue_depth.max(1),
                policy,
                dropped_count: 0,
                error_count: 0,
            })),
        }
    }

    /// Subscribes `handler` under `tag`. Registering the same `Rc` handler multiple times is allowed.
    #[must_use]
    pub fn on_tag(&self, tag: K, handler: BusHandler<E>) -> WildcardSubscription<E, K> {
        let mut inner = self.inner.borrow_mut();
        let id = inner.next_id;
        inner.next_id = inner.next_id.saturating_add(1);
        inner.tagged.push(TaggedEntry { id, tag, handler });
        WildcardSubscription {
            id,
            inner: Rc::downgrade(&self.inner),
        }
    }

    /// Removes only the FIRST registration matching `(tag, handler)` by pointer identity (`mitt.off`).
    pub fn off_first(&self, tag: &K, handler: &BusHandler<E>) -> bool {
        let mut inner = self.inner.borrow_mut();
        if let Some(pos) = inner
            .tagged
            .iter()
            .position(|e| &e.tag == tag && Rc::ptr_eq(&e.handler, handler))
        {
            inner.tagged.remove(pos);
            true
        } else {
            false
        }
    }

    /// Subscribes a wildcard (`*`) listener invoked for EVERY typed and untyped event, strictly
    /// after typed/tagged listeners finish.
    #[must_use]
    pub fn on_any(&self, handler: AnyBusHandler<E>) -> WildcardSubscription<E, K> {
        let mut inner = self.inner.borrow_mut();
        let id = inner.next_id;
        inner.next_id = inner.next_id.saturating_add(1);
        inner.wildcard.push(AnyEntry { id, handler });
        WildcardSubscription {
            id,
            inner: Rc::downgrade(&self.inner),
        }
    }

    /// Removes all tagged listeners registered under `tag` while leaving other tags and `on_any` intact.
    pub fn clear_tag(&self, tag: &K) {
        self.inner.borrow_mut().tagged.retain(|e| &e.tag != tag);
    }

    /// Removes every tagged and wildcard listener (`all.clear()`).
    pub fn all_clear(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.tagged.clear();
        inner.wildcard.clear();
    }

    /// Publishes a typed event: matching tagged listeners run first, followed by wildcard listeners.
    /// Listener errors and panics are isolated and returned without aborting sibling subscribers.
    pub fn emit(&self, event: &E) -> Vec<String> {
        let tag = (self.tag_for)(event);
        let (tagged_snapshot, wildcard_snapshot) = {
            let inner = self.inner.borrow();
            let tagged = inner
                .tagged
                .iter()
                .filter(|e| e.tag == tag)
                .map(|e| Rc::clone(&e.handler))
                .collect::<Vec<_>>();
            let wild = inner
                .wildcard
                .iter()
                .map(|e| Rc::clone(&e.handler))
                .collect::<Vec<_>>();
            (tagged, wild)
        };
        let mut errors = Vec::new();
        for handler in tagged_snapshot {
            match catch_unwind(AssertUnwindSafe(|| handler(event))) {
                Ok(Ok(())) => {}
                Ok(Err(msg)) => errors.push(msg),
                Err(_) => errors.push(String::from("tagged bus listener panicked")),
            }
        }
        let envelope = BusEvent::Typed(event.clone());
        for handler in wildcard_snapshot {
            match catch_unwind(AssertUnwindSafe(|| handler(&envelope))) {
                Ok(Ok(())) => {}
                Ok(Err(msg)) => errors.push(msg),
                Err(_) => errors.push(String::from("wildcard bus listener panicked")),
            }
        }
        self.record_errors(&errors);
        errors
    }

    /// Publishes a dynamically typed [`BusEvent::Any`] payload to all `on_any` listeners.
    pub fn emit_any(&self, payload: Arc<dyn Any + Send + Sync>) -> Vec<String> {
        let wildcard_snapshot: Vec<_> = self
            .inner
            .borrow()
            .wildcard
            .iter()
            .map(|e| Rc::clone(&e.handler))
            .collect();
        let envelope = BusEvent::Any(payload);
        let mut errors = Vec::new();
        for handler in wildcard_snapshot {
            match catch_unwind(AssertUnwindSafe(|| handler(&envelope))) {
                Ok(Ok(())) => {}
                Ok(Err(msg)) => errors.push(msg),
                Err(_) => errors.push(String::from("wildcard bus listener panicked")),
            }
        }
        self.record_errors(&errors);
        errors
    }

    /// Enqueues an event under bounded backpressure, returning `false` if the incoming event was dropped.
    pub fn enqueue(&self, event: BusEvent<E>) -> bool {
        let mut inner = self.inner.borrow_mut();
        if inner.queue.len() >= inner.max_queue_depth {
            inner.dropped_count = inner.dropped_count.saturating_add(1);
            match inner.policy {
                BackpressurePolicy::DropOldest => {
                    let _ = inner.queue.pop_front();
                    inner.queue.push_back(event);
                    true
                }
                BackpressurePolicy::DropNewest => false,
            }
        } else {
            inner.queue.push_back(event);
            true
        }
    }

    /// Drains all queued events in FIFO order, returning all isolated listener errors.
    pub fn drain_queue(&self) -> Vec<String> {
        let pending: Vec<_> = {
            let mut inner = self.inner.borrow_mut();
            inner.queue.drain(..).collect()
        };
        let mut all_errors = Vec::new();
        for ev in pending {
            match ev {
                BusEvent::Typed(t) => all_errors.extend(self.emit(&t)),
                BusEvent::Any(a) => all_errors.extend(self.emit_any(a)),
            }
        }
        all_errors
    }

    /// Number of events currently buffered in the backpressure queue.
    #[must_use]
    pub fn queued_len(&self) -> usize {
        self.inner.borrow().queue.len()
    }

    /// Cumulative number of events dropped due to backpressure overflow.
    #[must_use]
    pub fn dropped_count(&self) -> u64 {
        self.inner.borrow().dropped_count
    }

    /// Cumulative number of isolated listener errors and panics observed.
    #[must_use]
    pub fn error_count(&self) -> u64 {
        self.inner.borrow().error_count
    }

    /// Snapshot of currently registered tags (including duplicates).
    #[must_use]
    pub fn tag_snapshot(&self) -> Vec<K> {
        self.inner
            .borrow()
            .tagged
            .iter()
            .map(|e| e.tag.clone())
            .collect()
    }

    fn record_errors(&self, errors: &[String]) {
        if !errors.is_empty() {
            let mut inner = self.inner.borrow_mut();
            inner.error_count = inner.error_count.saturating_add(errors.len() as u64);
        }
    }
}
