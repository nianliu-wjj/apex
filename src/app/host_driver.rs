//! Host-driven embedding abstraction validating Mobile (iOS/Android) and Web (WASM/Canvas) portability.

use apex::components::{Element, PointerInput, UiError};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex::runtime::{HeadlessWindow, ViewHost};

/// Target embedding surface category driven externally by a host event loop (`rAF` / `CADisplayLink` / `Choreographer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostSurfaceKind {
    /// Browser WebAssembly `requestAnimationFrame` + WebGPU/Canvas2D host.
    WebCanvas,
    /// iOS `CADisplayLink` + `CAMetalLayer` host.
    IosMetal,
    /// Android `Choreographer` + `ANativeWindow` host.
    AndroidSurface,
    /// Headless embedded software host.
    EmbeddedSoftware,
}

/// Normalized host-injected lifecycle or input event decoupled from desktop `winit`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HostEvent {
    /// Host resized the backing surface or updated scale factor.
    Resize {
        /// Backing physical extent.
        size: PhysicalSize,
        /// Logical-to-physical scale factor.
        scale: f64,
    },
    /// Host injected a pointer or touch primary tap.
    Tap(Point),
    /// Host injected a scroll delta.
    Scroll {
        /// Logical origin.
        origin: Point,
        /// Vertical scroll delta in logical pixels.
        dy: f32,
    },
    /// Host visibility/background lifecycle notification.
    Suspend,
    /// Host resumed foreground rendering.
    Resume,
}

/// Result of one externally driven host tick (`CADisplayLink` / `requestAnimationFrame`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostTickResult {
    rendered: bool,
    suspended: bool,
    frame_count: u64,
}

impl HostTickResult {
    /// True if a new frame was rasterized during this tick (false when idle or suspended).
    #[must_use]
    pub const fn rendered(self) -> bool {
        self.rendered
    }

    /// True if rendering is currently paused because the host is backgrounded.
    #[must_use]
    pub const fn is_suspended(self) -> bool {
        self.suspended
    }

    /// Total frames rendered since creation.
    #[must_use]
    pub const fn frame_count(self) -> u64 {
        self.frame_count
    }
}

/// Externally driven embedder host proving Apex can run without owning the OS event loop
/// (mobile `CADisplayLink`/`Choreographer` and Web `requestAnimationFrame` model).
pub struct HostDriver {
    kind: HostSurfaceKind,
    size: PhysicalSize,
    scale: f64,
    suspended: bool,
    host: ViewHost,
    window: HeadlessWindow,
}

impl HostDriver {
    /// Creates an externally driven Apex surface for `kind`.
    #[must_use]
    pub fn new(
        kind: HostSurfaceKind,
        size: PhysicalSize,
        scale: f64,
        background: Color,
        graph: Reactive,
        build: impl Fn() -> Element + 'static,
    ) -> Self {
        let mut window = HeadlessWindow::new(size, background);
        let _ = window.set_scale_factor(scale as f32);
        Self {
            kind,
            size,
            scale,
            suspended: false,
            host: ViewHost::new(graph, build),
            window,
        }
    }

    /// Target host surface kind.
    #[must_use]
    pub const fn surface_kind(&self) -> HostSurfaceKind {
        self.kind
    }

    /// Delivers a host-originated event without requiring a desktop event loop.
    ///
    /// # Errors
    /// Returns [`UiError`] if input routing fails.
    pub fn push_event(&mut self, event: HostEvent) -> Result<(), UiError> {
        match event {
            HostEvent::Resize { size, scale } => {
                self.size = size;
                self.scale = scale;
                self.window.resize(size);
                let _ = self.window.set_scale_factor(scale as f32);
            }
            HostEvent::Tap(p) => {
                if let Some(ui) = self.host.ui_mut() {
                    ui.pointer_input(PointerInput::Move, Some(p))?;
                    ui.pointer_input(PointerInput::Down { extend: false }, Some(p))?;
                    ui.pointer_input(PointerInput::Up, Some(p))?;
                }
            }
            HostEvent::Scroll { origin, dy } => {
                if let Some(ui) = self.host.ui_mut() {
                    let _ = ui.scroll_by(origin, dy);
                }
            }
            HostEvent::Suspend => self.suspended = true,
            HostEvent::Resume => self.suspended = false,
        }
        Ok(())
    }

    /// Executes one host-driven vsync tick; renders zero frames while suspended or idle.
    ///
    /// # Errors
    /// Returns [`UiError`] if reactive sync fails.
    pub fn tick(&mut self) -> Result<HostTickResult, UiError> {
        if self.suspended {
            return Ok(HostTickResult {
                rendered: false,
                suspended: true,
                frame_count: self.window.stats().frames(),
            });
        }
        let size = self.size;
        let scale = self.scale;
        let host = &mut self.host;
        self.window
            .update_scene(|scene| host.sync(scene, size, scale))?;
        let rendered = self.window.render().unwrap_or(false);
        Ok(HostTickResult {
            rendered,
            suspended: false,
            frame_count: self.window.stats().frames(),
        })
    }

    /// Exposes the current software-rasterized `0x00RRGGBB` pixel buffer for host presentation
    /// (e.g., uploading to Canvas2D `ImageData`, Metal texture, or Android `Surface`).
    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        self.window.pixels()
    }
}
