//! Decoupled compositor frame bridge, visibility-fair theme/subtree scheduler, multi-window
//! single-frame orchestrator, present-time property channel, Vue-style KeepAlive/Teleport/Suspense
//! primitives, and isolated IO vs blocking worker pool.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Immutable frame payload recorded on the UI thread and consumed asynchronously by a render thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedFrame {
    frame_id: u64,
    primitive_count: usize,
}

impl RecordedFrame {
    /// Creates a recorded frame submission descriptor.
    #[must_use]
    pub const fn new(frame_id: u64, primitive_count: usize) -> Self {
        Self {
            frame_id,
            primitive_count,
        }
    }

    /// Monotonic frame identifier.
    #[must_use]
    pub const fn frame_id(self) -> u64 {
        self.frame_id
    }

    /// Number of recorded primitives in this frame.
    #[must_use]
    pub const fn primitive_count(self) -> usize {
        self.primitive_count
    }
}

/// Bounded UI-to-compositor frame queue decoupling recording from GPU submission so rendering can
/// pause, throttle, or drop frames without stalling UI input responsiveness.
#[derive(Debug)]
pub struct CompositorBridge {
    capacity: usize,
    queue: Arc<Mutex<VecDeque<RecordedFrame>>>,
    paused: Arc<AtomicBool>,
}

impl CompositorBridge {
    /// Creates a decoupled compositor bridge holding at most `capacity` recorded frames.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            queue: Arc::new(Mutex::new(VecDeque::new())),
            paused: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Records a frame from the UI thread; drops the oldest queued frame if backpressure saturates.
    ///
    /// # Errors
    /// Returns an error if the internal queue mutex is poisoned.
    pub fn record(&self, frame: RecordedFrame) -> Result<(), &'static str> {
        let mut q = self.queue.lock().map_err(|_| "compositor queue poisoned")?;
        if q.len() >= self.capacity {
            q.pop_front();
        }
        q.push_back(frame);
        Ok(())
    }

    /// Pauses or resumes render-thread consumption without blocking UI recording.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    /// Pops the next recorded frame for GPU submission unless rendering is paused.
    #[must_use]
    pub fn consume_next(&self) -> Option<RecordedFrame> {
        if self.paused.load(Ordering::Acquire) {
            return None;
        }
        self.queue.lock().ok()?.pop_front()
    }
}

/// Visible-first subtree refresh scheduler: flushes all visible entries synchronously in the current
/// frame while budgeting hidden subtrees to at most `hidden_budget_per_tick` items (default 8).
#[derive(Debug, Default)]
pub struct VisibilityFairScheduler {
    visible: VecDeque<u64>,
    hidden: VecDeque<u64>,
    hidden_budget_per_tick: usize,
}

impl VisibilityFairScheduler {
    /// Creates a scheduler processing at most `hidden_budget_per_tick` hidden nodes per frame tick.
    #[must_use]
    pub fn new(hidden_budget_per_tick: usize) -> Self {
        Self {
            visible: VecDeque::new(),
            hidden: VecDeque::new(),
            hidden_budget_per_tick: hidden_budget_per_tick.max(1),
        }
    }

    /// Enqueues node `id` into either the immediate visible lane or the budgeted hidden lane.
    pub fn enqueue(&mut self, id: u64, is_visible: bool) {
        if is_visible {
            self.visible.push_back(id);
        } else {
            self.hidden.push_back(id);
        }
    }

    /// Drains every visible node plus up to `hidden_budget_per_tick` hidden nodes for one frame tick.
    #[must_use]
    pub fn drain_tick(&mut self) -> Vec<u64> {
        let mut out = Vec::with_capacity(self.visible.len() + self.hidden_budget_per_tick);
        out.extend(self.visible.drain(..));
        for _ in 0..self.hidden_budget_per_tick {
            let Some(next) = self.hidden.pop_front() else {
                break;
            };
            out.push(next);
        }
        out
    }

    /// Number of hidden items still awaiting future ticks.
    #[must_use]
    pub fn pending_hidden(&self) -> usize {
        self.hidden.len()
    }
}

/// Single-frame multi-window coordinator aggregating dirty windows and earliest wake deadlines.
#[derive(Debug, Default)]
pub struct MultiWindowOrchestrator {
    windows: HashMap<u64, Option<Duration>>,
}

impl MultiWindowOrchestrator {
    /// Creates an empty multi-window frame orchestrator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a managed window identifier.
    pub fn register_window(&mut self, window_id: u64) {
        self.windows.entry(window_id).or_insert(None);
    }

    /// Marks `window_id` dirty with its desired next-frame deadline.
    pub fn mark_dirty(&mut self, window_id: u64, next_delay: Duration) {
        self.windows.insert(window_id, Some(next_delay));
    }

    /// Flushes all dirty windows in deterministic ascending window-id order for the current frame.
    #[must_use]
    pub fn flush_frame(&mut self) -> Vec<u64> {
        let mut dirty: Vec<u64> = self
            .windows
            .iter()
            .filter_map(|(&id, delay)| delay.map(|_| id))
            .collect();
        dirty.sort_unstable();
        dirty
    }

    /// Returns the earliest next-frame deadline across all managed windows.
    #[must_use]
    pub fn earliest_delay(&self) -> Option<Duration> {
        self.windows.values().flatten().copied().min()
    }
}

/// Present-time animation override channel mutating instance opacity/translation directly without
/// triggering CPU scene graph or layout rebuilds.
#[derive(Debug, Default)]
pub struct PresentPropertyChannel {
    opacities: HashMap<u64, f32>,
    translations: HashMap<u64, [f32; 2]>,
    scene_rebuilds: u64,
}

impl PresentPropertyChannel {
    /// Creates an empty present-time override channel.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates node `id` opacity in place during present without marking layout or scene dirty.
    pub fn set_opacity(&mut self, id: u64, opacity: f32) {
        self.opacities.insert(id, opacity.clamp(0.0, 1.0));
    }

    /// Updates node `id` translation `[dx, dy]` in place during present.
    pub fn set_translation(&mut self, id: u64, offset: [f32; 2]) {
        self.translations.insert(id, offset);
    }

    /// Queries present-time opacity override for `id`.
    #[must_use]
    pub fn opacity(&self, id: u64) -> Option<f32> {
        self.opacities.get(&id).copied()
    }

    /// Queries present-time translation override for `id`.
    #[must_use]
    pub fn translation(&self, id: u64) -> Option<[f32; 2]> {
        self.translations.get(&id).copied()
    }

    /// Cumulative CPU scene rebuilds triggered by present-time property updates (always 0).
    #[must_use]
    pub const fn scene_rebuilds(&self) -> u64 {
        self.scene_rebuilds
    }
}

/// Bounded LRU component state cache (`KeepAlive`) preserving inactive view states and firing
/// lifecycle hooks on activation/deactivation.
#[derive(Debug)]
pub struct KeepAliveCache<K, V> {
    capacity: usize,
    entries: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K, V> KeepAliveCache<K, V>
where
    K: Eq + std::hash::Hash + Clone,
{
    /// Creates a KeepAlive cache retaining up to `capacity` inactive instances.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    /// Caches `value` under `key`, evicting the least-recently-used entry if at capacity.
    pub fn insert(&mut self, key: K, value: V) {
        if self.entries.contains_key(&key) {
            self.order.retain(|k| k != &key);
        } else if self.entries.len() >= self.capacity
            && let Some(evicted) = self.order.pop_front()
        {
            self.entries.remove(&evicted);
        }
        self.entries.insert(key.clone(), value);
        self.order.push_back(key);
    }

    /// Retrieves cached state by `key`.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key)
    }

    /// Invokes `on_activated` when a cached view returns to the active tree.
    pub fn activate(&mut self, key: &K, on_activated: impl FnOnce(&mut V)) {
        if let Some(val) = self.entries.get_mut(key) {
            self.order.retain(|k| k != key);
            self.order.push_back(key.clone());
            on_activated(val);
        }
    }

    /// Invokes `on_deactivated` when an active view is parked inside the KeepAlive cache.
    pub fn deactivate(&mut self, key: &K, on_deactivated: impl FnOnce(&mut V)) {
        if let Some(val) = self.entries.get_mut(key) {
            on_deactivated(val);
        }
    }

    /// Explicitly removes a cached entry (e.g. when closing a tab).
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.order.retain(|k| k != key);
        self.entries.remove(key)
    }
}

/// Cross-layer `Teleport` mount registry decoupling logical parent ownership from visual overlay layer.
#[derive(Debug, Default)]
pub struct TeleportRegistry {
    mounts: HashMap<String, (String, i32)>,
}

impl TeleportRegistry {
    /// Creates an empty teleport registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mounts `source_id` into visual container `target_layer` at explicit z-order `z_index`.
    pub fn mount(
        &mut self,
        source_id: impl Into<String>,
        target_layer: impl Into<String>,
        z_index: i32,
    ) {
        self.mounts
            .insert(source_id.into(), (target_layer.into(), z_index));
    }

    /// Unmounts `source_id` from its teleport target.
    pub fn unmount(&mut self, source_id: &str) {
        self.mounts.remove(source_id);
    }

    /// Queries the visual container hosting `source_id`.
    #[must_use]
    pub fn target_of(&self, source_id: &str) -> Option<&str> {
        self.mounts.get(source_id).map(|(t, _)| t.as_str())
    }
}

/// Lifecycle state of a [`SuspenseBoundary`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuspenseState {
    /// All pending async children have resolved.
    Resolved,
    /// At least one async child is in flight; fallback view is active.
    Fallback,
}

/// Asynchronous subtree coordinator displaying fallback content while async dependencies load.
#[derive(Debug, Default)]
pub struct SuspenseBoundary {
    pending: Vec<u64>,
    next_token: u64,
}

impl SuspenseBoundary {
    /// Creates a resolved suspense boundary.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new in-flight async dependency and returns its completion token.
    pub fn begin_async(&mut self) -> u64 {
        self.next_token = self.next_token.wrapping_add(1);
        let token = self.next_token;
        self.pending.push(token);
        token
    }

    /// Marks `token` complete; transitions back to [`SuspenseState::Resolved`] once all complete.
    pub fn complete_async(&mut self, token: u64) {
        self.pending.retain(|&t| t != token);
    }

    /// Current boundary presentation state.
    #[must_use]
    pub fn state(&self) -> SuspenseState {
        if self.pending.is_empty() {
            SuspenseState::Resolved
        } else {
            SuspenseState::Fallback
        }
    }
}

type BoxedJob = Box<dyn FnOnce() + Send + 'static>;

/// Dual-lane background executor isolating fast short-lived IO tasks (bounded worker crew) from
/// arbitrarily long-running subprocess/network jobs (`spawn_blocking` dedicated OS threads).
pub struct BlockingPool {
    io_tx: Option<SyncSender<BoxedJob>>,
    workers: Vec<thread::JoinHandle<()>>,
}

impl BlockingPool {
    /// Starts a panic-isolated IO crew of `io_threads` (clamped `1..=8`) with bounded queuing.
    #[must_use]
    pub fn new(io_threads: usize) -> Self {
        let count = io_threads.clamp(1, 8);
        let (tx, rx) = mpsc::sync_channel::<BoxedJob>(128);
        let shared_rx = Arc::new(Mutex::new(rx));
        let mut workers = Vec::with_capacity(count);
        for idx in 0..count {
            let rx = Arc::clone(&shared_rx);
            if let Ok(handle) =
                thread::Builder::new()
                    .name(format!("apex-io-{idx}"))
                    .spawn(move || {
                        loop {
                            let job = match rx.lock() {
                                Ok(guard) => guard.recv().ok(),
                                Err(_) => None,
                            };
                            let Some(job) = job else {
                                break;
                            };
                            // 捕获任务 panic，防止单个任务异常导致 IO 线程池减员。
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                        }
                    })
            {
                workers.push(handle);
            }
        }
        Self {
            io_tx: Some(tx),
            workers,
        }
    }

    /// Submits a fast non-blocking-forever file/local IO job to the bounded IO worker crew.
    ///
    /// # Errors
    /// Returns an error if the IO queue is saturated or the pool is shutting down.
    pub fn spawn_io<T, F>(&self, job: F) -> Result<Receiver<T>, &'static str>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let tx = self.io_tx.as_ref().ok_or("io pool closed")?;
        let (res_tx, res_rx) = mpsc::sync_channel(1);
        let boxed: BoxedJob = Box::new(move || {
            let out = job();
            let _ = res_tx.send(out);
        });
        match tx.try_send(boxed) {
            Ok(()) => Ok(res_rx),
            Err(TrySendError::Full(_)) => Err("io pool queue full"),
            Err(TrySendError::Disconnected(_)) => Err("io pool disconnected"),
        }
    }

    /// Runs a potentially long-blocking subprocess/git/network job on an isolated dedicated OS
    /// thread so it can never starve fast file saves or workspace reads.
    ///
    /// # Errors
    /// Returns an error if the OS refuses to spawn a thread.
    pub fn spawn_blocking<T, F>(&self, job: F) -> Result<Receiver<T>, &'static str>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let (res_tx, res_rx) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name(String::from("apex-blocking"))
            .spawn(move || {
                if let Ok(out) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)) {
                    let _ = res_tx.send(out);
                }
            })
            .map_err(|_| "failed to spawn blocking thread")?;
        Ok(res_rx)
    }
}

impl Drop for BlockingPool {
    fn drop(&mut self) {
        self.io_tx.take();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}
