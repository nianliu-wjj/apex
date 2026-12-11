//! Bounded off-UI-thread image decoder with cooperative cancellation and non-blocking polling.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::animated::{AnimatedBitmap, decode_animated};
use crate::decode::DecodeError;

/// Monotonic identifier assigned to an off-thread decode submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DecodeRequestId(u64);

impl DecodeRequestId {
    /// Returns the raw monotonic request number.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Cooperative cancellation handle for a queued or running image decode request.
#[derive(Debug, Clone)]
pub struct DecodeTicket {
    cancelled: Arc<AtomicBool>,
}

impl DecodeTicket {
    /// Cancels the request so a late decode does not consume UI delivery slots.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    /// Returns whether cancellation has been requested.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

/// Completed off-thread decode payload ready to be consumed on the UI thread.
#[derive(Debug)]
pub struct DecodedAsset {
    id: DecodeRequestId,
    result: Result<AnimatedBitmap, DecodeError>,
}

impl DecodedAsset {
    /// Request identifier returned by [`AsyncImageDecoder::submit`].
    #[must_use]
    pub const fn id(&self) -> DecodeRequestId {
        self.id
    }

    /// Consumes the asset and returns the decode outcome.
    ///
    /// # Errors
    /// Propagates any [`DecodeError`] encountered during background decoding.
    pub fn into_result(self) -> Result<AnimatedBitmap, DecodeError> {
        self.result
    }
}

struct Job {
    id: DecodeRequestId,
    bytes: Vec<u8>,
    cancelled: Arc<AtomicBool>,
}

/// Bounded worker-thread image decoder keeping PNG/JPEG/WebP/GIF/ICO parsing off the UI thread.
pub struct AsyncImageDecoder {
    next_id: AtomicU64,
    job_tx: Option<SyncSender<Job>>,
    done_rx: Option<Mutex<Receiver<DecodedAsset>>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl AsyncImageDecoder {
    /// Starts a single dedicated decode worker backed by bounded input/output queues of `capacity`.
    ///
    /// # Errors
    /// Returns [`DecodeError::DecoderBusy`] if `capacity == 0` or the worker thread cannot spawn.
    pub fn new(capacity: usize) -> Result<Self, DecodeError> {
        if capacity == 0 {
            return Err(DecodeError::DecoderBusy);
        }
        let (job_tx, job_rx) = mpsc::sync_channel::<Job>(capacity);
        let (done_tx, done_rx) = mpsc::sync_channel::<DecodedAsset>(capacity);
        let worker = thread::Builder::new()
            .name(String::from("apex-image-decoder"))
            .spawn(move || {
                // 持续从有界队列取图解码，遇取消请求直接跳过，避免浪费 CPU。
                while let Ok(job) = job_rx.recv() {
                    if job.cancelled.load(Ordering::Acquire) {
                        continue;
                    }
                    let result = decode_animated(&job.bytes);
                    if job.cancelled.load(Ordering::Acquire) {
                        continue;
                    }
                    if done_tx.send(DecodedAsset { id: job.id, result }).is_err() {
                        break;
                    }
                }
            })
            .map_err(|_| DecodeError::DecoderBusy)?;
        Ok(Self {
            next_id: AtomicU64::new(1),
            job_tx: Some(job_tx),
            done_rx: Some(Mutex::new(done_rx)),
            worker: Some(worker),
        })
    }

    /// Enqueues encoded image bytes for background decoding without blocking the UI thread.
    ///
    /// # Errors
    /// Returns [`DecodeError::DecoderBusy`] if the bounded work queue is full or closed.
    pub fn submit(&self, bytes: Vec<u8>) -> Result<(DecodeRequestId, DecodeTicket), DecodeError> {
        let Some(tx) = &self.job_tx else {
            return Err(DecodeError::DecoderBusy);
        };
        let id = DecodeRequestId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let cancelled = Arc::new(AtomicBool::new(false));
        let job = Job {
            id,
            bytes,
            cancelled: Arc::clone(&cancelled),
        };
        match tx.try_send(job) {
            Ok(()) => Ok((id, DecodeTicket { cancelled })),
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                Err(DecodeError::DecoderBusy)
            }
        }
    }

    /// Drains all completed decode results available right now without blocking.
    #[must_use]
    pub fn poll_ready(&self) -> Vec<DecodedAsset> {
        let mut ready = Vec::new();
        if let Some(receiver) = &self.done_rx
            && let Ok(rx) = receiver.lock()
        {
            while let Ok(item) = rx.try_recv() {
                ready.push(item);
            }
        }
        ready
    }
}

impl Drop for AsyncImageDecoder {
    fn drop(&mut self) {
        // 先关闭发送端通知后台线程退出，再等待其安全收尾。
        self.job_tx.take();
        // Closing the receiver unblocks a worker waiting to publish into a full queue.
        self.done_rx.take();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
#[path = "loader_tests.rs"]
mod tests;
