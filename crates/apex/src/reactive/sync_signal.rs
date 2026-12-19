//! 跨线程信号（Floem `SyncSignal` 对标）。
//!
//! Apex 的 [`crate::reactive::Signal`] 是单线程的（`Rc` + `RefCell`），这是响应式图的既定约束：
//! 图不是线程安全的，任何写操作都必须在 UI 线程发生。但后台任务（I/O、解码、索引）
//! 需要把进度送回界面。
//!
//! [`SyncSignal`] 解决这一层：写端是 `Send + Sync` 的 [`SyncUpdater`]，可以在任何线程
//! `set`；值先落在旁路存储，由 UI 线程调用 [`SyncSignal::sync`] 时再写入响应式信号。
//! 这样既保持了图单线程的约束，又提供了跨线程写入的安全通道。
//!
//! 语义要点：
//!
//! - **只保留最新值**：后台连续 `set` 多次，UI 线程只会看到最后一个与初始值不同的值。
//!   对进度条这类「中间态没有意义」的场景这是正确的，也避免了队列无限增长。
//! - **合并通知**：多次 `set` 只触发一次 `sync` 生效，靠版本号去重。
//! - **克隆共享**：写端与读端克隆后指向同一存储。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::reactive::owner::Owner;
use crate::reactive::reactive::{Reactive, Signal};

/// 共享的旁路存储。
struct Shared<T> {
    /// 待消费的最新值；`None` 表示自上次 `sync` 后没有新写入。
    pending: Mutex<Option<T>>,
    /// 每次 `set` 递增；`sync` 用它判断是否需要写回。
    version: AtomicU64,
    /// `sync` 已消费到哪个版本。
    applied: AtomicU64,
}

/// 一个跨线程信号。
pub struct SyncSignal<T: Clone + PartialEq + 'static> {
    signal: Signal<T>,
    shared: Arc<Shared<T>>,
}

/// 写端：可跨线程克隆与传递。
pub struct SyncUpdater<T> {
    shared: Arc<Shared<T>>,
}

impl<T> Clone for SyncUpdater<T> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<T> SyncUpdater<T> {
    /// 写入一个新值。只保留最新值——连续调用会覆盖上一个未消费的值。
    ///
    /// 该方法是 `Send + Sync` 安全的：内部用 `Mutex` 保护待消费槽。
    pub fn set(&self, value: T) {
        if let Ok(mut pending) = self.shared.pending.lock() {
            *pending = Some(value);
        }
        self.shared.version.fetch_add(1, Ordering::Release);
    }

    /// 已写入的总次数（含被覆盖的）。
    #[must_use]
    pub fn version(&self) -> u64 {
        self.shared.version.load(Ordering::Acquire)
    }
}

impl<T: Clone + PartialEq + 'static> SyncSignal<T> {
    /// 创建一个跨线程信号，返回读端与写端。
    ///
    /// 读端绑定到 `owner`，随作用域释放；写端可以跨线程持有。
    #[must_use]
    pub fn new(graph: &Reactive, owner: &Owner, initial: T) -> (Self, SyncUpdater<T>) {
        let signal = graph.signal_owned(owner, initial);
        let shared = Arc::new(Shared {
            pending: Mutex::new(None),
            version: AtomicU64::new(0),
            applied: AtomicU64::new(0),
        });
        (
            Self {
                signal,
                shared: Arc::clone(&shared),
            },
            SyncUpdater { shared },
        )
    }

    /// 当前值（追踪依赖）。
    #[must_use]
    pub fn get(&self) -> T {
        self.signal.get()
    }

    /// 读取当前值并订阅。
    pub fn track(&self) -> T {
        self.signal.get()
    }

    /// 把后台写入应用到响应式信号。**只能在 UI 线程调用。**
    ///
    /// 返回被采纳的新值数量（0 或 1）。没有新写入、或新值与当前值相同时返回 0，
    /// 后者避免无意义的下游重算。
    pub fn sync(&self) -> usize {
        let version = self.shared.version.load(Ordering::Acquire);
        if version == self.shared.applied.load(Ordering::Acquire) {
            return 0;
        }
        // 先取走待消费值，再标记版本：即使写端在两者之间再次 set，下一轮 sync 仍会处理。
        let taken = match self.shared.pending.lock() {
            Ok(mut pending) => pending.take(),
            Err(_) => return 0,
        };
        self.shared.applied.store(version, Ordering::Release);
        let Some(value) = taken else {
            return 0;
        };
        if self.signal.try_get().as_ref() == Some(&value) {
            return 0;
        }
        self.signal.set(value);
        1
    }

    /// 是否存在未应用的后台写入。
    #[must_use]
    pub fn has_pending(&self) -> bool {
        self.shared.version.load(Ordering::Acquire) != self.shared.applied.load(Ordering::Acquire)
    }
}

impl<T: Clone + PartialEq + 'static> Clone for SyncSignal<T> {
    fn clone(&self) -> Self {
        Self {
            signal: self.signal.clone(),
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<T: Clone + PartialEq + std::fmt::Debug + 'static> std::fmt::Debug for SyncSignal<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyncSignal")
            .field("value", &self.signal.try_get())
            .field("version", &self.shared.version.load(Ordering::Acquire))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::thread;

    #[test]
    fn background_write_is_applied_on_sync() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let (signal, updater) = SyncSignal::new(&graph, &owner, 0_u32);
        assert_eq!(signal.get(), 0);
        assert!(!signal.has_pending());

        // 跨线程写入。
        let handle = thread::spawn(move || {
            updater.set(7);
        });
        handle.join().unwrap_or(());

        assert!(signal.has_pending());
        assert_eq!(signal.sync(), 1);
        assert_eq!(signal.get(), 7);
        assert!(!signal.has_pending());

        // 已消费的版本不会重复应用。
        assert_eq!(signal.sync(), 0);
    }

    #[test]
    fn only_the_latest_value_survives_coalescing() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let (signal, updater) = SyncSignal::new(&graph, &owner, 0_u32);
        updater.set(1);
        updater.set(2);
        updater.set(3);
        assert_eq!(signal.sync(), 1, "one apply for three writes");
        assert_eq!(signal.get(), 3, "latest value wins");
    }

    #[test]
    fn writing_the_current_value_does_not_apply() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let (signal, updater) = SyncSignal::new(&graph, &owner, 5_u32);
        updater.set(5);
        assert!(signal.has_pending());
        assert_eq!(signal.sync(), 0, "identical value must not be reapplied");
        assert!(!signal.has_pending());
    }

    #[test]
    fn effects_rerun_only_after_sync() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let (signal, updater) = SyncSignal::new(&graph, &owner, 0_u32);
        let runs = Rc::new(Cell::new(0_u32));
        let counter = Rc::clone(&runs);
        let reader = signal.clone();
        graph.effect(&owner, move || {
            let _ = reader.track();
            counter.set(counter.get() + 1);
        });
        assert_eq!(*graph.flush(16).ran(), 1);

        // 后台写入不直接触发 effect。
        updater.set(9);
        assert_eq!(*graph.flush(16).ran(), 0, "no rerun before sync");
        assert_eq!(runs.get(), 1);

        // UI 线程 sync 后才重跑。
        assert_eq!(signal.sync(), 1);
        assert_eq!(*graph.flush(16).ran(), 1);
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn updater_and_reader_clones_share_state() {
        let graph = Reactive::default();
        let owner = Owner::default();
        let (signal, updater) = SyncSignal::new(&graph, &owner, 0_u32);
        let reader = signal.clone();
        let writer = updater.clone();
        writer.set(4);
        assert!(reader.has_pending());
        assert_eq!(reader.sync(), 1);
        assert_eq!(signal.get(), 4);
    }
}
