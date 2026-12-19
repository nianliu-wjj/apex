//! Synchronous mitt-style dispatch; the application buses keep their separate isolation policy.

use std::cell::RefCell;
use std::convert::Infallible;
use std::hash::Hash;
use std::rc::Rc;

use indexmap::IndexMap;

/// Registry key. The wildcard is a distinct subscription, not an emittable event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MittTopic<K> {
    /// An exact case-sensitive key (or an application-defined identity key).
    Event(K),
    /// Invoked for every event after its exact-key handlers.
    Wildcard,
}

/// A shared callback. Both phases receive the same unmodified key and payload. A callback for a
/// named topic can ignore the key. Handler identity is the `Rc`, not the closure's type or value.
pub type MittHandler<K, V, E = Infallible> = Rc<dyn Fn(&K, &V) -> Result<(), E>>;

/// Live listener list. Removing an individual handler edits it in place; clearing a topic replaces it.
pub type MittListeners<K, V, E = Infallible> = Rc<RefCell<Vec<MittHandler<K, V, E>>>>;

/// Live insertion-ordered registry. Mutate or enumerate it between calls, not while holding a
/// borrow across user code. Use the map's `clear` to remove every topic.
pub type MittRegistry<K, V, E = Infallible> =
    Rc<RefCell<IndexMap<MittTopic<K>, MittListeners<K, V, E>>>>;

/// Single-threaded event emitter with mitt's ordered, synchronous dispatch and mutable registry.
/// Use `()` for omitted payloads, `Option<T>` for optional ones, or an enum for different payloads.
/// When a listener needs to keep a handle to its own registry, use `Rc::downgrade(all)` or unregister
/// it explicitly to avoid ownership cycles.
pub struct Mitt<K, V, E = Infallible>(MittRegistry<K, V, E>);

impl<K, V, E> Default for Mitt<K, V, E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V, E> Clone for Mitt<K, V, E> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<K, V, E> Mitt<K, V, E> {
    /// Creates an empty emitter.
    #[must_use]
    pub fn new() -> Self {
        Self::with_registry(Rc::default())
    }

    /// Uses an existing registry without copying its topics or listeners.
    #[must_use]
    pub fn with_registry(all: MittRegistry<K, V, E>) -> Self {
        Self(all)
    }

    /// The original registry; changes are visible to all handles sharing it.
    #[must_use]
    pub fn all(&self) -> &MittRegistry<K, V, E> {
        &self.0
    }
}

impl<K: Eq + Hash + Clone, V, E> Mitt<K, V, E> {
    /// Appends one registration, including if the same handler is already present.
    pub fn on(&self, topic: MittTopic<K>, handler: MittHandler<K, V, E>) {
        let listeners = Rc::clone(self.0.borrow_mut().entry(topic).or_default());
        listeners.borrow_mut().push(handler);
    }

    /// Removes the first matching registration, or replaces an existing list with an empty one
    /// if `handler` is `None`. Does not create an absent topic or delete an existing topic.
    pub fn off(&self, topic: &MittTopic<K>, handler: Option<&MittHandler<K, V, E>>) {
        let listeners = self.0.borrow().get(topic).cloned();
        let Some(listeners) = listeners else { return };
        if let Some(handler) = handler {
            let mut listeners = listeners.borrow_mut();
            if let Some(i) = listeners
                .iter()
                .position(|entry| Rc::ptr_eq(entry, handler))
            {
                listeners.remove(i);
            }
        } else {
            self.0.borrow_mut().insert(topic.clone(), Rc::default());
        }
    }

    /// Runs exact-key listeners first, then looks up wildcard listeners. Each phase takes its own
    /// snapshot and releases all borrows before callbacks, including during recursive emits.
    ///
    /// # Errors
    /// Returns the first listener error unchanged, without executing the remaining listeners.
    /// Listener panics are not intercepted.
    pub fn emit(&self, key: &K, value: &V) -> Result<(), E> {
        for topic in [MittTopic::Event(key.clone()), MittTopic::Wildcard] {
            let listeners = self.0.borrow().get(&topic).cloned();
            if let Some(listeners) = listeners {
                let snapshot = listeners.borrow().clone();
                for handler in snapshot {
                    handler(key, value)?;
                }
            }
        }
        Ok(())
    }
}
