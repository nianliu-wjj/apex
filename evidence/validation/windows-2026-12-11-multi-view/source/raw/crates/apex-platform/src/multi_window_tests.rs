use super::*;
use std::cell::Cell;
use std::time::Duration;

#[derive(Default)]
struct App {
    retry: Option<Instant>,
    occluded: bool,
    polls: Cell<usize>,
}

impl DesktopApp for App {
    type Error = std::io::Error;

    fn ready(&mut self, _window: &Window, _dispatcher: &Dispatcher) -> Result<(), Self::Error> {
        Ok(())
    }

    fn event(&mut self, _window: &Window, event: Event) -> Result<(), Self::Error> {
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

// Winit permits one EventLoop per process; share the existing native test's loop.
pub(crate) fn exercise_deadline_requests(
    event_loop: &ActiveEventLoop,
    dispatcher: &Dispatcher,
) -> Result<(), Box<dyn std::error::Error>> {
    let control = MultiWindowControl::new(dispatcher.clone(), 1);
    let mut handler = MultiHandler {
        initial: Vec::new(),
        factory: |_, _: &WindowOptions, _| App::default(),
        dispatcher: dispatcher.clone(),
        control,
        slots: HashMap::new(),
        logical_map: HashMap::new(),
        error: None,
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
            observed.borrow_mut().push((
                id,
                options.title().to_owned(),
                options.vsync(),
                options.accessibility,
            ));
            assert!(!control.accessibility);
            assert!(control.with_accessibility().accessibility);
            App::default()
        },
        dispatcher: dispatcher.clone(),
        control: MultiWindowControl::new(dispatcher.clone(), 3),
        slots: std::mem::take(&mut handler.slots),
        logical_map: std::mem::take(&mut handler.logical_map),
        error: None,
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
    factory_handler.close_slot(event_loop, new_id);
    assert_eq!(factory_handler.slots.len(), 1);
    assert!(!event_loop.exiting());
    // Drop the remaining owned test slot without closing the shared event loop.
    Ok(())
}
