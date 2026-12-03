use std::cell::RefCell;
use std::rc::Rc;

use apex_platform::DesktopError;
use apex_text::TextSystem;

use crate::desktop::run_with;
use crate::input::NativeInput;
use crate::{
    Accessibility, AccessibilityEvent, AppEvent, Backend, Color, Element, Event, FrameStats,
    Keymap, PhysicalSize, Reactive, RenderError, Scene, Ui, UiError, WindowOptions,
};

const EFFECT_BUDGET: usize = 4096;

/// Drives a reactive view against a retained scene on the application's UI thread.
/// The build function tracks its reads in `reactive`. Render the same scene each turn.
pub struct ViewHost {
    graph: Reactive,
    owner: apex_reactive::Owner,
    pending: Rc<RefCell<Option<Element>>>,
    mounted: Option<Ui>,
    keymap: Keymap,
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
            keymap: Keymap::default(),
        }
    }

    /// Registers the application's window commands and bindings for [`run_view`].
    #[must_use]
    pub fn with_keymap(mut self, keymap: Keymap) -> Self {
        self.keymap = keymap;
        self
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
        #[cfg(feature = "logging")]
        let _frame_span = apex_log::span!(
            apex_log::Level::Debug,
            "apex.frame",
            width = size.width,
            height = size.height,
        )
        .enter();
        let mut budget = EFFECT_BUDGET;
        loop {
            let flush = self.graph.flush(budget);
            if flush.pending {
                #[cfg(feature = "logging")]
                apex_log::warn!(target: "apex.frame", "reactive effect turn budget exhausted");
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
                #[cfg(feature = "logging")]
                let _reconcile = apex_log::span!(apex_log::Level::Debug, "apex.reconcile").enter();
                ui.set_view(scene, view)?;
            }
            if !ui.apply_component_updates(scene)? && !changed {
                {
                    #[cfg(feature = "logging")]
                    let _layout = apex_log::span!(apex_log::Level::Debug, "apex.layout").enter();
                    ui.sync(scene, size, scale)?;
                }
                // A virtual viewport can mount row scopes only after layout.
                if !self.graph.flush(0).pending {
                    break;
                }
            }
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
    let mut input = NativeInput::new(std::mem::take(&mut host.keymap));
    let mut projection = Accessibility::default();
    let mut accessible = false;
    let title = options.title().to_owned();
    run_with(
        options.with_accessibility(),
        backend,
        background,
        move |window, event| {
            let sync = match event {
                AppEvent::Ready
                | AppEvent::Window(Event::Resized(_) | Event::ScaleFactorChanged(_)) => true,
                AppEvent::Frame(now) => host.ui_mut().is_some_and(|ui| input.timeout(ui, now)),
                AppEvent::Window(Event::Accessibility(event)) => match event {
                    AccessibilityEvent::InitialTreeRequested => {
                        projection.reset();
                        accessible = true;
                        true
                    }
                    AccessibilityEvent::AccessibilityDeactivated => {
                        projection.reset();
                        accessible = false;
                        false
                    }
                    AccessibilityEvent::ActionRequested(request) => host
                        .ui_mut()
                        .is_some_and(|ui| projection.perform(ui, request)),
                },
                AppEvent::Window(event) => {
                    let Some(ui) = host.ui_mut() else {
                        return Ok(());
                    };
                    input.handle(ui, event)?
                }
                _ => return Ok(()),
            };
            let scale = window.window().scale_factor();
            if sync {
                let size = window.window().physical_size();
                window.update_scene(|scene| host.sync(scene, size, scale))?;
            }
            if let Some(ui) = host.ui() {
                window.schedule_frame_at(input.deadline(ui));
                if !sync {
                    return Ok(());
                }
                input.refresh_ime(ui, window.window());
                // Cocoa exposes points; UIA and the Unix adapter use physical coordinates.
                let units = if cfg!(target_os = "macos") {
                    1.0
                } else {
                    scale
                };
                if accessible && let Some(update) = projection.update(ui, &title, units) {
                    window.publish_accessibility(update);
                }
            }
            Ok(())
        },
    )
}
