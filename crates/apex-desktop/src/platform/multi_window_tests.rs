use super::*;
use std::cell::Cell;
use std::time::Duration;

#[derive(Default)]
struct App {
    retry: Option<Instant>,
    occluded: bool,
    polls: Cell<usize>,
    lock_probe: Option<MultiWindowControl>,
    _drop_probe: Option<DropProbe>,
}

impl App {
    fn with_control(control: MultiWindowControl) -> Self {
        Self {
            lock_probe: Some(control.clone()),
            _drop_probe: Some(DropProbe(control)),
            ..Self::default()
        }
    }

    fn assert_ids_unlocked(&self) {
        if let Some(control) = &self.lock_probe {
            assert!(control.ids.try_lock().is_ok());
        }
    }
}

struct DropProbe(MultiWindowControl);

impl Drop for DropProbe {
    fn drop(&mut self) {
        assert!(self.0.ids.try_lock().is_ok());
    }
}

impl DesktopApp for App {
    type Error = std::io::Error;

    fn ready(&mut self, _window: &Window, _dispatcher: &Dispatcher) -> Result<(), Self::Error> {
        self.assert_ids_unlocked();
        Ok(())
    }

    fn event(&mut self, _window: &Window, event: Event) -> Result<(), Self::Error> {
        self.assert_ids_unlocked();
        if let Event::Occluded(occluded) = event {
            self.occluded = occluded;
        }
        Ok(())
    }

    fn retry_redraw_at(&self) -> Option<Instant> {
        self.polls.set(self.polls.get() + 1);
        if self.occluded { None } else { self.retry }
    }
}

/// Winit permits one EventLoop per process; share the existing native test's loop.
pub(crate) fn exercise_deadline_requests(
    event_loop: &ActiveEventLoop,
    dispatcher: &Dispatcher,
) -> Result<(), Box<dyn std::error::Error>> {
    let control = MultiWindowControl::with_initial(dispatcher.clone(), [1, 2]);
    let mut handler = MultiHandler {
        initial: Vec::new(),
        factory: |_, _: &WindowOptions, _| App::default(),
        dispatcher: dispatcher.clone(),
        control,
        slots: HashMap::new(),
        logical_map: HashMap::new(),
        error: None,
        termination_notified: false,
    };
    let now = Instant::now();
    let first = now + Duration::from_secs(60);
    let second = first + Duration::from_secs(1);
    let mut ids = Vec::new();
    for (logical_id, at) in [(1, first), (2, second)] {
        let attributes = WindowOptions::new("Hidden deadline test", 40, 40)
            .attributes()
            .with_visible(false);
        let native = event_loop.create_window(attributes)?;
        let id = native.id();
        handler.logical_map.insert(logical_id, id);
        handler.slots.insert(
            id,
            WindowSlot {
                logical_id,
                window: Window(Arc::new(native)),
                accessibility: None,
                retry_requested: false,
                app: App {
                    retry: Some(at),
                    ..App::default()
                },
            },
        );
        ids.push(id);
    }
    handler.new_events(event_loop, StartCause::Poll);
    assert!(handler.slots.values().all(|slot| !slot.retry_requested));
    assert_eq!(
        handler.request_due_redraw(now),
        ControlFlow::WaitUntil(first)
    );
    handler
        .slots
        .get_mut(&ids[0])
        .ok_or("missing first slot")?
        .app
        .retry = Some(now);
    handler.new_events(event_loop, StartCause::Poll);
    assert!(handler.slots[&ids[0]].retry_requested);
    assert!(!handler.slots[&ids[1]].retry_requested);
    let polls = handler.slots[&ids[0]].app.polls.get();
    handler.new_events(event_loop, StartCause::Poll);
    handler.about_to_wait(event_loop);
    assert_eq!(handler.slots[&ids[0]].app.polls.get(), polls);
    assert_eq!(event_loop.control_flow(), ControlFlow::WaitUntil(second));
    handler
        .slots
        .get_mut(&ids[0])
        .ok_or("missing first slot")?
        .app
        .retry = None;
    handler.window_event(event_loop, ids[0], WindowEvent::RedrawRequested);
    assert!(!handler.slots[&ids[0]].retry_requested);
    handler
        .slots
        .get_mut(&ids[1])
        .ok_or("missing second slot")?
        .app
        .retry = None;
    handler.new_events(event_loop, StartCause::Poll);
    assert!(handler.slots.values().all(|slot| !slot.retry_requested));
    assert_eq!(handler.request_due_redraw(now), ControlFlow::Wait);
    handler
        .slots
        .get_mut(&ids[0])
        .ok_or("missing first slot")?
        .app
        .retry = Some(now);
    handler.window_event(event_loop, ids[0], WindowEvent::Occluded(true));
    handler.new_events(event_loop, StartCause::Poll);
    assert!(!handler.slots[&ids[0]].retry_requested);
    handler.window_event(event_loop, ids[0], WindowEvent::Occluded(false));
    handler.new_events(event_loop, StartCause::Poll);
    assert!(handler.slots[&ids[0]].retry_requested);
    handler
        .slots
        .get_mut(&ids[0])
        .ok_or("missing first slot")?
        .app
        .retry = None;
    handler.window_event(event_loop, ids[0], WindowEvent::RedrawRequested);
    assert!(!handler.slots[&ids[0]].retry_requested);
    handler.close_slot(event_loop, ids[0]);
    assert!(!event_loop.exiting());
    assert_eq!(handler.request_due_redraw(now), ControlFlow::Wait);
    assert!(handler.error.is_none());
    // Exercise the actual native factory, not the pure tracker. Keep one existing slot alive
    // so closing the newly created slot cannot exit the process's shared native test loop.
    let received = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let observed = std::rc::Rc::clone(&received);
    let mut factory_handler = MultiHandler {
        initial: Vec::new(),
        factory: move |id, options: &WindowOptions, control: MultiWindowControl| {
            assert!(control.ids.try_lock().is_ok());
            observed.borrow_mut().push((
                id,
                options.title().to_owned(),
                options.vsync(),
                options.accessibility,
            ));
            assert!(!control.accessibility);
            assert!(control.clone().with_accessibility().accessibility);
            App::with_control(control)
        },
        dispatcher: dispatcher.clone(),
        control: MultiWindowControl::with_initial(dispatcher.clone(), [2, 3]),
        slots: std::mem::take(&mut handler.slots),
        logical_map: std::mem::take(&mut handler.logical_map),
        error: None,
        termination_notified: false,
    };
    factory_handler.open_slot(
        event_loop,
        3,
        WindowOptions::new("Factory options", 40, 40)
            .with_vsync(false)
            .with_accessibility(),
    );
    factory_handler.open_slot(
        event_loop,
        3,
        WindowOptions::new("Ignored duplicate", 40, 40),
    );
    assert_eq!(
        &*received.borrow(),
        &[(3, "Factory options".to_owned(), false, true)]
    );
    assert!(factory_handler.error.is_none());
    let new_id = factory_handler.logical_map[&3];
    assert!(factory_handler.slots[&new_id].accessibility.is_some());
    assert_eq!(
        factory_handler
            .control
            .open_with_id(3, WindowOptions::new("Live duplicate", 40, 40)),
        Err(DispatchError::WindowIdInUse(3))
    );
    factory_handler.dispatch(event_loop, new_id, Event::CloseRequested);
    assert_eq!(factory_handler.slots.len(), 1);
    assert!(!event_loop.exiting());
    // The shared single-window harness does not route Message::Window. After a real enqueue,
    // invoke the same receiver body directly, retaining native create/close and callback checks.
    let reopened = WindowOptions::new("Reopened identity", 40, 40);
    factory_handler.control.open_with_id(3, reopened.clone())?;
    factory_handler.open_slot(event_loop, 3, reopened);
    assert_eq!(received.borrow().len(), 2);
    assert_eq!(received.borrow()[1].0, 3);
    let reopened_id = factory_handler.logical_map[&3];
    factory_handler.dispatch(event_loop, reopened_id, Event::CloseRequested);
    assert_eq!(
        factory_handler
            .control
            .open(WindowOptions::new("Next identity", 40, 40)),
        Ok(4)
    );
    factory_handler.open_slot(event_loop, 4, WindowOptions::new("Next identity", 40, 40));
    assert_eq!(
        factory_handler
            .control
            .open_with_id(4, WindowOptions::new("Auto duplicate", 40, 40)),
        Err(DispatchError::WindowIdInUse(4))
    );
    let automatic_id = factory_handler.logical_map[&4];
    factory_handler.dispatch(event_loop, automatic_id, Event::CloseRequested);
    assert_eq!(factory_handler.slots.len(), 1);
    factory_handler.control.shutdown_ids();

    // Use actual native creation at MAX, then close/reopen it while the original slot survives.
    let mut max_handler = MultiHandler {
        initial: Vec::new(),
        factory: |_, _: &WindowOptions, control: MultiWindowControl| {
            assert!(control.ids.try_lock().is_ok());
            App::with_control(control)
        },
        dispatcher: dispatcher.clone(),
        control: MultiWindowControl::with_initial(dispatcher.clone(), [2, u64::MAX]),
        slots: std::mem::take(&mut factory_handler.slots),
        logical_map: std::mem::take(&mut factory_handler.logical_map),
        error: None,
        termination_notified: false,
    };
    max_handler.open_slot(
        event_loop,
        u64::MAX,
        WindowOptions::new("MAX identity", 40, 40),
    );
    assert_eq!(
        max_handler
            .control
            .open(WindowOptions::new("Exhausted auto", 40, 40)),
        Err(DispatchError::WindowIdExhausted)
    );
    assert_eq!(
        max_handler
            .control
            .open_with_id(u64::MAX, WindowOptions::new("MAX duplicate", 40, 40)),
        Err(DispatchError::WindowIdInUse(u64::MAX))
    );
    let native_max = max_handler.logical_map[&u64::MAX];
    max_handler.dispatch(event_loop, native_max, Event::CloseRequested);
    max_handler
        .control
        .open_with_id(u64::MAX, WindowOptions::new("MAX reopened", 40, 40))?;
    max_handler.open_slot(
        event_loop,
        u64::MAX,
        WindowOptions::new("MAX reopened", 40, 40),
    );
    assert_eq!(
        max_handler
            .control
            .open(WindowOptions::new("Still exhausted", 40, 40)),
        Err(DispatchError::WindowIdExhausted)
    );
    let native_max = max_handler.logical_map[&u64::MAX];
    max_handler.dispatch(event_loop, native_max, Event::CloseRequested);
    assert!(max_handler.error.is_none());
    assert_eq!(max_handler.slots.len(), 1);
    assert!(!event_loop.exiting());
    max_handler.control.shutdown_ids();
    assert_eq!(
        max_handler
            .control
            .open_with_id(2, WindowOptions::new("Closed", 40, 40)),
        Err(DispatchError::Closed)
    );
    assert_eq!(max_handler.control.close(2), Err(DispatchError::Closed));
    assert!(
        max_handler
            .control
            .ids
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .reserved
            .is_empty()
    );
    // Drop the remaining owned test slot after shutdown without closing the shared event loop.
    Ok(())
}
