use apex_platform::{DesktopApp, DesktopError, run_window};

use crate::presenter::Presenter;
use crate::{Backend, Color, Dispatcher, Event, FrameStats, RenderError, Window, WindowOptions};

/// Window notifications delivered to the application's UI-thread callback.
#[derive(Debug)]
#[non_exhaustive]
pub enum AppEvent {
    /// The window and presenter are ready, before the first draw.
    Ready,
    /// A native input or window event.
    Window(Event),
    /// A frame has been presented with the indicated backend and cumulative counters.
    Presented(Backend, FrameStats),
}

/// Application access to the current desktop window and its state.
pub struct WindowContext<'a> {
    window: &'a Window,
    dispatcher: &'a Dispatcher,
    background: &'a mut Color,
}

impl WindowContext<'_> {
    /// Native window hosting this application.
    #[must_use]
    pub const fn window(&self) -> &Window {
        self.window
    }

    /// Clone this handle to post work from other threads.
    #[must_use]
    pub const fn dispatcher(&self) -> &Dispatcher {
        self.dispatcher
    }

    /// Changes the window background and invalidates the frame only when the color changes.
    pub fn set_background(&mut self, color: Color) {
        if *self.background != color {
            *self.background = color;
            self.window.request_redraw();
        }
    }
}

/// Runs a single desktop window on the main thread and returns its presentation counters on exit.
/// # Errors
/// Returns an error if the event loop, native window or renderer fails.
pub fn run(
    options: WindowOptions,
    backend: Backend,
    background: Color,
    callback: impl FnMut(&mut WindowContext<'_>, AppEvent),
) -> Result<FrameStats, DesktopError<RenderError>> {
    let mut app = App {
        backend,
        background,
        callback,
        graphics: None,
        stats: FrameStats::default(),
    };
    run_window(options, &mut app)?;
    Ok(app.stats)
}

struct App<F> {
    backend: Backend,
    background: Color,
    callback: F,
    graphics: Option<(Dispatcher, Presenter)>,
    stats: FrameStats,
}

impl<F: FnMut(&mut WindowContext<'_>, AppEvent)> DesktopApp for App<F> {
    type Error = RenderError;

    fn ready(&mut self, window: &Window, dispatcher: &Dispatcher) -> Result<(), Self::Error> {
        let presenter = Presenter::new(window, self.backend)?;
        let mut context = WindowContext {
            window,
            dispatcher,
            background: &mut self.background,
        };
        (self.callback)(&mut context, AppEvent::Ready);
        self.graphics = Some((dispatcher.clone(), presenter));
        Ok(())
    }

    fn event(&mut self, window: &Window, event: Event) -> Result<(), Self::Error> {
        let Some((dispatcher, presenter)) = &mut self.graphics else {
            return Ok(());
        };
        let mut context = WindowContext {
            window,
            dispatcher,
            background: &mut self.background,
        };
        match event {
            Event::Redraw => {
                if let Some(backend) = presenter.draw(window, *context.background, self.backend)? {
                    self.stats.record(backend == Backend::Gpu);
                    (self.callback)(&mut context, AppEvent::Presented(backend, self.stats));
                }
            }
            event => {
                if matches!(
                    event,
                    Event::Resized(_) | Event::ScaleFactorChanged(_) | Event::Occluded(false)
                ) {
                    window.request_redraw();
                }
                (self.callback)(&mut context, AppEvent::Window(event));
            }
        }
        Ok(())
    }
}
