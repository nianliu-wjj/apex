//! Floem 响应式扩展原语（见 `docs/COVERAGE-LEDGERS.md` §2）：
//! - [`DerivedRwSignal`]：可读写双向派生信号（读取映射 + 写回源信号）；
//! - [`FutureSignal`]：异步单值 Future 驱动信号（支持无阻塞轮询与后台线程结果回灌）；
//! - [`StreamSignal`]：异步多值流信号（保留最新值与完成状态）；
//! - [`ReactiveContext`]：组件树类型化上下文（`provide_context` / `use_context` + 子作用域继承/遮蔽）。

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::task::{Context, Poll, Waker};

use crate::reactive::reactive::{Reactive, Signal};

// =============================================================================
// 1. DerivedRwSignal（双向可读写派生信号）
// =============================================================================

type ReadFn<S, T> = Rc<dyn Fn(&S) -> T>;
type WriteFn<S, T> = Rc<dyn Fn(&mut S, T)>;

/// 可读写派生信号：读取时从源信号 `S` 投影出 `T`；写入时把 `T` 反向折叠回源信号 `S`。
pub struct DerivedRwSignal<S: 'static, T: 'static> {
    source: Signal<S>,
    read: ReadFn<S, T>,
    write: WriteFn<S, T>,
}

impl<S: 'static, T: 'static> Clone for DerivedRwSignal<S, T> {
    fn clone(&self) -> Self {
        Self {
            source: self.source.clone(),
            read: Rc::clone(&self.read),
            write: Rc::clone(&self.write),
        }
    }
}

impl<S: Clone + PartialEq + 'static, T: 'static> DerivedRwSignal<S, T> {
    /// 构造双向派生信号。
    #[must_use]
    pub fn new(
        source: Signal<S>,
        read: impl Fn(&S) -> T + 'static,
        write: impl Fn(&mut S, T) + 'static,
    ) -> Self {
        Self {
            source,
            read: Rc::new(read),
            write: Rc::new(write),
        }
    }

    /// 响应式读取派生值（自动建立对源信号的依赖追踪）。
    #[must_use]
    pub fn get(&self) -> T {
        let s = self.source.get();
        (self.read)(&s)
    }

    /// 写入派生值并回写至源信号，触发所有下游观察者失效。
    pub fn set(&self, value: T) {
        let mut current = self.source.get();
        (self.write)(&mut current, value);
        self.source.set(current);
    }

    /// 原地更新派生值。
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        let mut val = self.get();
        f(&mut val);
        self.set(val);
    }
}

// =============================================================================
// 2. FutureSignal（异步单值信号）
// =============================================================================

/// 异步 `Future` 状态枚举。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FutureState<T> {
    /// 尚未就绪。
    Pending,
    /// 已解析出最终结果。
    Ready(T),
}

/// 由 `Future` 或后台线程驱动的单值响应式信号。
pub struct FutureSignal<T: Clone + PartialEq + 'static> {
    state: Signal<FutureState<T>>,
    rx: Receiver<T>,
    pending_future: Option<Pin<Box<dyn Future<Output = T>>>>,
}

impl<T: Clone + PartialEq + 'static> FutureSignal<T> {
    /// 包装一个本地 `Future`（每次 `poll()` 无阻塞推进一次）。
    #[must_use]
    pub fn from_future<F>(graph: &Reactive, fut: F) -> Self
    where
        F: Future<Output = T> + 'static,
    {
        let (_tx, rx) = mpsc::sync_channel(1);
        Self {
            state: graph.signal(FutureState::Pending),
            rx,
            pending_future: Some(Box::pin(fut)),
        }
    }

    /// 创建一个由后台工作线程完成的信号对 `(FutureSignal, Sender)`。
    #[must_use]
    pub fn from_channel(graph: &Reactive) -> (Self, Sender<T>) {
        let (tx, rx) = mpsc::channel();
        let sig = Self {
            state: graph.signal(FutureState::Pending),
            rx,
            pending_future: None,
        };
        (sig, tx)
    }

    /// 读取当前异步状态（建立响应式依赖）。
    #[must_use]
    pub fn get(&self) -> FutureState<T> {
        self.state.get()
    }

    /// 底层只读状态信号句柄。
    #[must_use]
    pub fn signal(&self) -> Signal<FutureState<T>> {
        self.state.clone()
    }

    /// 尝试推进内部 Future 或排空工作线程通道；返回是否刚变为 `Ready`。
    pub fn poll(&mut self) -> bool {
        if let Some(fut) = self.pending_future.as_mut() {
            let mut cx = Context::from_waker(Waker::noop());
            if let Poll::Ready(val) = fut.as_mut().poll(&mut cx) {
                self.pending_future = None;
                self.state.set(FutureState::Ready(val));
                return true;
            }
        }
        if let Ok(val) = self.rx.try_recv() {
            self.state.set(FutureState::Ready(val));
            return true;
        }
        false
    }
}

// =============================================================================
// 3. StreamSignal（异步流式多值信号）
// =============================================================================

/// 流式多值响应式信号：持续接收后台推送项并在通道关闭时置 `closed == true`。
pub struct StreamSignal<T: Clone + PartialEq + 'static> {
    latest: Signal<Option<T>>,
    closed: Signal<bool>,
    rx: Receiver<T>,
    received_count: u64,
}

impl<T: Clone + PartialEq + 'static> StreamSignal<T> {
    /// 创建有界 `(StreamSignal, SyncSender)` 背压流通道（推荐用于持续事件流，避免生产快于消费时无界膨胀）。
    #[must_use]
    pub fn bounded(graph: &Reactive, capacity: usize) -> (Self, std::sync::mpsc::SyncSender<T>) {
        let (tx, rx) = mpsc::sync_channel(capacity.max(1));
        let stream = Self {
            latest: graph.signal(None),
            closed: graph.signal(false),
            rx,
            received_count: 0,
        };
        (stream, tx)
    }

    /// 创建 `(StreamSignal, Sender)` 流通道。
    #[must_use]
    pub fn new(graph: &Reactive) -> (Self, Sender<T>) {
        let (tx, rx) = mpsc::channel();
        let stream = Self {
            latest: graph.signal(None),
            closed: graph.signal(false),
            rx,
            received_count: 0,
        };
        (stream, tx)
    }

    /// 排空通道中所有已到达数据并更新信号，返回本次消费条数。
    pub fn drain(&mut self) -> usize {
        let mut count = 0usize;
        let mut last_val = None;
        loop {
            match self.rx.try_recv() {
                Ok(v) => {
                    last_val = Some(v);
                    count += 1;
                    self.received_count = self.received_count.saturating_add(1);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.closed.set(true);
                    break;
                }
            }
        }
        if let Some(v) = last_val {
            self.latest.set(Some(v));
        }
        count
    }

    /// 读取最新流值。
    #[must_use]
    pub fn get(&self) -> Option<T> {
        self.latest.get()
    }

    /// 发送端是否已关闭。
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed.get()
    }

    /// 累计已消费条数。
    #[must_use]
    pub const fn received_count(&self) -> u64 {
        self.received_count
    }
}

// =============================================================================
// 4. ReactiveContext（类型化组件上下文树，provide_context / use_context）
// =============================================================================

/// 支持父子作用域继承与局部遮蔽的类型化响应式上下文树（对齐 Floem `provide_context`/`use_context`）。
#[derive(Debug, Default, Clone)]
pub struct ReactiveContext {
    parent: Option<Rc<Self>>,
    values: HashMap<TypeId, Rc<dyn Any>>,
}

impl ReactiveContext {
    /// 创建根上下文。
    #[must_use]
    pub fn root() -> Self {
        Self::default()
    }

    /// 创建继承自 `parent` 的子上下文（子级 `provide` 不会污染父级）。
    #[must_use]
    pub fn child(parent: Rc<Self>) -> Self {
        Self {
            parent: Some(parent),
            values: HashMap::new(),
        }
    }

    /// 在当前作用域注入一个类型化上下文值。
    pub fn provide<T: 'static>(&mut self, value: T) {
        self.values.insert(TypeId::of::<T>(), Rc::new(value));
    }

    /// 沿当前作用域向祖先查找最近注入的类型 `T` 上下文值。
    #[must_use]
    pub fn use_context<T: Clone + 'static>(&self) -> Option<T> {
        if let Some(val) = self.values.get(&TypeId::of::<T>())
            && let Some(typed) = val.downcast_ref::<T>()
        {
            return Some(typed.clone());
        }
        self.parent.as_ref()?.use_context::<T>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_rw_future_stream_and_context_work_end_to_end() {
        let graph = Reactive::default();
        let src = graph.signal((10i32, String::from("apex")));
        let num = DerivedRwSignal::new(src.clone(), |s| s.0, |s, v| s.0 = v);
        assert_eq!(num.get(), 10);
        num.set(42);
        assert_eq!(src.get().0, 42);
        num.update(|v| *v += 8);
        assert_eq!(num.get(), 50);

        let mut fut_sig = FutureSignal::from_future(&graph, async { 99u32 });
        assert_eq!(fut_sig.get(), FutureState::Pending);
        assert!(fut_sig.poll());
        assert_eq!(fut_sig.get(), FutureState::Ready(99));

        let (mut stream, tx) = StreamSignal::<&'static str>::new(&graph);
        assert!(tx.send("a").is_ok());
        assert!(tx.send("b").is_ok());
        drop(tx);
        assert_eq!(stream.drain(), 2);
        assert_eq!(stream.get(), Some("b"));
        assert!(stream.is_closed());

        let mut root = ReactiveContext::root();
        root.provide(String::from("en-US"));
        let root = Rc::new(root);
        let mut child = ReactiveContext::child(Rc::clone(&root));
        assert_eq!(child.use_context::<String>().as_deref(), Some("en-US"));
        child.provide(String::from("zh-CN"));
        assert_eq!(child.use_context::<String>().as_deref(), Some("zh-CN"));
        assert_eq!(root.use_context::<String>().as_deref(), Some("en-US"));
    }
}
