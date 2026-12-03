use std::sync::Arc;

use apex_core::{PhysicalSize, Rect};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::window::WindowAttributes;

/// Initial window configuration. Dimensions are expressed in logical pixels.
#[derive(Debug, Clone)]
pub struct WindowOptions {
    title: String,
    size: LogicalSize<u32>,
    decorated: bool,
    pub(crate) accessibility: bool,
}

impl WindowOptions {
    /// Sets the initial title and size, with normal platform decorations.
    #[must_use]
    pub fn new(title: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            title: title.into(),
            size: LogicalSize::new(width.max(1), height.max(1)),
            decorated: true,
            accessibility: false,
        }
    }

    /// Enables or disables the system title bar and border.
    #[must_use]
    pub const fn with_decorations(mut self, decorated: bool) -> Self {
        self.decorated = decorated;
        self
    }

    /// The authored window title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Enables the native accessibility bridge for hosts that provide tree updates.
    #[must_use]
    pub const fn with_accessibility(mut self) -> Self {
        self.accessibility = true;
        self
    }

    pub(crate) fn attributes(&self) -> WindowAttributes {
        winit::window::Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(self.size)
            .with_decorations(self.decorated)
            .with_visible(!self.accessibility)
    }
}

/// An owned native window handle. Keep rendering and state changes on the UI thread.
#[derive(Debug, Clone)]
pub struct Window(pub(crate) Arc<winit::window::Window>);

impl Window {
    /// Returns the current framebuffer extent, including a zero extent when minimized.
    #[must_use]
    pub fn physical_size(&self) -> PhysicalSize {
        let size = self.0.inner_size();
        PhysicalSize {
            width: size.width,
            height: size.height,
        }
    }

    /// Returns the current number of physical pixels per logical pixel.
    #[must_use]
    pub fn scale_factor(&self) -> f64 {
        self.0.scale_factor()
    }

    /// Asks the window system for a redraw. Repeated requests may coalesce.
    pub fn request_redraw(&self) {
        self.0.request_redraw();
    }

    /// Notifies the compositor immediately before presenting a frame.
    pub fn pre_present_notify(&self) {
        self.0.pre_present_notify();
    }

    /// Enables or disables platform IME for this window.
    pub fn set_ime_allowed(&self, allowed: bool) {
        self.0.set_ime_allowed(allowed);
    }

    /// Positions the OS text composition popup using a logical client-area rectangle.
    pub fn set_ime_cursor_area(&self, area: Rect) {
        let [left, top, ..] = area.edges();
        let [width, height] = area.size();
        self.0.set_ime_cursor_area(
            LogicalPosition::new(left, top),
            LogicalSize::new(width, height),
        );
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}
