use std::cell::RefCell;
use std::rc::Rc;

use apex_platform::DesktopError;
use apex_text::TextSystem;

use crate::desktop::run_with;
use crate::{
    AppEvent, Backend, Color, Element, ElementState, Event, FrameStats, MouseButton, PhysicalSize,
    Reactive, RenderError, Scene, ScrollDelta, Ui, UiError, WindowOptions,
};

const EFFECT_BUDGET: usize = 4096;

/// Drives a reactive view against a retained scene on the application's UI thread.
/// The build function tracks its reads in `reactive`. Render the same scene each turn.
pub struct ViewHost {
    graph: Reactive,
    owner: apex_reactive::Owner,
    pending: Rc<RefCell<Option<Element>>>,
    mounted: Option<Ui>,
}

impl ViewHost {
    /// Schedules a first view build. Subsequent builds run only when a tracked read changes.
    pub fn new(graph: Reactive, build: impl Fn() -> Element + 'static) -> Self {
        let owner = apex_reactive::Owner::default();
        let pending = Rc::new(RefCell::new(None));
        graph.effect(&owner, {
            let pending = Rc::clone(&pending);
            move || {
                let element = build();
                let previous = pending.replace(Some(element));
                drop(previous);
            }
        });
        Self {
            graph,
            owner,
            pending,
            mounted: None,
        }
    }

    /// Flushes dependent callbacks, reconciles the newest view and updates scene geometry.
    /// # Errors
    /// Returns an error if callbacks exceed the turn budget or the view cannot be laid out or painted.
    pub fn sync(
        &mut self,
        scene: &mut Scene,
        size: PhysicalSize,
        scale: f64,
    ) -> Result<(), UiError> {
        let mut budget = EFFECT_BUDGET;
        loop {
            let flush = self.graph.flush(budget);
            if flush.pending {
                // shortcut: report runaway effects until the native driver has a separate continuation queue.
                return Err(UiError::EffectBudget);
            }
            budget -= flush.ran;
            let view = self.pending.take();
            if view.is_some() && self.mounted.is_none() {
                self.mounted = Some(Ui::with_reactive(
                    scene,
                    TextSystem::new(),
                    self.graph.clone(),
                )?);
            }
            let Some(ui) = &mut self.mounted else { break };
            let changed = view.is_some();
            if let Some(view) = view {
                ui.set_view(scene, view)?;
            }
            if !ui.apply_component_updates(scene)? && !changed {
                break;
            }
        }
        if let Some(ui) = &mut self.mounted {
            ui.sync(scene, size, scale)?;
        }
        Ok(())
    }

    /// Retained UI after the first successful mount.
    #[must_use]
    pub const fn ui(&self) -> Option<&Ui> {
        self.mounted.as_ref()
    }

    /// Mutable input state for embedders and synthetic events.
    pub fn ui_mut(&mut self) -> Option<&mut Ui> {
        self.mounted.as_mut()
    }

    /// Cancels the tracked view build and removes its mounted scene nodes, if any.
    /// # Errors
    /// Returns an error if the managed scene nodes have already been removed externally.
    pub fn unmount(self, scene: &mut Scene) -> Result<(), UiError> {
        self.owner.dispose();
        if let Some(ui) = self.mounted {
            ui.unmount(scene)?;
        }
        Ok(())
    }
}

/// Opens a native window for a reactive view. Pointer activation, resize and DPI changes
/// drive updates; a quiet view does not request frames.
/// # Errors
/// Returns an error if the native window, renderer or view update fails.
pub fn run_view(
    options: WindowOptions,
    backend: Backend,
    background: Color,
    mut host: ViewHost,
) -> Result<FrameStats, DesktopError<RenderError>> {
    let (mut pointer, mut pressed) = (None, None);
    run_with(options, backend, background, move |window, event| {
        match event {
            AppEvent::Ready
            | AppEvent::Window(Event::Resized(_) | Event::ScaleFactorChanged(_)) => {}
            AppEvent::Window(Event::PointerMoved(position)) => {
                pointer = Some(position);
                return Ok(());
            }
            AppEvent::Window(Event::PointerLeft) => {
                pointer = None;
                return Ok(());
            }
            AppEvent::Window(Event::Focused(false)) => {
                pressed = None;
                return Ok(());
            }
            AppEvent::Window(Event::Scroll(delta)) => {
                let delta = match delta {
                    ScrollDelta::Lines(lines) => -lines.y * 36.0,
                    ScrollDelta::Pixels(pixels) => -pixels.y,
                };
                if !host
                    .ui_mut()
                    .zip(pointer)
                    .is_some_and(|(ui, point)| ui.scroll_by(point, delta as f32))
                {
                    return Ok(());
                }
            }
            AppEvent::Window(Event::PointerButton(MouseButton::Left, state)) => {
                let Some(ui) = host.ui() else {
                    return Ok(());
                };
                let hit = pointer.and_then(|point| ui.hit_test(point));
                if state == ElementState::Pressed {
                    pressed = hit;
                    return Ok(());
                }
                if !pressed
                    .take()
                    .is_some_and(|id| hit == Some(id) && ui.activate(id))
                {
                    return Ok(());
                }
            }
            _ => return Ok(()),
        }
        let size = window.window().physical_size();
        let scale = window.window().scale_factor();
        window.update_scene(|scene| host.sync(scene, size, scale))?;
        Ok(())
    })
}
