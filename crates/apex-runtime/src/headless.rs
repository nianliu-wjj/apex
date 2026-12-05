use std::time::Instant;

use apex_scene::{PaintItem, Scene};
use apex_software::{Framebuffer, FramebufferError};

use crate::{Color, FrameStats, PhysicalSize};

/// A manually driven offscreen window that requires no display or adapter.
#[derive(Debug)]
pub struct HeadlessWindow {
    size: PhysicalSize,
    scale: f32,
    color: Color,
    framebuffer: Framebuffer,
    scene: Scene,
    items: Vec<PaintItem>,
    pending: bool,
    stats: FrameStats,
}

impl HeadlessWindow {
    /// Creates a window with a pending first frame.
    #[must_use]
    pub fn new(size: PhysicalSize, color: Color) -> Self {
        Self {
            size,
            scale: 1.0,
            color,
            framebuffer: Framebuffer::default(),
            scene: Scene::default(),
            items: Vec::new(),
            pending: true,
            stats: FrameStats::default(),
        }
    }

    /// Changes the requested extent. The change is applied on the next frame.
    pub fn resize(&mut self, size: PhysicalSize) {
        self.pending |= self.size != size;
        self.size = size;
    }

    /// Changes the logical-to-physical pixel ratio, normally `1.0` in headless tests.
    /// # Errors
    /// Rejects ratios that the software renderer cannot use.
    pub fn set_scale_factor(&mut self, scale: f32) -> Result<(), FramebufferError> {
        if scale <= 0.0 || !scale.is_finite() || !scale.recip().is_finite() {
            return Err(FramebufferError::Scale(scale));
        }
        self.pending |= self.scale != scale;
        self.scale = scale;
        Ok(())
    }

    /// Changes the background. Multiple changes before a frame are coalesced.
    pub fn set_background(&mut self, color: Color) {
        self.pending |= self.color != color;
        self.color = color;
    }

    /// Edits the retained scene, scheduling a draw only if an edit changes it.
    pub fn update_scene<T>(&mut self, apply: impl FnOnce(&mut Scene) -> T) -> T {
        let revision = self.scene.revision();
        let result = apply(&mut self.scene);
        self.pending |= self.scene.revision() != revision;
        result
    }

    /// Borrows the retained scene read-only without scheduling a redraw.
    #[must_use]
    pub const fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Borrows the retained scene for editing and schedules a frame.
    pub fn scene_mut(&mut self) -> &mut Scene {
        self.pending = true;
        &mut self.scene
    }

    /// Draws pending work once, returning `false` for an idle or non-drawable window.
    /// # Errors
    /// Returns an error if the framebuffer cannot be resized. The request remains pending.
    pub fn render(&mut self) -> Result<bool, FramebufferError> {
        if !self.pending {
            return Ok(false);
        }
        let started = Instant::now();
        self.scene.collect_paint_items(&mut self.items);
        self.framebuffer.draw_damage(
            self.size,
            self.color,
            self.scale,
            &self.items,
            self.scene.damage(),
        )?;
        self.scene.clear_damage();
        self.scene.take_changes();
        self.pending = false;
        let rendered = self.size.is_drawable();
        if rendered {
            let elapsed = started.elapsed();
            self.stats.record(None, elapsed, elapsed);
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
