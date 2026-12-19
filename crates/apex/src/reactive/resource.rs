//! 异步资源状态机（Floem `Resource` 对标）。
//!
//! Floem 的 `Resource` 把「正在加载 / 已就绪 / 失败」表达成一个可被 effect 追踪的值，
//! 支持重新加载与取消。Apex 的响应式图是单线程的，因此这里把**状态机**与**执行**分开：
//!
//! - 状态机（本模块）只维护 `Loading → Ready/Failed` 与代际号，可被追踪；
//! - 执行由宿主负责：在后台线程跑加载函数，再通过 `apex-runtime` 的
//!   `create_signal_from_channel` 把结果送回 UI 线程，最后调用 [`Resource::settle`]。
//!
//! 为什么要代际号：用户连续触发两次加载时，先发起的请求可能后返回。代际号让
//! 旧请求的结果被丢弃，而不是覆盖新状态。

use std::cell::Cell;
use std::rc::Rc;

use crate::reactive::owner::Owner;
use crate::reactive::reactive::{Reactive, Signal};

/// 资源状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceState<T> {
    /// 首次加载或重新加载中。`reloading` 为真时表示已有旧值可继续显示。
    Loading {
        /// 是否是在已有值基础上的重新加载。
        reloading: bool,
    },
    /// 加载成功。
    Ready(T),
    /// 加载失败。
    Failed(String),
}

impl<T> ResourceState<T> {
    /// 已就绪的值（若有）。重新加载期间仍返回旧值，便于界面保持内容。
    #[must_use]
    pub const fn value(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            _ => None,
        }
    }

    /// 失败信息（若有）。
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        match self {
            Self::Failed(message) => Some(message),
            _ => None,
        }
    }

    /// 是否正在加载。
    #[must_use]
    pub const fn is_loading(&self) -> bool {
        matches!(self, Self::Loading { .. })
    }
}

/// 一个异步资源。
///
/// 克隆共享同一状态；代际号也随之共享。
pub struct Resource<T> {
    signal: Signal<ResourceState<T>>,
    /// 当前有效请求的代际号。`settle` 只在代际匹配时写入。
    generation: Rc<Cell<u64>>,
}

impl<T: Clone + PartialEq + 'static> Resource<T> {
    /// 创建一个处于 `Loading { reloading: false }` 的资源。
    #[must_use]
    pub fn new(graph: &Reactive, owner: &Owner) -> Self {
        let signal = graph.signal_owned(owner, ResourceState::Loading { reloading: false });
        Self {
            signal,
            generation: Rc::new(Cell::new(0)),
        }
    }

    /// 直接用已知值创建（同步路径，例如从缓存命中）。
    #[must_use]
    pub fn ready(graph: &Reactive, owner: &Owner, value: T) -> Self {
        let signal = graph.signal_owned(owner, ResourceState::Ready(value));
        Self {
            signal,
            generation: Rc::new(Cell::new(0)),
        }
    }

    /// 当前状态。
    #[must_use]
    pub fn state(&self) -> ResourceState<T> {
        self.signal.get()
    }

    /// 读取状态并追踪依赖（在 effect 内调用）。
    ///
    /// 与 [`Self::state`] 的区别是它明确表达「这是订阅点」；两者当前等价，
    /// 保留区分是为了将来能给 `state` 加 `untrack` 语义而不破坏调用方。
    pub fn track(&self) -> ResourceState<T> {
        self.signal.get()
    }

    /// 开始一次新加载，返回本次请求的代际号。
    ///
    /// 已有值时状态变为 `Loading { reloading: true }`，旧的 `Ready` 值仍在
    /// 缓存里（界面可继续显示，但 `state()` 返回 Loading）。这是有意的：
    /// 「重新加载期间显示旧内容」与「状态是 Loading」两者并不矛盾。
    pub fn reload(&self) -> u64 {
        let next = self.generation.get().wrapping_add(1);
        self.generation.set(next);
        let had_value = matches!(self.signal.try_get(), Some(ResourceState::Ready(_)));
        self.signal.set(ResourceState::Loading {
            reloading: had_value,
        });
        next
    }

    /// 用成功结果结算。只有代际号与当前一致时生效。
    ///
    /// 返回是否被采纳。`false` 通常意味着旧请求晚到，调用方可以忽略。
    pub fn settle(&self, generation: u64, value: T) -> bool {
        if generation != self.generation.get() {
            return false;
        }
        self.signal.set(ResourceState::Ready(value));
        true
    }

    /// 用失败结果结算。只有代际号与当前一致时生效。
    pub fn fail(&self, generation: u64, message: impl Into<String>) -> bool {
        if generation != self.generation.get() {
            return false;
        }
        self.signal.set(ResourceState::Failed(message.into()));
        true
    }

    /// 当前有效请求的代际号。
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation.get()
    }

    /// 底层信号（用于与宿主通道接线）。
    #[must_use]
    pub const fn signal(&self) -> &Signal<ResourceState<T>> {
        &self.signal
    }
}

impl<T> Clone for Resource<T> {
    fn clone(&self) -> Self {
        Self {
            signal: self.signal.clone(),
            generation: Rc::clone(&self.generation),
        }
    }
}

impl<T: std::fmt::Debug + Clone + PartialEq + 'static> std::fmt::Debug for Resource<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Resource")
            .field("generation", &self.generation.get())
            .field("state", &self.signal.try_get())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn new_resource_starts_loading_and_effect_sees_settlement() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let resource = Resource::new(&graph, &owner);
        assert!(resource.state().is_loading());
        assert!(resource.state().value().is_none());

        let seen = Rc::new(Cell::new(0_u32));
        let counter = Rc::clone(&seen);
        let r = resource.clone();
        graph.effect(&owner, move || {
            let _ = r.track();
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);

        let generation = resource.generation();
        assert!(resource.settle(generation, 42));
        assert_eq!(resource.state().value(), Some(&42));
        assert_eq!(*graph.flush(16).ran(), 1, "effect must rerun on settle");
        assert_eq!(seen.get(), 2);
    }

    #[test]
    fn stale_generation_is_rejected() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let resource = Resource::new(&graph, &owner);

        let first = resource.generation();
        // 第二次加载让第一次的请求过期。
        let second = resource.reload();
        assert_ne!(first, second);

        assert!(!resource.settle(first, 1), "stale result must be dropped");
        assert!(resource.state().is_loading());

        assert!(resource.settle(second, 2));
        assert_eq!(resource.state().value(), Some(&2));
    }

    #[test]
    fn reload_marks_reloading_when_a_value_exists() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let resource = Resource::ready(&graph, &owner, 7);
        assert_eq!(resource.state().value(), Some(&7));

        resource.reload();
        assert_eq!(resource.state(), ResourceState::Loading { reloading: true });

        // 首次加载（无旧值）的重新加载标记为 false。
        let fresh = Resource::<i32>::new(&graph, &owner);
        fresh.reload();
        assert_eq!(fresh.state(), ResourceState::Loading { reloading: false });
    }

    #[test]
    fn failure_is_reported_and_can_be_retried() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let resource = Resource::<i32>::new(&graph, &owner);

        let generation = resource.generation();
        assert!(resource.fail(generation, "network down"));
        assert_eq!(resource.state().error(), Some("network down"));
        assert!(resource.state().value().is_none());

        let retry = resource.reload();
        assert!(resource.state().is_loading());
        assert!(resource.settle(retry, 5));
        assert_eq!(resource.state().value(), Some(&5));
        assert!(resource.state().error().is_none());
    }

    #[test]
    fn clones_share_state_and_generation() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let resource = Resource::new(&graph, &owner);
        let clone = resource.clone();
        let generation = clone.reload();
        assert_eq!(resource.generation(), generation);
        assert!(resource.settle(generation, 9));
        assert_eq!(clone.state().value(), Some(&9));
    }
}
