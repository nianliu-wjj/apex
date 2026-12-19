//! 变更触发器：只通知「变过」，不持有值。
//!
//! 与 [`crate::reactive::Signal`] 的区别是 `Trigger` 没有负载：它只提供一个可被 effect 追踪的
//! 依赖点，以及 `notify()` 把该依赖点标记为脏。典型用法是把「外部世界里发生了某件事」
//! 映射进响应图，而值由别处持有——例如：
//!
//! ```ignore
//! let changed = graph.trigger();
//! graph.effect(&owner, move || {
//!     changed.track();              // 订阅
//!     let snapshot = store.read();  // 值在 store 里
//! });
//! // 外部事件到达时：
//! changed.notify();
//! ```
//!
//! 与 Floem 的 `Trigger` 语义一致：`notify` 使读者失效；连续多次 `notify` 在 flush
//! 之前合并为一次重跑（响应图按节点去重）。

use std::cell::Cell;
use std::rc::{Rc, Weak};

use crate::reactive::graph::{Id, Shared};

/// 只通知变更、不携带值的响应式节点。
///
/// 克隆共享同一节点：任一克隆 `notify` 都会让全部读者失效。
pub struct Trigger(Rc<TriggerInner>);

struct TriggerInner {
    shared: Weak<Shared>,
    id: Id,
    /// 自创建以来累计的 `notify` 次数，仅用于诊断与测试。
    notifications: Cell<u64>,
}

impl std::fmt::Debug for Trigger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Trigger")
            .field("notifications", &self.0.notifications.get())
            .finish_non_exhaustive()
    }
}

impl Clone for Trigger {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl Trigger {
    /// 由响应图内部构造（调用方应使用 [`crate::reactive::Reactive::trigger`]）。
    pub(crate) fn from_parts(shared: Weak<Shared>, id: Id) -> Self {
        Self(Rc::new(TriggerInner {
            shared,
            id,
            notifications: Cell::new(0),
        }))
    }

    /// 登记「当前计算的读者依赖本触发器」。
    ///
    /// 在 effect 内调用即可订阅；在 effect 外或 `untrack` 作用域内是空操作。
    pub fn track(&self) {
        if let Some(shared) = self.0.shared.upgrade() {
            shared.track(self.0.id);
        }
    }

    /// 通知全部读者：本触发器已变更。
    pub fn notify(&self) {
        self.0
            .notifications
            .set(self.0.notifications.get().saturating_add(1));
        if let Some(shared) = self.0.shared.upgrade() {
            shared.invalidate(self.0.id);
        }
    }

    /// 自创建以来累计的 `notify` 次数。
    #[must_use]
    pub fn notify_count(&self) -> u64 {
        self.0.notifications.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reactive::owner::Owner;
    use crate::reactive::reactive::Reactive;
    use std::cell::Cell;

    #[test]
    fn notify_reruns_effects_that_tracked_it() {
        let graph = Reactive::default();
        let trigger = graph.trigger();
        let runs = Rc::new(Cell::new(0));
        let owner = Owner::default();
        let counter = Rc::clone(&runs);
        let t = trigger.clone();
        graph.effect(&owner, move || {
            t.track();
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);
        assert_eq!(runs.get(), 1);

        trigger.notify();
        assert_eq!(*graph.flush(16).ran(), 1);
        assert_eq!(runs.get(), 2);

        // 多次通知在 flush 前合并为一次重跑。
        trigger.notify();
        trigger.notify();
        assert_eq!(*graph.flush(16).ran(), 1);
        assert_eq!(runs.get(), 3);
        assert_eq!(trigger.notify_count(), 3);
    }

    #[test]
    fn effects_that_do_not_track_are_unaffected() {
        let graph = Reactive::default();
        let trigger = graph.trigger();
        let runs = Rc::new(Cell::new(0));
        let owner = Owner::default();
        let counter = Rc::clone(&runs);
        graph.effect(&owner, move || {
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);
        trigger.notify();
        assert_eq!(*graph.flush(16).ran(), 0);
        assert_eq!(runs.get(), 1);
    }

    #[test]
    fn clones_share_one_node() {
        let graph = Reactive::default();
        let trigger = graph.trigger();
        let cloned = trigger.clone();
        let runs = Rc::new(Cell::new(0));
        let owner = Owner::default();
        let counter = Rc::clone(&runs);
        let t = trigger.clone();
        graph.effect(&owner, move || {
            t.track();
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);
        cloned.notify();
        assert_eq!(*graph.flush(16).ran(), 1);
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn untrack_scope_prevents_subscription() {
        let graph = Reactive::default();
        let trigger = graph.trigger();
        let runs = Rc::new(Cell::new(0));
        let owner = Owner::default();
        let counter = Rc::clone(&runs);
        let inner = graph.clone();
        let t = trigger.clone();
        graph.effect(&owner, move || {
            inner.untrack(|| t.track());
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);
        trigger.notify();
        assert_eq!(*graph.flush(16).ran(), 0);
    }
}
