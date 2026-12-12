//! UI-local scoped external actions and FIFO channel delivery for one retained view.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SendError, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::{FrameRequester, Owner, Reactive, Signal};

#[derive(Default)]
struct WakeState {
    requester: Mutex<Option<FrameRequester>>,
    notified: AtomicBool,
}

type WakeSlot = Arc<WakeState>;
type PollCallback = Box<dyn FnMut(bool) -> Poll>;

#[derive(Default)]
struct Poll {
    active: bool,
    pending: bool,
    delivered: bool,
}

/// Private implementation of the three named external-event features on `ViewHost`.
#[derive(Default)]
pub(crate) struct ExternalEvents {
    wake: WakeSlot,
    callbacks: Vec<PollCallback>,
    cursor: usize,
    pending: bool,
}

fn wake(slot: &WakeSlot) {
    // Enqueue precedes this store. The UI consumes the flag before polling mailboxes,
    // so a send racing that poll remains visible even when the native request coalesces.
    slot.notified.store(true, Ordering::Release);
    let requester = slot
        .requester
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    if let Some(requester) = requester {
        let _ = requester.request_frame();
    }
}

impl ExternalEvents {
    pub(crate) fn bind(&mut self, requester: FrameRequester) {
        *self
            .wake
            .requester
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(requester);
        // Ready synchronizes the host after binding. A producer always enqueues before
        // inspecting this slot, so before-Ready sends are drained without a lost wake.
    }

    pub(crate) fn has_pending(&self) -> bool {
        self.pending || self.wake.notified.load(Ordering::Acquire)
    }

    /// Runs at most one external write before flushing its observers. This prevents
    /// batching from hiding intermediate FIFO values, including repeated equal values.
    pub(crate) fn drain(
        &mut self,
        graph: &Reactive,
        max_callbacks: usize,
        started: Instant,
        time_budget: Duration,
    ) -> usize {
        self.wake.notified.swap(false, Ordering::AcqRel);
        if self.callbacks.is_empty() {
            self.pending = false;
            return 0;
        }
        let mut used = 0;
        loop {
            let remaining = time_budget.saturating_sub(started.elapsed());
            let flushed = graph.flush_with_budget(max_callbacks.saturating_sub(used), remaining);
            used += *flushed.ran();
            if flushed.is_pending() || used >= max_callbacks || started.elapsed() >= time_budget {
                self.pending = false;
                self.callbacks.retain_mut(|callback| {
                    let poll = callback(false);
                    self.pending |= poll.pending;
                    poll.active
                });
                break;
            }
            let mut delivered = false;
            let count = self.callbacks.len();
            let mut visited = 0;
            while visited < count && !self.callbacks.is_empty() {
                let index = self.cursor % self.callbacks.len();
                let poll = self.callbacks[index](true);
                if poll.active {
                    self.cursor = (index + 1) % self.callbacks.len();
                } else {
                    drop(self.callbacks.remove(index));
                    self.cursor = index;
                }
                visited += 1;
                if poll.delivered {
                    used += 1;
                    delivered = true;
                    break;
                }
            }
            if !delivered {
                self.pending = false;
                break;
            }
        }
        if self.pending {
            wake(&self.wake);
        }
        used
    }

    pub(crate) fn create_ext_action<T, F>(
        &mut self,
        owner: &Owner,
        action: F,
    ) -> impl FnOnce(T) -> Result<(), SendError<T>> + Send + 'static + use<T, F>
    where
        T: Send + 'static,
        F: FnOnce(T) + 'static,
    {
        let child = owner.child();
        let alive = Arc::new(AtomicBool::new(true));
        let (sender, receiver) = mpsc::channel();
        let state = Rc::new(RefCell::new(ActionState {
            receiver: Some(receiver),
            action: Some(Box::new(action)),
            pending: None,
        }));
        child.on_cleanup({
            let (alive, state) = (Arc::clone(&alive), Rc::clone(&state));
            move || {
                alive.store(false, Ordering::Release);
                let discarded = {
                    let mut state = state.borrow_mut();
                    (
                        state.receiver.take(),
                        state.action.take(),
                        state.pending.take(),
                    )
                };
                drop(discarded);
            }
        });
        self.callbacks.push(Box::new({
            let alive = Arc::clone(&alive);
            move |deliver| {
                if !alive.load(Ordering::Acquire) {
                    return Poll::default();
                }
                let received = {
                    let mut state = state.borrow_mut();
                    if state.pending.is_some() {
                        Ok(())
                    } else if let Some(receiver) = &state.receiver {
                        match receiver.try_recv() {
                            Ok(value) => {
                                state.pending = Some(value);
                                Ok(())
                            }
                            Err(error) => Err(error),
                        }
                    } else {
                        Err(TryRecvError::Disconnected)
                    }
                };
                match received {
                    Err(TryRecvError::Disconnected) => {
                        child.dispose();
                        Poll::default()
                    }
                    Err(TryRecvError::Empty) => Poll {
                        active: true,
                        ..Poll::default()
                    },
                    Ok(()) if !deliver => Poll {
                        active: true,
                        pending: true,
                        ..Poll::default()
                    },
                    Ok(()) => {
                        let event = {
                            let mut state = state.borrow_mut();
                            state.action.take().zip(state.pending.take())
                        };
                        if let Some((action, value)) = event {
                            action(value);
                        }
                        child.dispose();
                        Poll {
                            delivered: true,
                            ..Poll::default()
                        }
                    }
                }
            }
        }));
        let wake_slot = Arc::clone(&self.wake);
        move |value| {
            if !alive.load(Ordering::Acquire) {
                return Err(SendError(value));
            }
            sender.send(value)?;
            wake(&wake_slot);
            Ok(())
        }
    }

    pub(crate) fn create_signal_from_channel<T: Send + 'static>(
        &mut self,
        graph: &Reactive,
        owner: &Owner,
        receiver: Receiver<T>,
    ) -> io::Result<Signal<Option<T>>> {
        let child = owner.child();
        let signal = graph.signal_owned(&child, None);
        self.attach_channel(child, signal.clone(), receiver)?;
        Ok(signal)
    }

    pub(crate) fn update_signal_from_channel<T: Send + 'static>(
        &mut self,
        owner: &Owner,
        writer: Signal<Option<T>>,
        receiver: Receiver<T>,
    ) -> io::Result<()> {
        self.attach_channel(owner.child(), writer, receiver)
    }

    fn attach_channel<T: Send + 'static>(
        &mut self,
        child: Owner,
        writer: Signal<Option<T>>,
        receiver: Receiver<T>,
    ) -> io::Result<()> {
        let alive = Arc::new(AtomicBool::new(true));
        let (sender, mailbox) = mpsc::channel();
        let state = Rc::new(RefCell::new(ChannelState {
            receiver: Some(mailbox),
            writer: Some(writer),
            pending: None,
        }));
        child.on_cleanup({
            let (alive, state) = (Arc::clone(&alive), Rc::clone(&state));
            move || {
                alive.store(false, Ordering::Release);
                let discarded = {
                    let mut state = state.borrow_mut();
                    (
                        state.receiver.take(),
                        state.writer.take(),
                        state.pending.take(),
                    )
                };
                drop(discarded);
            }
        });
        if !alive.load(Ordering::Acquire) {
            return Ok(());
        }
        thread::Builder::new()
            .name("apex-signal-channel".into())
            .spawn({
                let (alive, wake_slot) = (Arc::clone(&alive), Arc::clone(&self.wake));
                move || {
                    while alive.load(Ordering::Acquire) {
                        let message = match receiver.recv_timeout(Duration::from_millis(25)) {
                            Ok(value) => ChannelMessage::Value(value),
                            Err(RecvTimeoutError::Timeout) => continue,
                            Err(RecvTimeoutError::Disconnected) => ChannelMessage::Closed,
                        };
                        let closed = matches!(message, ChannelMessage::Closed);
                        if !alive.load(Ordering::Acquire) || sender.send(message).is_err() {
                            return;
                        }
                        wake(&wake_slot);
                        if closed {
                            return;
                        }
                    }
                }
            })?;
        self.callbacks.push(Box::new(move |deliver| {
            if !alive.load(Ordering::Acquire) {
                return Poll::default();
            }
            let received = {
                let mut state = state.borrow_mut();
                if state.pending.is_some() {
                    Ok(())
                } else if let Some(receiver) = &state.receiver {
                    match receiver.try_recv() {
                        Ok(value) => {
                            state.pending = Some(value);
                            Ok(())
                        }
                        Err(error) => Err(error),
                    }
                } else {
                    Err(TryRecvError::Disconnected)
                }
            };
            match received {
                Err(TryRecvError::Disconnected) => {
                    child.dispose();
                    Poll::default()
                }
                Err(TryRecvError::Empty) => Poll {
                    active: true,
                    ..Poll::default()
                },
                Ok(()) if !deliver => Poll {
                    active: true,
                    pending: true,
                    ..Poll::default()
                },
                Ok(()) => {
                    let event = {
                        let mut state = state.borrow_mut();
                        state.writer.clone().zip(state.pending.take())
                    };
                    match event {
                        Some((writer, ChannelMessage::Value(value))) => {
                            writer.replace(Some(value));
                            Poll {
                                active: true,
                                delivered: true,
                                ..Poll::default()
                            }
                        }
                        Some((_, ChannelMessage::Closed)) | None => {
                            child.dispose();
                            Poll {
                                delivered: true,
                                ..Poll::default()
                            }
                        }
                    }
                }
            }
        }));
        Ok(())
    }
}

struct ActionState<T> {
    receiver: Option<Receiver<T>>,
    action: Option<Box<dyn FnOnce(T)>>,
    pending: Option<T>,
}

enum ChannelMessage<T> {
    Value(T),
    Closed,
}

struct ChannelState<T> {
    receiver: Option<Receiver<ChannelMessage<T>>>,
    writer: Option<Signal<Option<T>>>,
    pending: Option<ChannelMessage<T>>,
}

#[cfg(test)]
#[path = "ext_event_tests.rs"]
mod tests;
