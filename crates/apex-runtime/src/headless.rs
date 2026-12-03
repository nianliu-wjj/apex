use apex_software::{Framebuffer, FramebufferError};

use crate::{Color, FrameStats, PhysicalSize};

/// A manually driven offscreen window that requires no display or adapter.
#[derive(Debug)]
pub struct HeadlessWindow {
    size: PhysicalSize,
    color: Color,
    framebuffer: Framebuffer,
    pending: bool,
    stats: FrameStats,
}

impl HeadlessWindow {
    /// Creates a window with a pending first frame.
    #[must_use]
    pub fn new(size: PhysicalSize, color: Color) -> Self {
        Self {
            size,
            color,
            framebuffer: Framebuffer::default(),
            pending: true,
            stats: FrameStats::default(),
        }
    }

    /// Changes the requested extent. The change is applied on the next frame.
    pub fn resize(&mut self, size: PhysicalSize) {
        self.pending |= self.size != size;
        self.size = size;
    }

    /// Changes the background. Multiple changes before a frame are coalesced.
    pub fn set_background(&mut self, color: Color) {
        self.pending |= self.color != color;
        self.color = color;
    }

    /// Draws pending work once, returning `false` for an idle or non-drawable window.
    /// # Errors
    /// Returns an error if the framebuffer cannot be resized. The request remains pending.
    pub fn render(&mut self) -> Result<bool, FramebufferError> {
        if !self.pending {
            return Ok(false);
        }
        self.framebuffer.clear(self.size, self.color)?;
        self.pending = false;
        let rendered = self.size.is_drawable();
        if rendered {
            self.stats.record(false);
        }
        Ok(rendered)
    }

    /// Last rendered pixels in row-major `0x00RRGGBB` format.
    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        self.framebuffer.pixels()
    }

    /// Cumulative frame counters.
    #[must_use]
    pub const fn stats(&self) -> FrameStats {
        self.stats
    }
}
