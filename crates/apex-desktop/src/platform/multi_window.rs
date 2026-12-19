//! Dynamic multi-window runtime (`run_multi_dynamic` / `MultiWindowControl`) enabling runtime
//! opening and closing of OS windows on a shared event loop (`docs/IMPLEMENTATION.md` §5.7).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use accesskit_winit::Adapter;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::platform::desktop::{DesktopApp, DesktopError};
use crate::platform::dispatcher::{DispatchError, Dispatcher, Message};
use crate::platform::event::normalize;
use crate::platform::{Event, Window, WindowOptions};

/// Runtime command sent to a multi-window event loop to open or close a desktop window.
#[derive(Debug, Clone)]
pub enum WindowCommand {
    /// Open a new native window bound to logical `id`.
    Open {
        /// Stable logical window identifier.
        id: u64,
        /// Initial window configuration.
        options: WindowOptions,
    },
    /// Close the native window associated with logical `id`.
    Close(u64),
}

/// Cloneable handle passed to applications running under [`run_multi_dynamic`] for runtime window control.
#[derive(Clone, Debug)]
pub struct MultiWindowControl {
    dispatcher: Dispatcher,
    ids: Arc<Mutex<WindowIds>>,
    accessibility: bool,
}

impl MultiWindowControl {
    pub(crate) fn new(dispatcher: Dispatcher, start_id: u64) -> Self {
        Self {
            dispatcher,
            ids: Arc::new(Mutex::new(WindowIds {
                next: Some(start_id.max(1)),
                reserved: HashSet::new(),
                closed: false,
            })),
            accessibility: false,
        }
    }

    fn with_initial(dispatcher: Dispatcher, initial: impl IntoIterator<Item = u64>) -> Self {
        let control = Self::new(dispatcher, 1);
        *control
            .ids
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = WindowIds::initial(initial);
        control
    }

    fn release_id(&self, id: u64) {
        self.ids
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .reserved
            .remove(&id);
    }

    fn shutdown_ids(&self) {
        self.ids
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .shutdown();
    }

    /// Enables the accessibility bridge for windows subsequently opened through this handle.
    /// Existing windows and other clones retain their configuration.
    #[must_use]
    pub fn with_accessibility(mut self) -> Self {
        self.accessibility = true;
        self
    }

    /// Requests opening a new native window with an automatically allocated logical ID.
    ///
    /// # Errors
    /// Returns [`DispatchError`] if the queue is full/closed or automatic IDs are exhausted.
    /// A failed enqueue reserves no ID and does not advance the automatic counter.
    pub fn open(&self, options: WindowOptions) -> Result<u64, DispatchError> {
        self.queue_open(None, options)
    }

    /// Requests opening a new native window with explicit logical `id`. Zero retains its legacy
    /// explicit-ID meaning; automatic IDs are always nonzero. A closed slot's ID may be reused
    /// once the native slot is removed, while an ID pending creation or still live is reserved.
    /// Unlike the earlier silent duplicate enqueue, a duplicate dynamic request now returns
    /// [`DispatchError::WindowIdInUse`]. Initial duplicate declarations still keep the first.
    ///
    /// # Errors
    /// Returns [`DispatchError`] for a pending/live ID or when the queue is full/closed.
    pub fn open_with_id(&self, id: u64, options: WindowOptions) -> Result<(), DispatchError> {
        self.queue_open(Some(id), options).map(|_| ())
    }

    fn queue_open(&self, id: Option<u64>, options: WindowOptions) -> Result<u64, DispatchError> {
        let options = if self.accessibility {
            options.with_accessibility()
        } else {
            options
        };
        reserve_open(&self.ids, id, |id| {
            self.dispatcher
                .send_window_command(WindowCommand::Open { id, options })
        })
    }

    /// Requests closing the native window identified by logical `id`.
    ///
    /// # Errors
    /// Returns [`DispatchError`] if the event loop queue is full or closed.
    pub fn close(&self, id: u64) -> Result<(), DispatchError> {
        let ids = self.ids.lock().unwrap_or_else(|error| error.into_inner());
        if ids.closed {
            return Err(DispatchError::Closed);
        }
        self.dispatcher
            .send_window_command(WindowCommand::Close(id))
    }
}

// One short transaction serializes automatic/explicit requests across every control clone.
// Reservation lasts through queued creation and the live slot; slot removal releases it.
// Sending only queues a Dispatcher command, and never executes factory/app/user callbacks here.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WindowIds {
    next: Option<u64>,
    reserved: HashSet<u64>,
    closed: bool,
}

impl WindowIds {
    fn initial(initial: impl IntoIterator<Item = u64>) -> Self {
        let reserved: HashSet<_> = initial.into_iter().collect();
        let next = reserved
            .iter()
            .copied()
            .max()
            .map_or(Some(1), |max| max.checked_add(1));
        Self {
            next,
            reserved,
            closed: false,
        }
    }

    fn shutdown(&mut self) {
        self.closed = true;
        self.reserved.clear();
    }
}

fn reserve_open(
    ids: &Mutex<WindowIds>,
    requested: Option<u64>,
    send: impl FnOnce(u64) -> Result<(), DispatchError>,
) -> Result<u64, DispatchError> {
    let mut ids = ids.lock().unwrap_or_else(|error| error.into_inner());
    if ids.closed {
        return Err(DispatchError::Closed);
    }
    let id = match requested {
        Some(id) => id,
        None => ids.next.ok_or(DispatchError::WindowIdExhausted)?,
    };
    if ids.reserved.contains(&id) {
        return Err(DispatchError::WindowIdInUse(id));
    }
    send(id)?;
    ids.reserved.insert(id);
    if ids.next.is_some_and(|next| id >= next) {
        ids.next = id.checked_add(1);
    }
    Ok(id)
}

/// Pure-logic bidirectional registry mapping logical window IDs to native handles and aggregating
/// per-window frame deadlines (deterministically testable without an OS display server).
#[derive(Debug, Default)]
pub struct WindowSlotTracker {
    next_id: u64,
    logical_to_native: HashMap<u64, u64>,
    native_to_logical: HashMap<u64, u64>,
}

impl WindowSlotTracker {
    /// Legacy saturating counter: returns `u64::MAX` repeatedly at exhaustion. This compatible
    /// tracker API is independent of native control's checked, reserved automatic identifiers.
    pub fn allocate_id(&mut self) -> u64 {
        self.next_id = self.next_id.saturating_add(1);
        self.next_id
    }

    /// Records the bidirectional association, replacing any previous match on either side.
    pub fn register(&mut self, logical_id: u64, native_key: u64) {
        self.remove_by_logical(logical_id);
        self.remove_by_native(native_key);
        self.logical_to_native.insert(logical_id, native_key);
        self.native_to_logical.insert(native_key, logical_id);
    }

    /// Removes a window slot by its logical identifier, returning its `native_key`.
    pub fn remove_by_logical(&mut self, logical_id: u64) -> Option<u64> {
        let native = self.logical_to_native.remove(&logical_id)?;
        self.native_to_logical.remove(&native);
        Some(native)
    }

    /// Removes a window slot by its native key, returning its `logical_id`.
    pub fn remove_by_native(&mut self, native_key: u64) -> Option<u64> {
        let logical = self.native_to_logical.remove(&native_key)?;
        self.logical_to_native.remove(&logical);
        Some(logical)
    }

    /// Number of currently open tracked windows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.logical_to_native.len()
    }

    /// Returns true when no tracked windows remain open.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.logical_to_native.is_empty()
    }

    /// Aggregates optional redraw deadlines across all active windows, returning the earliest one.
    #[must_use]
    pub fn earliest_deadline(
        deadlines: impl IntoIterator<Item = Option<Instant>>,
    ) -> Option<Instant> {
        deadlines.into_iter().flatten().min()
    }
}

struct WindowSlot<A: DesktopApp> {
    logical_id: u64,
    window: Window,
    app: A,
    accessibility: Option<Adapter>,
    retry_requested: bool,
}

struct MultiHandler<A: DesktopApp, F: FnMut(u64, &WindowOptions, MultiWindowControl) -> A> {
    initial: Vec<(u64, WindowOptions)>,
    factory: F,
    dispatcher: Dispatcher,
    control: MultiWindowControl,
    slots: HashMap<WindowId, WindowSlot<A>>,
    logical_map: HashMap<u64, WindowId>,
    error: Option<DesktopError<A::Error>>,
    /// 保证 `will_terminate` 在多窗口循环中最多触发一次。
    termination_notified: bool,
}

impl<A: DesktopApp, F: FnMut(u64, &WindowOptions, MultiWindowControl) -> A> MultiHandler<A, F> {
    fn open_slot(&mut self, event_loop: &ActiveEventLoop, logical_id: u64, options: WindowOptions) {
        if event_loop.exiting() {
            self.control.shutdown_ids();
            return;
        }
        if self.logical_map.contains_key(&logical_id) {
            return;
        }
        match event_loop.create_window(options.attributes()) {
            Ok(native) => {
                let native_id = native.id();
                let accessibility = if options.accessibility {
                    let adapter = Adapter::with_event_loop_proxy(
                        event_loop,
                        &native,
                        self.dispatcher.proxy(),
                    );
                    native.set_visible(true);
                    Some(adapter)
                } else {
                    None
                };
                let window = Window(Arc::new(native));
                let mut app = (self.factory)(logical_id, &options, self.control.clone());
                match app.ready(&window, &self.dispatcher) {
                    Ok(()) => {
                        window.request_redraw();
                        self.logical_map.insert(logical_id, native_id);
                        self.slots.insert(
                            native_id,
                            WindowSlot {
                                logical_id,
                                window,
                                app,
                                accessibility,
                                retry_requested: false,
                            },
                        );
                    }
                    Err(err) => {
                        self.control.shutdown_ids();
                        self.error = Some(DesktopError::Callback(err));
                        event_loop.exit();
                    }
                }
            }
            Err(err) => {
                self.control.shutdown_ids();
                self.error = Some(DesktopError::Window(err));
                event_loop.exit();
            }
        }
    }

    fn close_slot(&mut self, event_loop: &ActiveEventLoop, native_id: WindowId) {
        if let Some(slot) = self.slots.remove(&native_id) {
            self.logical_map.remove(&slot.logical_id);
            if self.slots.is_empty() {
                self.control.shutdown_ids();
            } else {
                self.control.release_id(slot.logical_id);
            }
            #[cfg(feature = "logging")]
            apex_base::log::info!(
                target: "apex.platform",
                window_id = slot.logical_id,
                remaining = self.slots.len(),
                "closed multi-window slot"
            );
        }
        if self.slots.is_empty() {
            event_loop.exit();
        }
    }

    fn dispatch(&mut self, event_loop: &ActiveEventLoop, native_id: WindowId, event: Event) {
        if event_loop.exiting() {
            self.control.shutdown_ids();
            return;
        }
        let closing = matches!(event, Event::CloseRequested);
        let Some(slot) = self.slots.get_mut(&native_id) else {
            return;
        };
        if let Err(err) = slot.app.event(&slot.window, event) {
            self.control.shutdown_ids();
            self.error = Some(DesktopError::Callback(err));
            event_loop.exit();
            return;
        }
        if closing {
            self.close_slot(event_loop, native_id);
            return;
        }
        if let Some(adapter) = &mut slot.accessibility
            && let Some(update) = slot.app.take_accessibility_update()
        {
            adapter.update_if_active(|| update);
        }
    }

    fn request_due_redraw(&mut self, now: Instant) -> ControlFlow {
        let mut earliest: Option<Instant> = None;
        for slot in self.slots.values_mut() {
            if !slot.retry_requested
                && let Some(at) = slot.app.retry_redraw_at()
            {
                if at <= now {
                    slot.retry_requested = true;
                    slot.window.request_redraw();
                } else {
                    earliest = Some(earliest.map_or(at, |cur| cur.min(at)));
                }
            }
        }
        earliest.map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
    }
}

impl<A: DesktopApp, F: FnMut(u64, &WindowOptions, MultiWindowControl) -> A>
    ApplicationHandler<Message> for MultiHandler<A, F>
{
    fn new_events(&mut self, event_loop: &ActiveEventLoop, _cause: StartCause) {
        if !event_loop.exiting() {
            self.request_due_redraw(Instant::now());
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let initial = std::mem::take(&mut self.initial);
        for (id, opts) in initial {
            self.open_slot(event_loop, id, opts);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Message) {
        if event_loop.exiting() {
            self.control.shutdown_ids();
            return;
        }
        match event {
            Message::Task(task, _permit) => task(),
            Message::Close(_permit) => {
                self.control.shutdown_ids();
                let all_ids: Vec<WindowId> = self.slots.keys().copied().collect();
                for id in all_ids {
                    self.dispatch(event_loop, id, Event::CloseRequested);
                }
            }
            Message::Window(cmd, _permit) => match cmd {
                WindowCommand::Open { id, options } => self.open_slot(event_loop, id, options),
                WindowCommand::Close(logical_id) => {
                    if let Some(&native_id) = self.logical_map.get(&logical_id) {
                        self.dispatch(event_loop, native_id, Event::CloseRequested);
                    }
                }
            },
            Message::Accessibility(ev) => {
                if self.slots.contains_key(&ev.window_id) {
                    self.dispatch(
                        event_loop,
                        ev.window_id,
                        Event::Accessibility(ev.window_event),
                    );
                }
            }
            Message::Reopen(_permit) => {
                let has_visible_windows = !self.slots.is_empty();
                for slot in self.slots.values_mut() {
                    slot.app.reopened(has_visible_windows);
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(slot) = self.slots.get_mut(&id) else {
            return;
        };
        if let Some(adapter) = &mut slot.accessibility {
            adapter.process_event(&slot.window.0, &event);
        }
        let scale = slot.window.scale_factor();
        if let Some(normalized) = normalize(event, scale) {
            if matches!(normalized, Event::Redraw) {
                slot.retry_requested = false;
            }
            self.dispatch(event_loop, id, normalized);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if event_loop.exiting() {
            self.control.shutdown_ids();
            return;
        }
        let control = self.request_due_redraw(Instant::now());
        event_loop.set_control_flow(control);
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // 每个窗口的 `DesktopApp` 各自收到一次全局终止通知。窗口在此时仍然存活，
        // 因此应用可以读取自身状态完成最后的冲刷。
        if !self.termination_notified {
            self.termination_notified = true;
            for slot in self.slots.values_mut() {
                slot.app.will_terminate();
            }
        }
        self.control.shutdown_ids();
    }
}

/// Runs a dynamic multi-window desktop event loop supporting runtime window creation and closure
/// via [`MultiWindowControl`], exiting automatically when the last window closes.
///
/// # Errors
/// Returns platform errors or the first application callback error.
pub fn run_multi_dynamic<A: DesktopApp>(
    initial: Vec<(u64, WindowOptions)>,
    mut factory: impl FnMut(u64, MultiWindowControl) -> A,
) -> Result<(), DesktopError<A::Error>> {
    run_multi_dynamic_with_options(initial, move |id, _options, control| factory(id, control))
}

/// Runs dynamic windows while forwarding each window's effective configuration to its factory.
/// The factory runs once after native creation for each newly opened logical ID. Duplicate initial
/// IDs keep the first declaration; duplicate dynamic opens return `WindowIdInUse`. An empty initial
/// list returns immediately without creating an event loop.
///
/// # Errors
/// Returns platform errors or the first application callback error. Remaining slots are dropped
/// before returning an error, including failures while initializing a dynamically opened window.
pub fn run_multi_dynamic_with_options<A: DesktopApp>(
    initial: Vec<(u64, WindowOptions)>,
    factory: impl FnMut(u64, &WindowOptions, MultiWindowControl) -> A,
) -> Result<(), DesktopError<A::Error>> {
    if initial.is_empty() {
        return Ok(());
    }
    let event_loop = EventLoop::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let dispatcher = Dispatcher::new(event_loop.create_proxy());
    let control =
        MultiWindowControl::with_initial(dispatcher.clone(), initial.iter().map(|(id, _)| *id));
    let mut handler = MultiHandler {
        initial,
        factory,
        dispatcher,
        control,
        slots: HashMap::new(),
        logical_map: HashMap::new(),
        error: None,
        termination_notified: false,
    };
    let result = event_loop.run_app(&mut handler);
    handler.control.shutdown_ids();
    if let Some(error) = handler.error {
        return Err(error);
    }
    result.map_err(DesktopError::EventLoop)
}

#[cfg(all(test, target_os = "windows"))]
#[path = "multi_window_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "window_ids_tests.rs"]
mod id_tests;
