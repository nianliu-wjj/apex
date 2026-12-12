//! Unified property value cascading (`ValueStore`), bidirectional bindings (`link_two_way`),
//! cross-thread queued channels with automatic disconnect, and parent-child ownership/validity
//! invalidation graphs.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use thiserror::Error;

use crate::{Effect, Owner, Reactive, Signal};

/// Priority tier governing how competing property writers resolve inside [`ValueStore`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValuePriority {
    /// Fallback baseline defined by the widget or schema.
    #[default]
    Default = 0,
    /// Active theme token layer.
    Theme = 1,
    /// Style sheet / selector rule layer.
    Style = 2,
    /// Reactive data binding layer.
    Binding = 3,
    /// Explicit local value assigned directly to the control.
    Local = 4,
    /// Active transition or keyframe animation override (highest priority).
    Animation = 5,
}

/// Stable handle returned when inserting an entry into a [`ValueStore`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueEntryId(u64);

impl ValueEntryId {
    /// Raw monotonic entry identifier.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone)]
struct ValueEntry<T> {
    id: ValueEntryId,
    priority: ValuePriority,
    frame_id: u64,
    value: T,
}

/// Deterministic multi-source property cascade stack where Default/Theme/Style/Binding/Local/Animation
/// writers compete without overwriting each other and cleanly revert upon removal or frame clear.
#[derive(Debug, Clone)]
pub struct ValueStore<T> {
    default_value: T,
    entries: Vec<ValueEntry<T>>,
    next_id: u64,
}

impl<T> ValueStore<T> {
    /// Creates a cascade store backed by `default_value`.
    #[must_use]
    pub const fn new(default_value: T) -> Self {
        Self {
            default_value,
            entries: Vec::new(),
            next_id: 1,
        }
    }

    /// Inserts a candidate `value` at `priority` tagged with `frame_id` for whole-frame eviction.
    pub fn set(&mut self, priority: ValuePriority, value: T, frame_id: u64) -> ValueEntryId {
        let id = ValueEntryId(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
        self.entries.push(ValueEntry {
            id,
            priority,
            frame_id,
            value,
        });
        id
    }

    /// Removes a previously inserted entry by handle, falling back to the next highest priority.
    pub fn remove(&mut self, id: ValueEntryId) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        self.entries.len() != before
    }

    /// Removes all entries belonging to `frame_id` (e.g., when a style frame or animation finishes).
    pub fn clear_frame(&mut self, frame_id: u64) {
        self.entries.retain(|entry| entry.frame_id != frame_id);
    }

    /// Removes all entries at `priority`.
    pub fn clear_priority(&mut self, priority: ValuePriority) {
        self.entries.retain(|entry| entry.priority != priority);
    }

    /// Resolves the winning value across all active priority tiers (ties break by latest insertion).
    #[must_use]
    pub fn effective(&self) -> &T {
        let mut best: Option<&ValueEntry<T>> = None;
        for entry in &self.entries {
            let wins = match best {
                None => true,
                Some(current) => {
                    entry.priority > current.priority
                        || (entry.priority == current.priority && entry.id.0 >= current.id.0)
                }
            };
            if wins {
                best = Some(entry);
            }
        }
        best.map_or(&self.default_value, |entry| &entry.value)
    }
}

/// Active bidirectional binding handle keeping two [`Signal`]s synchronized until cancelled or
/// their owning [`Owner`] is disposed.
#[derive(Clone)]
pub struct TwoWayHandle {
    left_to_right: Effect,
    right_to_left: Effect,
}

impl TwoWayHandle {
    /// Explicitly disconnects both synchronization directions.
    pub fn disconnect(&self) {
        self.left_to_right.cancel();
        self.right_to_left.cancel();
    }
}

/// Synchronizes `left` and `right` signals bidirectionally without cyclic re-entry.
/// Writing to either signal updates its peer on the next reactive flush.
pub fn link_two_way<T>(
    graph: &Reactive,
    owner: &Owner,
    left: Signal<T>,
    right: Signal<T>,
) -> TwoWayHandle
where
    T: Clone + PartialEq + 'static,
{
    let syncing = Rc::new(Cell::new(false));
    let left_to_right = graph.effect(owner, {
        let left = left.clone();
        let right = right.clone();
        let syncing = Rc::clone(&syncing);
        move || {
            let value = left.get();
            if syncing.get() {
                return;
            }
            syncing.set(true);
            right.set(value);
            syncing.set(false);
        }
    });
    let right_to_left = graph.effect(owner, {
        let left = left.clone();
        let right = right.clone();
        let syncing = Rc::clone(&syncing);
        move || {
            let value = right.get();
            if syncing.get() {
                return;
            }
            syncing.set(true);
            left.set(value);
            syncing.set(false);
        }
    });
    TwoWayHandle {
        left_to_right,
        right_to_left,
    }
}

/// Thread-safe emitter handle allowing background workers to marshal events onto the UI thread.
#[derive(Debug)]
pub struct QueuedSender<T> {
    queue: Arc<Mutex<VecDeque<T>>>,
}

impl<T> Clone for QueuedSender<T> {
    fn clone(&self) -> Self {
        Self {
            queue: Arc::clone(&self.queue),
        }
    }
}

impl<T> QueuedSender<T> {
    /// Enqueues a payload from any thread to be delivered during the next UI-thread drain.
    pub fn emit(&self, payload: T) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.push_back(payload);
        }
    }
}

type SubscriberList<T> = Rc<RefCell<Vec<(u64, Rc<dyn Fn(&T)>)>>>;

/// RAII subscription token that automatically disconnects its listener when dropped.
pub struct QueuedSubscription<T> {
    id: u64,
    subscribers: SubscriberList<T>,
}

impl<T> Drop for QueuedSubscription<T> {
    fn drop(&mut self) {
        let removed = {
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
        drop(removed);
    }
}

/// Cross-thread queued signal channel: workers emit safely via [`QueuedSender`], while the UI
/// thread delivers payloads in FIFO order and automatically drops disconnected listeners.
pub struct QueuedChannel<T> {
    queue: Arc<Mutex<VecDeque<T>>>,
    subscribers: SubscriberList<T>,
    next_sub_id: Cell<u64>,
    draining: Cell<bool>,
}

impl<T> Default for QueuedChannel<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> QueuedChannel<T> {
    /// Creates an empty cross-thread queued channel.
    #[must_use]
    pub fn new() -> Self {
        Self {
            queue: Arc::new(Mutex::new(VecDeque::new())),
            subscribers: Rc::new(RefCell::new(Vec::new())),
            next_sub_id: Cell::new(1),
            draining: Cell::new(false),
        }
    }

    /// Returns a `Send + Sync` sender usable from background worker threads.
    #[must_use]
    pub fn sender(&self) -> QueuedSender<T> {
        QueuedSender {
            queue: Arc::clone(&self.queue),
        }
    }

    /// Registers a UI-thread listener that automatically disconnects when the returned token drops.
    #[must_use]
    pub fn subscribe(&self, listener: impl Fn(&T) + 'static) -> QueuedSubscription<T> {
        let id = self.next_sub_id.get();
        self.next_sub_id.set(id.wrapping_add(1));
        self.subscribers.borrow_mut().push((id, Rc::new(listener)));
        QueuedSubscription {
            id,
            subscribers: Rc::clone(&self.subscribers),
        }
    }

    /// Delivers the messages queued at entry and returns that batch's delivered count.
    /// A nested drain returns zero; newly enqueued messages remain for the next outer drain.
    pub fn drain_on_ui_thread(&self) -> usize {
        if self.draining.replace(true) {
            return 0;
        }
        let _guard = QueuedDrainGuard(&self.draining);
        let pending: Vec<T> = match self.queue.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(_) => return 0,
        };
        let count = pending.len();
        for item in &pending {
            let subscribers = self.subscribers.borrow().clone();
            for (id, callback) in subscribers {
                let connected = self
                    .subscribers
                    .borrow()
                    .iter()
                    .any(|(entry, _)| *entry == id);
                if connected {
                    callback(item);
                }
            }
        }
        count
    }

    /// Returns the number of live UI-thread subscribers.
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.subscribers.borrow().len()
    }
}

struct QueuedDrainGuard<'a>(&'a Cell<bool>);

impl Drop for QueuedDrainGuard<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// Identifier of an object tracked inside a [`ValidityGraph`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValidityId(u64);

impl ValidityId {
    /// Raw monotonic object id.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Error returned when accessing an invalidated or missing cross-boundary object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValidityError {
    /// Object was disposed directly or via parent cascade invalidation.
    #[error("Cross-boundary object {0:?} has been invalidated.")]
    Disposed(ValidityId),
}

/// Thread-safe handle allowing non-UI threads to schedule object destruction on the main thread.
#[derive(Debug, Clone)]
pub struct CrossThreadDestroyHandle {
    queue: Arc<Mutex<Vec<ValidityId>>>,
}

impl CrossThreadDestroyHandle {
    /// Queues `id` to be invalidated on the owning UI thread without causing cross-thread UAF.
    pub fn enqueue_destroy(&self, id: ValidityId) {
        if let Ok(mut pending) = self.queue.lock() {
            pending.push(id);
        }
    }
}

#[derive(Debug, Clone)]
struct ValidityNode {
    owned: bool,
    valid: bool,
    children: Vec<ValidityId>,
}

/// Dual-bit (`owned`, `valid`) parent-child validity graph cascading disposal down descendants and
/// marshaling cross-thread destruction safely back onto the UI thread.
#[derive(Debug, Default)]
pub struct ValidityGraph {
    nodes: HashMap<ValidityId, ValidityNode>,
    next_id: u64,
    deferred_destroys: Arc<Mutex<Vec<ValidityId>>>,
}

impl ValidityGraph {
    /// Creates an empty cross-boundary ownership and validity tracker.
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            next_id: 1,
            deferred_destroys: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Registers an owned object optionally parented under `parent`.
    pub fn create_owned(&mut self, parent: Option<ValidityId>) -> ValidityId {
        self.create_node(parent, true)
    }

    /// Registers a borrowed (externally owned) object optionally parented under `parent`.
    pub fn create_borrowed(&mut self, parent: Option<ValidityId>) -> ValidityId {
        self.create_node(parent, false)
    }

    fn create_node(&mut self, parent: Option<ValidityId>, owned: bool) -> ValidityId {
        let id = ValidityId(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
        let parent_valid = parent.is_none_or(|p| self.nodes.get(&p).is_some_and(|n| n.valid));
        self.nodes.insert(
            id,
            ValidityNode {
                owned,
                valid: parent_valid,
                children: Vec::new(),
            },
        );
        if let Some(p) = parent
            && let Some(pnode) = self.nodes.get_mut(&p)
        {
            pnode.children.push(id);
        }
        id
    }

    /// Returns whether `id` holds ownership (`hasOwnership` bit).
    #[must_use]
    pub fn has_ownership(&self, id: ValidityId) -> bool {
        self.nodes.get(&id).is_some_and(|n| n.owned)
    }

    /// Verifies that `id` is still valid, returning [`ValidityError::Disposed`] otherwise.
    ///
    /// # Errors
    /// Returns [`ValidityError::Disposed`] if `id` does not exist or has been invalidated.
    pub fn check_valid(&self, id: ValidityId) -> Result<(), ValidityError> {
        if self.nodes.get(&id).is_some_and(|n| n.valid) {
            Ok(())
        } else {
            Err(ValidityError::Disposed(id))
        }
    }

    /// Invalidates `id` and recursively cascades invalidation to all descendants.
    pub fn invalidate(&mut self, id: ValidityId) {
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            if let Some(node) = self.nodes.get_mut(&current)
                && node.valid
            {
                node.valid = false;
                stack.extend(node.children.iter().copied());
            }
        }
    }

    /// Returns a `Send + Sync` handle for worker threads to queue deferred main-thread disposal.
    #[must_use]
    pub fn cross_thread_destroy_handle(&self) -> CrossThreadDestroyHandle {
        CrossThreadDestroyHandle {
            queue: Arc::clone(&self.deferred_destroys),
        }
    }

    /// Drains and invalidates all objects queued from worker threads, returning how many were drained.
    pub fn drain_deferred_destroys(&mut self) -> usize {
        let items: Vec<ValidityId> = match self.deferred_destroys.lock() {
            Ok(mut q) => std::mem::take(&mut *q),
            Err(_) => return 0,
        };
        let count = items.len();
        for id in items {
            self.invalidate(id);
        }
        count
    }
}
