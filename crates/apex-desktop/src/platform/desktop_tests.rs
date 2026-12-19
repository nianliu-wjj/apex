use super::*;
use crate::platform::{DispatchError, MultiWindowControl, WindowLevel};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use winit::platform::windows::EventLoopBuilderExtWindows;

#[derive(Default)]
struct App {
    ready: usize,
    events: usize,
    close: usize,
    reopens: usize,
    last_reopen_has_visible: Option<bool>,
    retry: Option<Instant>,
    occluded: bool,
    retry_polls: Cell<usize>,
}

impl DesktopApp for App {
    type Error = std::io::Error;
    fn ready(&mut self, window: &Window, dispatcher: &Dispatcher) -> Result<(), Self::Error> {
        self.ready += 1;
        assert!(dispatcher.is_main_thread());
        assert!(window.physical_size().is_drawable());
        assert!(window.scale_factor() > 0.0);
        assert!(window.window_handle().is_ok());
        assert!(window.display_handle().is_ok());
        window.set_title("Hidden platform test");
        window.set_visible(false);
        window.set_outer_position(20.0, 20.0);
        window.set_inner_size(80.0, 60.0);
        window.set_window_level(WindowLevel::Normal);
        window.set_ime_allowed(false);
        let rect = apex_base::core::Rect::from_xywh(1.0, 2.0, 3.0, 4.0)
            .ok_or_else(|| std::io::Error::other("rect"))?;
        window.set_ime_cursor_area(rect);
        let _supported = window.set_mouse_passthrough(false);
        assert!(!window.monitors().is_empty());
        let _refresh = window.refresh_rate_hz();
        window.pre_present_notify();
        window.request_redraw();
        Ok(())
    }
    fn event(&mut self, _window: &Window, event: Event) -> Result<(), Self::Error> {
        self.events += 1;
        self.close += usize::from(matches!(event, Event::CloseRequested));
        if let Event::Occluded(occluded) = event {
            self.occluded = occluded;
        }
        Ok(())
    }
    fn retry_redraw_at(&self) -> Option<Instant> {
        self.retry_polls.set(self.retry_polls.get() + 1);
        if self.occluded { None } else { self.retry }
    }
    fn reopened(&mut self, has_visible_windows: bool) {
        self.reopens += 1;
        self.last_reopen_has_visible = Some(has_visible_windows);
    }
}

struct Driver<'a> {
    handler: Handler<'a, App>,
    deadline: Instant,
    timed_out: bool,
    tasks: Arc<AtomicUsize>,
    timed_retry: Option<Instant>,
    timer_wakes: usize,
}

impl ApplicationHandler<Message> for Driver<'_> {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.handler.new_events(event_loop, cause);
        if let StartCause::ResumeTimeReached {
            requested_resume, ..
        } = cause
            && self.timed_retry == Some(requested_resume)
        {
            assert!(
                self.handler.retry_requested,
                "request must precede AboutToWait"
            );
            self.timed_retry = None;
            self.timer_wakes += 1;
            self.handler.app.retry = None;
            assert!(self.handler.dispatcher.request_close().is_ok());
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        assert_eq!(
            self.handler.app.retry_polls.get(),
            0,
            "no query before Ready"
        );
        let attributes = self.handler.options.attributes().with_visible(false);
        let native = event_loop.create_window(attributes);
        let Ok(native) = native else {
            self.timed_out = true;
            event_loop.exit();
            return;
        };
        let window = Window(Arc::new(native));
        assert!(
            self.handler
                .app
                .ready(&window, &self.handler.dispatcher)
                .is_ok()
        );
        self.handler.window = Some(window.clone());
        self.handler.resumed(event_loop);
        assert_eq!(self.handler.app.ready, 1);
        self.handler.dispatch(event_loop, Event::Redraw);
        self.handler
            .window_event(event_loop, window.0.id(), WindowEvent::Focused(false));
        self.handler
            .window_event(event_loop, window.0.id(), WindowEvent::Focused(true));
        assert!(self.handler.app.take_accessibility_update().is_none());
        let now = Instant::now();
        let future = now + Duration::from_secs(60);
        self.handler.app.retry = Some(future);
        self.handler.new_events(event_loop, StartCause::Poll);
        assert!(!self.handler.retry_requested);
        assert_eq!(
            self.handler.request_due_redraw(now),
            ControlFlow::WaitUntil(future)
        );
        self.handler.app.retry = None;
        self.handler.new_events(event_loop, StartCause::Poll);
        assert!(!self.handler.retry_requested);
        assert_eq!(self.handler.request_due_redraw(now), ControlFlow::Wait);

        self.handler.app.retry = Some(now);
        self.handler.new_events(event_loop, StartCause::Poll);
        assert!(self.handler.retry_requested);
        let polls = self.handler.app.retry_polls.get();
        self.handler.new_events(event_loop, StartCause::Poll);
        self.handler.about_to_wait(event_loop);
        assert_eq!(
            self.handler.app.retry_polls.get(),
            polls,
            "pending request must coalesce"
        );
        self.handler.app.retry = None;
        self.handler
            .window_event(event_loop, window.0.id(), WindowEvent::RedrawRequested);
        assert!(!self.handler.retry_requested);
        self.handler.new_events(event_loop, StartCause::Poll);
        assert!(!self.handler.retry_requested);

        self.handler.app.retry = Some(now);
        self.handler
            .window_event(event_loop, window.0.id(), WindowEvent::Occluded(true));
        self.handler.new_events(event_loop, StartCause::Poll);
        assert!(!self.handler.retry_requested);
        self.handler
            .window_event(event_loop, window.0.id(), WindowEvent::Occluded(false));
        self.handler.new_events(event_loop, StartCause::Poll);
        assert!(self.handler.retry_requested);
        self.handler.app.retry = None;
        self.handler
            .window_event(event_loop, window.0.id(), WindowEvent::RedrawRequested);
        assert!(!self.handler.retry_requested);
        let result = crate::platform::multi_window::tests::exercise_deadline_requests(
            event_loop,
            &self.handler.dispatcher,
        );
        assert!(result.is_ok(), "{result:?}");
        let dispatcher = self.handler.dispatcher.clone();
        let tasks = Arc::clone(&self.tasks);
        let worker = std::thread::spawn(move || {
            assert!(!dispatcher.is_main_thread());
            dispatcher.post(move || {
                tasks.fetch_add(1, Ordering::Relaxed);
            })
        });
        assert!(matches!(worker.join(), Ok(Ok(()))));
        let control = MultiWindowControl::new(self.handler.dispatcher.clone(), 0);
        assert_eq!(control.open(WindowOptions::new("Ignored", 1, 1)), Ok(1));
        assert!(
            control
                .open_with_id(9, WindowOptions::new("Ignored", 1, 1))
                .is_ok()
        );
        assert!(control.close(9).is_ok());
        assert!(self.handler.dispatcher.request_reopen().is_ok());
        let at = Instant::now() + Duration::from_millis(25);
        self.handler.app.retry = Some(at);
        self.timed_retry = Some(at);
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Message) {
        self.handler.user_event(event_loop, event);
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.handler.window_event(event_loop, id, event);
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if Instant::now() >= self.deadline {
            self.timed_out = true;
            event_loop.exit();
        } else if let Some(at) = self.timed_retry {
            // Isolate the wake hook from the AboutToWait fallback checked above.
            event_loop.set_control_flow(ControlFlow::WaitUntil(at));
        } else {
            self.handler.about_to_wait(event_loop);
            if !matches!(event_loop.control_flow(), ControlFlow::WaitUntil(at) if at < self.deadline)
            {
                event_loop.set_control_flow(ControlFlow::WaitUntil(self.deadline));
            }
        }
    }
}

#[test]
#[ignore = "requires a Windows desktop session; creates only hidden windows"]
fn hidden_native_window_routes_callbacks_dispatch_tasks_and_closes_with_a_deadline()
-> Result<(), Box<dyn std::error::Error>> {
    let mut builder = EventLoop::<Message>::with_user_event();
    builder.with_any_thread(true);
    let event_loop = builder.build()?;
    let dispatcher = Dispatcher::new(event_loop.create_proxy());
    let retained = dispatcher.clone();
    let tasks = Arc::new(AtomicUsize::new(0));
    let mut app = App::default();
    let mut driver = Driver {
        handler: Handler {
            app: &mut app,
            options: WindowOptions::new("Hidden", 80, 60),
            dispatcher,
            accessibility: None,
            window: None,
            retry_requested: false,
            error: None,
            termination_notified: false,
        },
        deadline: Instant::now() + Duration::from_secs(10),
        timed_out: false,
        tasks: Arc::clone(&tasks),
        timed_retry: None,
        timer_wakes: 0,
    };
    event_loop.run_app(&mut driver)?;
    assert!(!driver.timed_out, "native loop exceeded its deadline");
    assert!(driver.handler.error.is_none());
    assert_eq!(driver.timer_wakes, 1);
    drop(driver);
    assert_eq!(app.ready, 1);
    assert_eq!(app.close, 1);
    assert_eq!(app.reopens, 1);
    assert_eq!(app.last_reopen_has_visible, Some(true));
    assert!(app.events >= 4);
    assert_eq!(tasks.load(Ordering::Relaxed), 1);
    assert_eq!(retained.post(|| {}), Err(DispatchError::Closed));
    assert_eq!(retained.request_close(), Err(DispatchError::Closed));
    assert_eq!(retained.request_reopen(), Err(DispatchError::Closed));
    let control = MultiWindowControl::new(retained, 1);
    assert_eq!(
        control.open(WindowOptions::new("Closed", 1, 1)),
        Err(DispatchError::Closed)
    );
    assert_eq!(control.close(1), Err(DispatchError::Closed));
    Ok(())
}
