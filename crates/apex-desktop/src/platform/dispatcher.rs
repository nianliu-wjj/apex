use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, ThreadId};

use thiserror::Error;
use winit::event_loop::EventLoopProxy;

const MAX_PENDING: usize = 256;

/// An error dispatching UI work or allocating a dynamic window identifier.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DispatchError {
    /// The event loop has closed and cannot process tasks.
    #[error("The desktop event loop is closed.")]
    Closed,
    /// The bounded UI task queue is full.
    #[error("The desktop dispatch queue is full.")]
    Full,
    /// No larger nonzero automatic logical window identifier can be allocated.
    #[error("Automatic logical window IDs are exhausted.")]
    WindowIdExhausted,
    /// A dynamic open request refers to a pending or live logical window identifier.
    #[error("Logical window ID {0} is already pending or live.")]
    WindowIdInUse(
        /// The identifier already reserved by an accepted open or an initial window.
        u64,
    ),
}

/// A cloneable handle for posting work to the window's UI thread.
#[derive(Clone, Debug)]
pub struct Dispatcher {
    proxy: EventLoopProxy<Message>,
    pending: Arc<AtomicUsize>,
    ui_thread: ThreadId,
}

impl Dispatcher {
    pub(crate) fn new(proxy: EventLoopProxy<Message>) -> Self {
        Self {
            proxy,
            pending: Arc::default(),
            ui_thread: thread::current().id(),
        }
    }

    pub(crate) fn proxy(&self) -> EventLoopProxy<Message> {
        self.proxy.clone()
    }

    /// Reports whether the caller is on the owning UI thread.
    #[must_use]
    pub fn is_main_thread(&self) -> bool {
        thread::current().id() == self.ui_thread
    }

    /// Queues a task and wakes the UI loop.
    /// # Errors
    /// Returns an error when the queue is full or the event loop has closed.
    pub fn post(&self, task: impl FnOnce() + Send + 'static) -> Result<(), DispatchError> {
        let permit = Permit::acquire(&self.pending)?;
        self.proxy
            .send_event(Message::Task(Box::new(task), permit))
            .map_err(|_| DispatchError::Closed)
    }

    /// Executes `task` immediately when already on the UI thread, or posts it to the UI event
    /// loop otherwise.
    /// # Errors
    /// Returns [`DispatchError`] if invoked off-thread while the queue is full or closed.
    pub fn on_main(&self, task: impl FnOnce() + Send + 'static) -> Result<(), DispatchError> {
        if self.is_main_thread() {
            task();
            Ok(())
        } else {
            self.post(task)
        }
    }

    /// Queues a graceful close through the same event path as a native close request.
    /// # Errors
    /// Returns an error when the queue is full or the event loop has closed.
    pub fn request_close(&self) -> Result<(), DispatchError> {
        let permit = Permit::acquire(&self.pending)?;
        self.proxy
            .send_event(Message::Close(permit))
            .map_err(|_| DispatchError::Closed)
    }

    /// 注入一次应用级「重新打开」（reopen）事件，供 macOS AppKit 桥接或测试使用。
    ///
    /// # Errors
    /// 当任务队列已满或事件循环已关闭时返回 [`DispatchError`]。
    pub fn request_reopen(&self) -> Result<(), DispatchError> {
        let permit = Permit::acquire(&self.pending)?;
        self.proxy
            .send_event(Message::Reopen(permit))
            .map_err(|_| DispatchError::Closed)
    }
    /// Sends a dynamic multi-window open/close command to the event loop.
    ///
    /// # Errors
    /// Returns [`DispatchError`] if the queue is full or the event loop has exited.
    pub(crate) fn send_window_command(
        &self,
        command: crate::platform::multi_window::WindowCommand,
    ) -> Result<(), DispatchError> {
        let permit = Permit::acquire(&self.pending)?;
        self.proxy
            .send_event(Message::Window(command, permit))
            .map_err(|_| DispatchError::Closed)
    }
}

pub(crate) enum Message {
    Task(Box<dyn FnOnce() + Send>, Permit),
    Close(Permit),
    Window(crate::platform::multi_window::WindowCommand, Permit),
    Accessibility(accesskit_winit::Event),
    /// 应用级重新打开通知（由平台委托或宿主主动注入）。
    Reopen(Permit),
}

impl From<accesskit_winit::Event> for Message {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Accessibility(event)
    }
}

pub(crate) struct Permit(Arc<AtomicUsize>);

impl Permit {
    fn acquire(pending: &Arc<AtomicUsize>) -> Result<Self, DispatchError> {
        pending
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                (count < MAX_PENDING).then_some(count + 1)
            })
            .map_err(|_| DispatchError::Full)?;
        Ok(Self(Arc::clone(pending)))
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
#[path = "dispatcher_tests.rs"]
mod tests;
