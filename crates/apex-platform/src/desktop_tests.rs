use super::*;
use crate::{DispatchError, MultiWindowControl, WindowLevel};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use winit::platform::windows::EventLoopBuilderExtWindows;

#[derive(Default)]
struct App {
    ready: usize,
    events: usize,
    close: usize,
    retry: Option<Instant>,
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
        let rect = apex_core::Rect::from_xywh(1.0, 2.0, 3.0, 4.0)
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
        Ok(())
    }
    fn retry_redraw_at(&self) -> Option<Instant> {
        self.retry
    }
}

struct Driver<'a> {
    handler: Handler<'a, App>,
    deadline: Instant,
    timed_out: bool,
    tasks: Arc<AtomicUsize>,
}

impl ApplicationHandler<Message> for Driver<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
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
        self.handler.about_to_wait(event_loop);
        self.handler.app.retry = Some(Instant::now() + Duration::from_millis(50));
        self.handler.about_to_wait(event_loop);
        self.handler.app.retry = Some(Instant::now());
        self.handler.about_to_wait(event_loop);
        assert!(self.handler.retry_requested);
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
        assert!(self.handler.dispatcher.request_close().is_ok());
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
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.deadline));
        }
    }
}

#[test]
#[ignore = "requires a Windows desktop session; creates only a hidden window"]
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
        },
        deadline: Instant::now() + Duration::from_secs(10),
        timed_out: false,
        tasks: Arc::clone(&tasks),
    };
    event_loop.run_app(&mut driver)?;
    assert!(!driver.timed_out, "native loop exceeded its deadline");
    assert!(driver.handler.error.is_none());
    drop(driver);
    assert_eq!(app.ready, 1);
    assert_eq!(app.close, 1);
    assert!(app.events >= 4);
    assert_eq!(tasks.load(Ordering::Relaxed), 1);
    assert_eq!(retained.post(|| {}), Err(DispatchError::Closed));
    assert_eq!(retained.request_close(), Err(DispatchError::Closed));
    let control = MultiWindowControl::new(retained, 1);
    assert_eq!(
        control.open(WindowOptions::new("Closed", 1, 1)),
        Err(DispatchError::Closed)
    );
    assert_eq!(control.close(1), Err(DispatchError::Closed));
    Ok(())
}
