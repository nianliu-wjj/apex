//! Deterministic headless test [`Harness`] combining `HeadlessWindow`, `ViewHost`, and `ManualClock`.

use std::time::{Duration, Instant};

use apex::components::{Element, PointerInput, TextCommand, UiError};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex::runtime::{Clock, FrameStats, HeadlessWindow, ManualClock, ViewHost};
use thiserror::Error;

use crate::query::SceneQuery;

/// Errors surfaced while driving a headless test harness.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum HarnessError {
    /// UI reconciliation or layout failed.
    #[error("UI synchronization failed: {0}")]
    Ui(#[from] UiError),
    /// Software framebuffer rendering failed.
    #[error("software rendering failed: {0}")]
    Render(String),
    /// Harness was queried before mounting a view.
    #[error("UI is not yet mounted")]
    NotMounted,
}

/// Deterministic headless test runner requiring no GPU or display server.
pub struct Harness {
    size: PhysicalSize,
    scale: f64,
    host: ViewHost,
    window: HeadlessWindow,
    clock: ManualClock,
}

impl Harness {
    /// Creates a headless harness, runs the initial sync, and renders the first software frame.
    ///
    /// # Errors
    /// Returns [`HarnessError`] if the initial layout or software render fails.
    pub fn new(
        size: PhysicalSize,
        scale: f64,
        background: Color,
        graph: Reactive,
        build: impl Fn() -> Element + 'static,
    ) -> Result<Self, HarnessError> {
        let mut window = HeadlessWindow::new(size, background);
        window
            .set_scale_factor(scale as f32)
            .map_err(|e| HarnessError::Render(e.to_string()))?;
        let mut harness = Self {
            size,
            scale,
            host: ViewHost::new(graph, build),
            window,
            clock: ManualClock::new(Instant::now()),
        };
        harness.run_frame()?;
        Ok(harness)
    }

    /// Synchronizes reactive updates and renders one software frame if dirty.
    /// Returns `true` when a frame was actually rasterized.
    ///
    /// # Errors
    /// Returns [`HarnessError`] on UI or framebuffer failure.
    pub fn run_frame(&mut self) -> Result<bool, HarnessError> {
        let size = self.size;
        let scale = self.scale;
        let now = self.clock.now();
        let host = &mut self.host;
        self.window
            .update_scene(|scene| host.sync_at(scene, size, scale, now))?;
        self.window
            .render()
            .map_err(|e| HarnessError::Render(e.to_string()))
    }

    /// Simulates a primary mouse click (move -> press -> release) at logical point `p` and runs a frame.
    ///
    /// # Errors
    /// Returns [`HarnessError`] if the follow-up frame fails.
    pub fn click(&mut self, p: Point) -> Result<bool, HarnessError> {
        if let Some(ui) = self.host.ui_mut() {
            ui.pointer_input(PointerInput::Move, Some(p))?;
            ui.pointer_input(PointerInput::Down { extend: false }, Some(p))?;
            ui.pointer_input(PointerInput::Up, Some(p))?;
        }
        self.run_frame()
    }

    /// Simulates a vertical scroll delta at logical point `p` and runs a frame.
    ///
    /// # Errors
    /// Returns [`HarnessError`] if the follow-up frame fails.
    pub fn scroll(&mut self, p: Point, dy: f32) -> Result<bool, HarnessError> {
        if let Some(ui) = self.host.ui_mut() {
            let _ = ui.scroll_by(p, dy);
        }
        self.run_frame()
    }

    /// Sends a [`TextCommand`] to the focused text input and runs a frame.
    ///
    /// # Errors
    /// Returns [`HarnessError`] if the follow-up frame fails.
    pub fn edit_text(&mut self, command: TextCommand) -> Result<bool, HarnessError> {
        if let Some(ui) = self.host.ui_mut() {
            let _ = ui.edit_text(command);
        }
        self.run_frame()
    }

    /// Advances the deterministic [`ManualClock`] by `delta`.
    pub fn advance(&mut self, delta: Duration) {
        let _ = self.clock.advance(delta);
    }

    /// Borrows the deterministic clock.
    #[must_use]
    pub const fn clock(&self) -> &ManualClock {
        &self.clock
    }

    /// Returns the last rendered row-major `0x00RRGGBB` pixel slice.
    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        self.window.pixels()
    }

    /// Returns cumulative frame counters.
    #[must_use]
    pub const fn stats(&self) -> FrameStats {
        self.window.stats()
    }

    /// Returns the configured physical viewport size.
    #[must_use]
    pub const fn size(&self) -> PhysicalSize {
        self.size
    }

    /// Builds a read-only [`SceneQuery`] over the currently mounted UI and scene.
    ///
    /// # Errors
    /// Returns [`HarnessError::NotMounted`] if no UI tree is mounted.
    pub fn query(&self) -> Result<SceneQuery<'_>, HarnessError> {
        let ui = self.host.ui().ok_or(HarnessError::NotMounted)?;
        Ok(SceneQuery::new(ui, self.window.scene()))
    }
}
