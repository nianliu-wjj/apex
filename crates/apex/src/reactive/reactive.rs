use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use thiserror::Error;

use crate::reactive::Owner;
use crate::reactive::graph::{Id, Shared};

/// A single-threaded reactive graph. Reads track dependencies only within this graph.
///
/// ```
/// use std::cell::Cell;
/// use std::rc::Rc;
///
/// use apex::reactive::{Owner, Reactive};
///
/// let graph = Reactive::default();
/// let owner = Owner::default();
/// let count = graph.signal(0);
/// let shown = Rc::new(Cell::new(0));
/// graph.effect(&owner, {
///     let (count, shown) = (count.clone(), Rc::clone(&shown));
///     move || shown.set(count.get())
/// });
/// graph.batch(|| { count.set(1); count.set(2); });
/// assert_eq!(*graph.flush(16).ran(), 1);
/// assert_eq!(shown.get(), 2);
/// ```
#[derive(Clone, Default)]
pub struct Reactive(Rc<Shared>);

/// Result of flushing a bounded number of scheduled effects.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct Flush {
    ran: usize,
    pending: bool,
}

/// Scheduling priority. Higher priorities run first; ties keep enqueue order.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectPriority {
    /// Immediate user input or other interactive work.
    Input,
    /// Ordinary application and view updates.
    #[default]
    Normal,
    /// Deferrable work; run only after input and ordinary effects.
    Idle,
}

/// A lazy computed value could not be evaluated.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReactiveError {
    /// The graph containing this computed value has been dropped.
    #[error("The reactive graph is no longer available.")]
    Closed,
    /// A computed value would have to read its own unfinished result.
    #[error("A cycle was detected while evaluating a computed value.")]
    Cycle,
}

impl Reactive {
    /// Creates a tracked, writable value.
    #[must_use]
    pub fn signal<T>(&self, value: T) -> Signal<T> {
        Signal(Rc::new(Value {
            link: self.link(false),
            value: RefCell::new(Some(Rc::new(value))),
        }))
    }

    /// 创建一个不携带值的变更触发器。
    ///
    /// 触发器适合把「外部世界发生了某事」映射进响应图，由别处持有值。
    /// 读者在 effect 内调用 [`crate::reactive::Trigger::track`] 订阅，写方调用
    /// [`crate::reactive::Trigger::notify`] 使读者失效。
    #[must_use]
    pub fn trigger(&self) -> crate::reactive::Trigger {
        let id = self.0.insert(false, 0, None);
        crate::reactive::Trigger::from_parts(Rc::downgrade(&self.0), id)
    }

    /// Creates a signal whose value and dependency node are disposed with `owner`.
    /// Reads after disposal use `try_get`/`try_with`; `get`/`with` then panic.
    #[must_use]
    pub fn signal_owned<T: 'static>(&self, owner: &Owner, value: T) -> Signal<T> {
        let signal = self.signal(value);
        let cleanup = signal.clone();
        owner.on_cleanup(move || cleanup.dispose());
        signal
    }

    /// Returns whether this graph owns a signal which has not been disposed.
    /// This check does not track a read or invoke a user callback.
    #[must_use]
    pub fn owns_signal<T>(&self, signal: &Signal<T>) -> bool {
        Weak::ptr_eq(&signal.0.link.shared, &Rc::downgrade(&self.0))
            && signal.0.value.borrow().is_some()
    }

    /// Creates a cached value that runs on first read and after its dependencies change.
    #[must_use]
    pub fn computed<T>(&self, read: impl Fn() -> T + 'static) -> Computed<T> {
        self.try_computed(move || Ok(read()))
    }

    /// Creates a cached value whose evaluator may propagate a nested reactive error.
    #[must_use]
    pub fn try_computed<T>(
        &self,
        read: impl Fn() -> Result<T, ReactiveError> + 'static,
    ) -> Computed<T> {
        Computed(Rc::new(Memo {
            link: self.link(true),
            read: Box::new(read),
            value: RefCell::default(),
        }))
    }

    /// Queues an initial effect and subsequent dependency changes until the next flush.
    /// The effect is automatically cancelled when its owner is disposed.
    pub fn effect(&self, owner: &Owner, callback: impl Fn() + 'static) -> Effect {
        self.effect_at(owner, EffectPriority::Normal, callback)
    }

    /// Queues an owned effect with explicit scheduling priority.
    pub fn effect_at(
        &self,
        owner: &Owner,
        priority: EffectPriority,
        callback: impl Fn() + 'static,
    ) -> Effect {
        self.effect_with_depth(owner, priority, 0, callback)
    }

    /// Queues an owned effect with explicit scheduling priority and component-tree `depth`.
    /// Within the same priority tier, shallower parent effects always flush before deeper child
    /// effects, and duplicate invalidations in the same batch coalesce to a single run.
    pub fn effect_with_depth(
        &self,
        owner: &Owner,
        priority: EffectPriority,
        depth: usize,
        callback: impl Fn() + 'static,
    ) -> Effect {
        let effect = Effect {
            shared: Rc::downgrade(&self.0),
            id: self
                .0
                .insert(true, depth, Some((priority, Rc::new(callback)))),
        };
        let cleanup = effect.clone();
        owner.on_cleanup(move || cleanup.cancel());
        effect
    }

    /// Runs related updates together. A flush inside the callback is postponed.
    pub fn batch<T>(&self, apply: impl FnOnce() -> T) -> T {
        let previous = self.0.batching.replace(true);
        let _restore = Restore(&self.0.batching, previous);
        apply()
    }

    /// Runs `apply` with dependency tracking disabled.
    ///
    /// 在 effect 里读取信号通常是为了「响应变化」；但有些读取是为了**记录/上报**
    /// ，不应该让该 effect 因为这次读取而被重新调度。典型场景：把当前值写进日志、
    /// 在 Inspector 里快照状态、在 effect 内部做一次性的条件判断。
    ///
    /// 嵌套的 `untrack` 会叠加；内层退出后外层仍保持抑制，直到最外层退出。
    pub fn untrack<T>(&self, apply: impl FnOnce() -> T) -> T {
        let previous = self.0.untracking.get();
        self.0.untracking.set(previous.saturating_add(1));
        let _restore = Restore(&self.0.untracking, previous);
        apply()
    }

    /// Returns whether queued effects are waiting for the next flush.
    #[must_use]
    pub fn has_pending(&self) -> bool {
        self.0.pending()
    }

    /// Runs up to `budget` queued effects by priority and FIFO order within a priority.
    /// Reentrant calls leave work for the outer flush.
    pub fn flush(&self, budget: usize) -> Flush {
        self.flush_until(budget, |_| true)
    }

    /// Runs queued effects until either `max_callbacks` or `time_budget` is exhausted,
    /// deferring remaining lower-priority work cleanly to a subsequent frame.
    ///
    /// A zero `time_budget` yields immediately without running callbacks so callers can
    /// cooperatively pause when frame time is already spent.
    pub fn flush_with_budget(&self, max_callbacks: usize, time_budget: Duration) -> Flush {
        if time_budget.is_zero() {
            return Flush {
                ran: 0,
                pending: self.0.pending(),
            };
        }
        let started = Instant::now();
        self.flush_until(max_callbacks, |_| started.elapsed() < time_budget)
    }

    /// Runs queued effects in priority and FIFO order while `ran < max_callbacks` and
    /// `should_continue(ran)` returns `true`. Reentrant calls leave work for the outer flush.
    pub fn flush_until(
        &self,
        max_callbacks: usize,
        mut should_continue: impl FnMut(usize) -> bool,
    ) -> Flush {
        let mut ran = 0;
        // 仅在非批处理且非重入刷新时消费队列，避免递归刷新破坏状态一致性。
        if !self.0.batching.get() && !self.0.flushing.replace(true) {
            let _restore = Restore(&self.0.flushing, false);
            while ran < max_callbacks && should_continue(ran) {
                let Some((id, callback)) = self.0.next() else {
                    break;
                };
                let Some(evaluation) = self.0.begin(id) else {
                    continue;
                };
                callback();
                evaluation.finish();
                ran += 1;
            }
        }
        Flush {
            ran,
            pending: self.0.pending(),
        }
    }

    fn link(&self, dirty: bool) -> Link {
        Link {
            shared: Rc::downgrade(&self.0),
            id: self.0.insert(dirty, 0, None),
        }
    }
}

struct Restore<'a, T: Copy>(&'a Cell<T>, T);

impl<T: Copy> Drop for Restore<'_, T> {
    fn drop(&mut self) {
        self.0.set(self.1);
    }
}

struct Link {
    shared: Weak<Shared>,
    id: Id,
}

impl Drop for Link {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.upgrade() {
            shared.remove(self.id);
        }
    }
}

/// A cloneable handle to local application state.
pub struct Signal<T>(Rc<Value<T>>);

struct Value<T> {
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
    /// # Panics
    /// Panics if the signal has been explicitly disposed or its owner has closed.
    #[expect(
        clippy::expect_used,
        reason = "documented panicking convenience API; non-panicking callers use try_with"
    )]
    pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        self.try_with(|value| read(value.expect("The signal has been disposed.")))
    }

    /// Reads `None` after explicit or owner disposal, otherwise tracks this value.
    pub fn try_with<R>(&self, read: impl FnOnce(Option<&T>) -> R) -> R {
        let value = self.snapshot();
        if value.is_some()
            && let Some(shared) = self.0.link.shared.upgrade()
        {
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
    /// # Panics
    /// Panics if the signal has been explicitly disposed or its owner has closed.
    #[expect(
        clippy::expect_used,
        reason = "documented panicking convenience API; non-panicking callers use try_get"
    )]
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
        let Some(current) = self.snapshot() else {
            return;
        };
        if *current == value {
            return;
        }
        self.replace(value);
    }

    /// Edits a copy of the current value without holding a borrow across `apply`.
    pub fn update(&self, apply: impl FnOnce(&mut T)) {
        let Some(current) = self.snapshot() else {
            return;
        };
        let mut value = (*current).clone();
        apply(&mut value);
        self.set(value);
    }
}

/// A cloneable handle to a lazily recomputed, tracked value.
pub struct Computed<T>(Rc<Memo<T>>);

struct Memo<T> {
    link: Link,
    read: Box<dyn Fn() -> Result<T, ReactiveError>>,
    value: RefCell<Option<Result<Rc<T>, ReactiveError>>>,
}

impl<T> Clone for Computed<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T: Clone> Computed<T> {
    /// Reads the cached value, re-evaluating only if invalidated.
    /// # Errors
    /// Returns an error if the graph was released or a dependency cycle is reached.
    pub fn get(&self) -> Result<T, ReactiveError> {
        let link = &self.0.link;
        let shared = link.shared.upgrade().ok_or(ReactiveError::Closed)?;
        let (dirty, evaluating) = shared.status(link.id).ok_or(ReactiveError::Closed)?;
        shared.track(link.id);
        if evaluating {
            return Err(ReactiveError::Cycle);
        }
        if !dirty {
            let cached = self.0.value.borrow().clone();
            if let Some(value) = cached {
                return value.map(|value| (*value).clone());
            }
        }
        let value = {
            let evaluation = shared.begin(link.id).ok_or(ReactiveError::Closed)?;
            let value = (self.0.read)().map(Rc::new);
            evaluation.finish();
            value
        };
        self.0.value.replace(Some(value.clone()));
        value.map(|value| (*value).clone())
    }
}

/// Handle for cancelling an effect before its containing owner is disposed.
#[derive(Clone)]
pub struct Effect {
    shared: Weak<Shared>,
    id: Id,
}

impl Effect {
    /// Disconnects dependencies and removes pending work. This is idempotent.
    pub fn cancel(&self) {
        if let Some(shared) = self.shared.upgrade() {
            shared.remove(self.id);
        }
    }
}

#[cfg(test)]
mod untrack_tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn untrack_prevents_effects_from_subscribing_to_reads() {
        let graph = Reactive::default();
        let tracked = graph.signal(1_i32);
        let untracked = graph.signal(10_i32);
        let runs = Rc::new(Cell::new(0_u32));
        let owner = Owner::default();
        let counter = Rc::clone(&runs);
        let t = tracked.clone();
        let u = untracked.clone();
        let inner = graph.clone();
        graph.effect(&owner, move || {
            let _ = t.get();
            // 这次读取不应建立依赖。
            let _ = inner.untrack(|| u.get());
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);
        assert_eq!(runs.get(), 1);

        // 触发被追踪的信号：effect 重跑。
        tracked.set(2);
        assert_eq!(*graph.flush(16).ran(), 1);
        assert_eq!(runs.get(), 2);

        // 触发未追踪的信号：effect 不重跑。
        untracked.set(20);
        assert_eq!(*graph.flush(16).ran(), 0);
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn nested_untrack_keeps_suppression_until_outermost_exits() {
        let graph = Reactive::default();
        let inner_signal = graph.signal(1_i32);
        let outer_signal = graph.signal(2_i32);
        let runs = Rc::new(Cell::new(0_u32));
        let owner = Owner::default();
        let counter = Rc::clone(&runs);
        let i = inner_signal.clone();
        let o = outer_signal.clone();
        let inner = graph.clone();
        graph.effect(&owner, move || {
            inner.untrack(|| {
                let _ = i.get();
                inner.untrack(|| o.get());
            });
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);

        inner_signal.set(9);
        assert_eq!(*graph.flush(16).ran(), 0);
        outer_signal.set(9);
        assert_eq!(*graph.flush(16).ran(), 0);
        assert_eq!(runs.get(), 1);
    }

    #[test]
    fn untrack_returns_the_closure_value_and_restores_state() {
        let graph = Reactive::default();
        let signal = graph.signal(7_i32);
        let value = graph.untrack(|| signal.get() * 2);
        assert_eq!(value, 14);
        // 退出后追踪恢复正常。
        let runs = Rc::new(Cell::new(0_u32));
        let owner = Owner::default();
        let counter = Rc::clone(&runs);
        let s = signal.clone();
        graph.effect(&owner, move || {
            let _ = s.get();
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);
        signal.set(8);
        assert_eq!(*graph.flush(16).ran(), 1);
        assert_eq!(runs.get(), 2);
    }
}
