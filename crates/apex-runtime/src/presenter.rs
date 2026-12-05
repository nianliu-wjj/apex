use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use apex_platform::Window;
use apex_render::{GpuDraw, GpuError, GpuFrame, GpuSurface, SurfaceOptions};
use apex_scene::{DamageTracker, PaintItem};
use apex_software::{Framebuffer, FramebufferError};
use softbuffer::{Context, SoftBufferError, Surface};
use thiserror::Error;

use crate::Color;

/// Preferred renderer for a native window.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// Use the GPU when available, falling back to opaque software presentation.
    #[default]
    Auto,
    /// Require wgpu; return GPU failures instead of switching renderers.
    Gpu,
    /// Use software presentation without creating a GPU device.
    Software,
}

/// Native frame initialization or presentation failure.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RenderError {
    /// The view could not be synchronized with the native window.
    #[error("Could not update the window view.")]
    Ui(#[from] apex_components::UiError),
    /// The graphics surface could not render.
    #[error("GPU rendering failed.")]
    Gpu(#[from] GpuError),
    /// A software framebuffer could not be resized.
    #[error("Software rendering failed.")]
    Framebuffer(#[from] FramebufferError),
    /// The compositor could not create or present a software buffer.
    #[error("Could not present the native software buffer.")]
    Software(#[from] SoftBufferError),
    /// The native software buffer has an unexpected extent.
    #[error("Software presenter has {actual} pixels, expected {expected}.")]
    BufferLength {
        /// Native pixel count.
        actual: usize,
        /// Rasterized pixel count.
        expected: usize,
    },
}

pub(crate) enum Presenter {
    Gpu(Box<GpuSurface>),
    Software(SoftwarePresenter),
}

pub(crate) enum Draw {
    Presented(Backend, Option<GpuFrame>, Duration, Duration),
    Retry,
    Idle,
}

impl Presenter {
    pub(crate) fn new(window: &Window, backend: Backend, vsync: bool) -> Result<Self, RenderError> {
        if backend != Backend::Software {
            let options = SurfaceOptions::default().with_vsync(vsync);
            match pollster::block_on(GpuSurface::new_with_options(window.clone(), options)) {
                Ok(surface) => {
                    #[cfg(feature = "logging")]
                    apex_log::info!(target: "apex.render", "GPU presenter initialized");
                    return Ok(Self::Gpu(Box::new(surface)));
                }
                Err(error) if backend == Backend::Gpu => return Err(error.into()),
                Err(error) => {
                    #[cfg(feature = "logging")]
                    apex_log::warn!(
                        target: "apex.render",
                        error = ?error,
                        "GPU initialization failed; switching to software"
                    );
                    #[cfg(not(feature = "logging"))]
                    let _ = error;
                }
            }
        }
        Self::software(window)
    }

    fn software(window: &Window) -> Result<Self, RenderError> {
        let context = Context::new(window.clone())?;
        let surface = Surface::new(&context, window.clone())?;
        #[cfg(feature = "logging")]
        apex_log::info!(target: "apex.render", "Apex software presenter ready");
        Ok(Self::Software(SoftwarePresenter {
            surface,
            framebuffer: Framebuffer::default(),
        }))
    }

    pub(crate) fn draw(
        &mut self,
        window: &Window,
        color: Color,
        backend: Backend,
        items: &[PaintItem],
        damage: &DamageTracker,
    ) -> Result<Draw, RenderError> {
        #[cfg(feature = "logging")]
        let _submit_span = apex_log::span!(apex_log::Level::Debug, "apex.render.submit").enter();
        if let Self::Gpu(surface) = self {
            match surface.draw_with_damage(
                window.physical_size(),
                color,
                window.scale_factor() as f32,
                items,
                Some(damage),
                || window.pre_present_notify(),
            ) {
                Ok(GpuDraw::Presented(frame)) => {
                    #[cfg(feature = "logging")]
                    apex_log::debug!(
                        target: "apex.render",
                        draw_calls = *frame.draw_calls(),
                        instance_upload_bytes = *frame.instance_upload_bytes(),
                        texture_upload_bytes = *frame.texture_upload_bytes(),
                        "GPU frame presented"
                    );
                    return Ok(Draw::Presented(
                        Backend::Gpu,
                        Some(frame),
                        *frame.prepare_time(),
                        *frame.present_time(),
                    ));
                }
                Ok(GpuDraw::Retry) => return Ok(Draw::Retry),
                Ok(GpuDraw::Idle) => return Ok(Draw::Idle),
                Err(error) if backend == Backend::Gpu => return Err(error.into()),
                Err(error) => {
                    #[cfg(feature = "logging")]
                    apex_log::warn!(
                        target: "apex.render",
                        error = ?error,
                        "GPU presentation failed; switching to software"
                    );
                    #[cfg(not(feature = "logging"))]
                    let _ = error;
                    *self = Self::software(window)?;
                }
            }
        }
        if let Self::Software(presenter) = self
            && let Some((prepare, present)) = presenter.draw(window, color, items, damage)?
        {
            return Ok(Draw::Presented(Backend::Software, None, prepare, present));
        }
        Ok(Draw::Idle)
    }
}

pub(crate) struct SoftwarePresenter {
    surface: Surface<Window, Window>,
    framebuffer: Framebuffer,
}

impl SoftwarePresenter {
    fn draw(
        &mut self,
        window: &Window,
        color: Color,
        items: &[PaintItem],
        damage: &DamageTracker,
    ) -> Result<Option<(Duration, Duration)>, RenderError> {
        let size = window.physical_size();
        let (Some(width), Some(height)) = (
            NonZeroU32::new(*size.width()),
            NonZeroU32::new(*size.height()),
        ) else {
            return Ok(None);
        };
        let started = Instant::now();
        self.framebuffer
            .draw_damage(size, color, window.scale_factor() as f32, items, damage)?;
        let prepared = Instant::now();
        self.surface.resize(width, height)?;
        let mut buffer = self.surface.buffer_mut()?;
        let pixels = self.framebuffer.pixels();
        if buffer.len() != pixels.len() {
            return Err(RenderError::BufferLength {
                actual: buffer.len(),
                expected: pixels.len(),
            });
        }
        buffer.copy_from_slice(pixels);
        window.pre_present_notify();
        buffer.present()?;
        Ok(Some((prepared - started, prepared.elapsed())))
    }
}
