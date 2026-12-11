//! Dynamic multi-window runtime (`run_multi_dynamic` / `MultiWindowControl`) enabling runtime
//! opening and closing of OS windows on a shared event loop (`docs/IMPLEMENTATION.md` §5.7).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use accesskit_winit::Adapter;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::desktop::{DesktopApp, DesktopError};
use crate::dispatcher::{DispatchError, Dispatcher, Message};
use crate::event::normalize;
use crate::{Event, Window, WindowOptions};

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
    next_id: Arc<AtomicU64>,
    accessibility: bool,
}

impl MultiWindowControl {
    pub(crate) fn new(dispatcher: Dispatcher, start_id: u64) -> Self {
        Self {
            dispatcher,
            next_id: Arc::new(AtomicU64::new(start_id.max(1))),
            accessibility: false,
        }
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
    /// Returns [`DispatchError`] if the event loop queue is full or closed.
    pub fn open(&self, options: WindowOptions) -> Result<u64, DispatchError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.open_with_id(id, options)?;
        Ok(id)
    }

    /// Requests opening a new native window with explicit logical `id`.
    ///
    /// # Errors
    /// Returns [`DispatchError`] if the event loop queue is full or closed.
    pub fn open_with_id(&self, id: u64, options: WindowOptions) -> Result<(), DispatchError> {
        let options = if self.accessibility {
            options.with_accessibility()
        } else {
            options
        };
        self.dispatcher
            .send_window_command(WindowCommand::Open { id, options })
    }

    /// Requests closing the native window identified by logical `id`.
    ///
    /// # Errors
    /// Returns [`DispatchError`] if the event loop queue is full or closed.
    pub fn close(&self, id: u64) -> Result<(), DispatchError> {
        self.dispatcher
            .send_window_command(WindowCommand::Close(id))
    }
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
    /// Allocates the next monotonic non-zero logical window identifier.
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
}

impl<A: DesktopApp, F: FnMut(u64, &WindowOptions, MultiWindowControl) -> A> MultiHandler<A, F> {
    fn open_slot(&mut self, event_loop: &ActiveEventLoop, logical_id: u64, options: WindowOptions) {
        if self.logical_map.contains_key(&logical_id) || event_loop.exiting() {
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
                        self.error = Some(DesktopError::Callback(err));
                        event_loop.exit();
                    }
                }
            }
            Err(err) => {
                self.error = Some(DesktopError::Window(err));
                event_loop.exit();
            }
        }
    }

    fn close_slot(&mut self, event_loop: &ActiveEventLoop, native_id: WindowId) {
        if let Some(slot) = self.slots.remove(&native_id) {
            self.logical_map.remove(&slot.logical_id);
            #[cfg(feature = "logging")]
            apex_log::info!(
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
            return;
        }
        let closing = matches!(event, Event::CloseRequested);
        let Some(slot) = self.slots.get_mut(&native_id) else {
            return;
        };
        if let Err(err) = slot.app.event(&slot.window, event) {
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
            return;
        }
        match event {
            Message::Task(task, _permit) => task(),
            Message::Close(_permit) => {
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
            return;
        }
        let control = self.request_due_redraw(Instant::now());
        event_loop.set_control_flow(control);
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
/// The factory runs once after native creation for each newly opened logical ID. Duplicate live
/// IDs are ignored. An empty initial list returns immediately without creating an event loop.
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
    let max_initial = initial.iter().map(|(id, _)| *id).max().unwrap_or(0);
    let control = MultiWindowControl::new(dispatcher.clone(), max_initial.saturating_add(1));
    let mut handler = MultiHandler {
        initial,
        factory,
        dispatcher,
        control,
        slots: HashMap::new(),
        logical_map: HashMap::new(),
        error: None,
    };
    let result = event_loop.run_app(&mut handler);
    if let Some(error) = handler.error {
        return Err(error);
    }
    result.map_err(DesktopError::EventLoop)
}

#[cfg(all(test, target_os = "windows"))]
#[path = "multi_window_tests.rs"]
pub(crate) mod tests;
