//! Owner-bound structured task scopes with cancellation, generation guards, bounded queues,
//! and cross-thread `apex-log` `trace_id` propagation.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;

use apex::reactive::Owner;
use thiserror::Error;

/// Errors raised when submitting or draining scoped background work.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum TaskError {
    /// Queue capacity must be at least 1.
    #[error("task scope bounded queue capacity must be greater than zero")]
    ZeroCapacity,
    /// Scope was already cancelled or disposed.
    #[error("task scope is cancelled")]
    Cancelled,
    /// Result queue reached capacity and rejected the submission.
    #[error("task scope result queue is full")]
    QueueFull,
    /// Background thread could not be spawned.
    #[error("could not spawn worker thread")]
    SpawnFailed,
}

/// Cooperative cancellation token shared between UI owner and worker tasks.
#[derive(Debug, Clone)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    /// Returns true once cancellation has been requested.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    /// Requests cooperative cancellation for all holders of this token.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

/// Completed task result delivered back to the UI thread with its generation tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskOutcome<T> {
    task_id: u64,
    generation: u64,
    label: String,
    value: T,
}

impl<T> TaskOutcome<T> {
    /// Monotonic task identifier.
    #[must_use]
    pub const fn task_id(&self) -> u64 {
        self.task_id
    }

    /// Scope generation captured when the task was spawned.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Diagnostic task label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Consumes the outcome and returns the inner payload.
    #[must_use]
    pub fn into_value(self) -> T {
        self.value
    }

    /// Borrows the inner payload.
    #[must_use]
    pub const fn value(&self) -> &T {
        &self.value
    }
}

/// Owner-bound async/worker task scope enforcing bounded delivery queues, generation staleness
/// filtering, and automatic cancellation on `Owner::dispose()` or drop.
pub struct TaskScope<T: Send + 'static> {
    cancelled: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    next_task_id: AtomicU64,
    tx: SyncSender<TaskOutcome<T>>,
    rx: Mutex<Receiver<TaskOutcome<T>>>,
    dropped_results: Arc<AtomicU64>,
    stale_discarded: AtomicU64,
}

impl<T: Send + 'static> TaskScope<T> {
    /// Creates a bounded `TaskScope` attached to `owner`; disposing `owner` automatically cancels all tasks.
    ///
    /// # Errors
    /// Returns [`TaskError::ZeroCapacity`] if `queue_capacity == 0`.
    pub fn new(owner: &Owner, queue_capacity: usize) -> Result<Self, TaskError> {
        if queue_capacity == 0 {
            return Err(TaskError::ZeroCapacity);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_on_dispose = Arc::clone(&cancelled);
        owner.on_cleanup(move || {
            cancel_on_dispose.store(true, Ordering::Release);
        });
        let (tx, rx) = mpsc::sync_channel(queue_capacity);
        Ok(Self {
            cancelled,
            generation: Arc::new(AtomicU64::new(1)),
            next_task_id: AtomicU64::new(1),
            tx,
            rx: Mutex::new(rx),
            dropped_results: Arc::new(AtomicU64::new(0)),
            stale_discarded: AtomicU64::new(0),
        })
    }

    /// Advances the active generation so any previously in-flight older tasks are discarded upon arrival.
    pub fn bump_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Returns the active generation number.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Returns a cloneable cooperative [`CancelToken`] tied to this scope.
    #[must_use]
    pub fn cancel_token(&self) -> CancelToken {
        CancelToken {
            cancelled: Arc::clone(&self.cancelled),
        }
    }

    /// Cancels all running and future tasks in this scope.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    /// Spawns a background worker task tagged with the current generation and active `trace_id`.
    ///
    /// # Errors
    /// Returns [`TaskError::Cancelled`] or [`TaskError::SpawnFailed`].
    pub fn spawn_io<F>(&self, label: impl Into<String>, work: F) -> Result<u64, TaskError>
    where
        F: FnOnce(CancelToken) -> Option<T> + Send + 'static,
    {
        if self.cancelled.load(Ordering::Acquire) {
            return Err(TaskError::Cancelled);
        }
        let task_id = self.next_task_id.fetch_add(1, Ordering::Relaxed);
        let gen_at_spawn = self.generation.load(Ordering::Acquire);
        let label_owned = label.into();
        let token = self.cancel_token();
        let tx = self.tx.clone();
        let dropped = Arc::clone(&self.dropped_results);
        let scope_cancelled = Arc::clone(&self.cancelled);

        #[cfg(feature = "logging")]
        let parent_trace = apex::log::current_trace_id();

        thread::Builder::new()
            .name(format!("apex-task-{task_id}"))
            .spawn(move || {
                #[cfg(feature = "logging")]
                let _span = apex::log::span!(
                    apex::log::Level::Debug,
                    "apex.task",
                    trace_id = parent_trace
                )
                .enter();

                if token.is_cancelled() {
                    return;
                }
                if let Some(value) = work(token) {
                    if scope_cancelled.load(Ordering::Acquire) {
                        return;
                    }
                    let outcome = TaskOutcome {
                        task_id,
                        generation: gen_at_spawn,
                        label: label_owned,
                        value,
                    };
                    if let Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) =
                        tx.try_send(outcome)
                    {
                        dropped.fetch_add(1, Ordering::Relaxed);
                    }
                }
            })
            .map_err(|_| TaskError::SpawnFailed)?;
        Ok(task_id)
    }

    /// Drains up to `max_items` completed outcomes on the UI thread, discarding any stale-generation
    /// or post-cancel completions automatically.
    #[must_use]
    pub fn drain_ready(&self, max_items: usize) -> Vec<TaskOutcome<T>> {
        if self.cancelled.load(Ordering::Acquire) {
            return Vec::new();
        }
        let current_gen = self.generation.load(Ordering::Acquire);
        let mut ready = Vec::new();
        let Ok(rx) = self.rx.lock() else {
            return ready;
        };
        for _ in 0..max_items {
            match rx.try_recv() {
                Ok(outcome) => {
                    if outcome.generation == current_gen {
                        ready.push(outcome);
                    } else {
                        self.stale_discarded.fetch_add(1, Ordering::Relaxed);
                        #[cfg(feature = "logging")]
                        apex::log::debug!(
                            target: "apex.task",
                            task_id = outcome.task_id,
                            expected_gen = current_gen,
                            actual_gen = outcome.generation,
                            "discarded stale task outcome"
                        );
                    }
                }
                Err(_) => break,
            }
        }
        ready
    }

    /// Count of results dropped because the bounded queue was saturated.
    #[must_use]
    pub fn dropped_count(&self) -> u64 {
        self.dropped_results.load(Ordering::Relaxed)
    }

    /// Count of completed tasks discarded due to superseded generation.
    #[must_use]
    pub fn stale_discarded_count(&self) -> u64 {
        self.stale_discarded.load(Ordering::Relaxed)
    }
}

impl<T: Send + 'static> Drop for TaskScope<T> {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

#[cfg(test)]
#[path = "task_scope_tests.rs"]
mod tests;
