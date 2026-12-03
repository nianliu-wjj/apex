use std::time::{Duration, Instant};

use apex_platform::{DesktopApp, DesktopError, run_window};
use apex_scene::{PaintItem, Scene};

use crate::presenter::{Draw, Presenter};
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
    scene: &'a mut Scene,
    scene_dirty: &'a mut bool,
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

    /// Edits the retained scene, scheduling a draw only if an edit changes it.
    pub fn update_scene<T>(&mut self, apply: impl FnOnce(&mut Scene) -> T) -> T {
        let revision = self.scene.revision();
        let result = apply(self.scene);
        if self.scene.revision() != revision {
            *self.scene_dirty = true;
            self.window.request_redraw();
        }
        result
    }

    /// Borrows the retained scene to edit it and requests a redraw.
    pub fn scene_mut(&mut self) -> &mut Scene {
        *self.scene_dirty = true;
        self.window.request_redraw();
        self.scene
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
    mut callback: impl FnMut(&mut WindowContext<'_>, AppEvent),
) -> Result<FrameStats, DesktopError<RenderError>> {
    run_with(options, backend, background, move |context, event| {
        callback(context, event);
        Ok(())
    })
}

pub(crate) fn run_with(
    options: WindowOptions,
    backend: Backend,
    background: Color,
    callback: impl FnMut(&mut WindowContext<'_>, AppEvent) -> Result<(), RenderError>,
) -> Result<FrameStats, DesktopError<RenderError>> {
    let mut app = App {
        backend,
        background,
        callback,
        graphics: None,
        scene: Scene::default(),
        items: Vec::new(),
        scene_dirty: false,
        occluded: false,
        retry_at: None,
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
    scene: Scene,
    items: Vec<PaintItem>,
    scene_dirty: bool,
    occluded: bool,
    retry_at: Option<Instant>,
    stats: FrameStats,
}

impl<F: FnMut(&mut WindowContext<'_>, AppEvent) -> Result<(), RenderError>> DesktopApp for App<F> {
    type Error = RenderError;

    fn ready(&mut self, window: &Window, dispatcher: &Dispatcher) -> Result<(), Self::Error> {
        let presenter = Presenter::new(window, self.backend)?;
        let mut context = WindowContext {
            window,
            dispatcher,
            background: &mut self.background,
            scene: &mut self.scene,
            scene_dirty: &mut self.scene_dirty,
        };
        (self.callback)(&mut context, AppEvent::Ready)?;
        self.graphics = Some((dispatcher.clone(), presenter));
        Ok(())
    }

    fn retry_redraw_at(&self) -> Option<Instant> {
        self.retry_at
    }

    fn event(&mut self, window: &Window, event: Event) -> Result<(), Self::Error> {
        let Some((dispatcher, presenter)) = &mut self.graphics else {
            return Ok(());
        };
        let mut context = WindowContext {
            window,
            dispatcher,
            background: &mut self.background,
            scene: &mut self.scene,
            scene_dirty: &mut self.scene_dirty,
        };
        match event {
            Event::Redraw => {
                if self.occluded || self.retry_at.is_some_and(|at| Instant::now() < at) {
                    return Ok(());
                }
                self.retry_at = None;
                let started = Instant::now();
                if *context.scene_dirty {
                    context.scene.take_changes();
                    *context.scene_dirty = false;
                    // shortcut: rebuild the CPU list, until scene changes drive per-node updates.
                    self.items = context.scene.paint_items();
                }
                match presenter.draw(window, *context.background, self.backend, &self.items)? {
                    Draw::Presented(backend, gpu) => {
                        self.stats.record(gpu, started.elapsed());
                        (self.callback)(&mut context, AppEvent::Presented(backend, self.stats))?;
                    }
                    Draw::Retry => self.retry_at = Some(Instant::now() + Duration::from_millis(8)),
                    Draw::Idle => {}
                }
            }
            event => {
                if let Event::Occluded(occluded) = event {
                    self.occluded = occluded;
                    self.retry_at = None;
                }
                if matches!(
                    event,
                    Event::Resized(_) | Event::ScaleFactorChanged(_) | Event::Occluded(false)
                ) {
                    window.request_redraw();
                }
                (self.callback)(&mut context, AppEvent::Window(event))?;
            }
        }
        Ok(())
    }
}
