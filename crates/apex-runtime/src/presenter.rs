use std::borrow::Cow;
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use apex_platform::Window;
use apex_render::{GpuDraw, GpuError, GpuFrame, GpuSurface, SurfaceOptions};
use apex_scene::{DamageTracker, MultiBufferDamage, PaintItem};
use apex_software::{Framebuffer, FramebufferError};
use softbuffer::{Context, SoftBufferError, Surface};
use thiserror::Error;

use crate::benchmark_sample::SoftwarePrepareTiming;
use crate::{Color, PhysicalSize};

/// Preferred renderer for a native window.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// Default to software presentation without loading a GPU device.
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
    /// A request to close this window could not be posted to the native event loop.
    #[error("Could not dispatch the window close request.")]
    Dispatch(#[from] apex_platform::DispatchError),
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
    pub(crate) fn new(
        window: &Window,
        backend: Backend,
        vsync: bool,
        sample_stages: bool,
    ) -> Result<Self, RenderError> {
        if backend == Backend::Gpu {
            let options = SurfaceOptions::default().with_vsync(vsync);
            let surface =
                pollster::block_on(GpuSurface::new_with_options(window.clone(), options))?;
            #[cfg(feature = "logging")]
            apex_log::info!(target: "apex.render", "GPU presenter initialized");
            return Ok(Self::Gpu(Box::new(surface)));
        }
        Self::software(window, sample_stages)
    }

    fn software(window: &Window, sample_stages: bool) -> Result<Self, RenderError> {
        let context = Context::new(window.clone())?;
        let surface = Surface::new(&context, window.clone())?;
        #[cfg(feature = "logging")]
        apex_log::info!(target: "apex.render", "Apex software presenter ready");
        Ok(Self::Software(SoftwarePresenter {
            surface,
            damage: SoftwareDamageState::default(),
            sample_stages,
            sampled_prepare: None,
        }))
    }

    pub(crate) fn sampled_prepare(&self) -> Option<SoftwarePrepareTiming> {
        match self {
            Self::Gpu(_) => None,
            Self::Software(presenter) => presenter.sampled_prepare,
        }
    }

    pub(crate) fn draw(
        &mut self,
        window: &Window,
        color: Color,
        items: &[PaintItem],
        damage: &DamageTracker,
    ) -> Result<Draw, RenderError> {
        #[cfg(feature = "logging")]
        let _submit_span = apex_log::span!(apex_log::Level::Debug, "apex.render.submit").enter();
        if let Self::Gpu(surface) = self {
            return Ok(
                match surface.draw_with_damage(
                    window.physical_size(),
                    color,
                    window.scale_factor() as f32,
                    items,
                    Some(damage),
                    || window.pre_present_notify(),
                )? {
                    GpuDraw::Presented(frame) => {
                        #[cfg(feature = "logging")]
                        apex_log::debug!(
                            target: "apex.render",
                            draw_calls = *frame.draw_calls(),
                            instance_upload_bytes = *frame.instance_upload_bytes(),
                            texture_upload_bytes = *frame.texture_upload_bytes(),
                            "GPU frame presented"
                        );
                        Draw::Presented(
                            Backend::Gpu,
                            Some(frame),
                            *frame.prepare_time(),
                            *frame.present_time(),
                        )
                    }
                    GpuDraw::Retry => Draw::Retry,
                    GpuDraw::Idle => Draw::Idle,
                },
            );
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
    damage: SoftwareDamageState,
    sample_stages: bool,
    sampled_prepare: Option<SoftwarePrepareTiming>,
}

type SoftwareFrameState = (PhysicalSize, Color, f32);

// The native presenter and headless regression tests share this exact success/failure boundary.
struct SoftwareDamageState {
    previous_frame: Option<SoftwareFrameState>,
    history: MultiBufferDamage,
}

impl Default for SoftwareDamageState {
    fn default() -> Self {
        Self {
            previous_frame: None,
            history: MultiBufferDamage::new(4),
        }
    }
}

impl SoftwareDamageState {
    fn for_buffer<'a>(
        &self,
        state: SoftwareFrameState,
        current: &'a DamageTracker,
        age: usize,
    ) -> Cow<'a, DamageTracker> {
        if self.previous_frame != Some(state) {
            let mut full = DamageTracker::default();
            full.mark_full();
            Cow::Owned(full)
        } else if age == 1 {
            // Preserve the allocation-free immediately preceding buffer path.
            Cow::Borrowed(current)
        } else {
            Cow::Owned(self.history.resolve_with_current(current, age))
        }
    }

    fn finish(
        &mut self,
        state: SoftwareFrameState,
        current: &DamageTracker,
        result: Result<Option<(Duration, Duration)>, RenderError>,
    ) -> Result<Option<(Duration, Duration)>, RenderError> {
        if matches!(&result, Ok(Some(_))) {
            if self.previous_frame == Some(state) {
                self.history.record_presented_frame(current);
            } else {
                // Extent/background/scale changes affect every older buffer, even with no UI damage.
                self.history = MultiBufferDamage::new(4);
                let mut full = DamageTracker::default();
                full.mark_full();
                self.history.record_presented_frame(&full);
            }
            self.previous_frame = Some(state);
        } else {
            // Every failure and non-drawable frame discards previously usable history.
            *self = Self::default();
        }
        result
    }
}

impl SoftwarePresenter {
    fn draw(
        &mut self,
        window: &Window,
        color: Color,
        items: &[PaintItem],
        damage: &DamageTracker,
    ) -> Result<Option<(Duration, Duration)>, RenderError> {
        self.sampled_prepare = None;
        let size = window.physical_size();
        let scale = window.scale_factor() as f32;
        let state = (size, color, scale);
        // All early returns belong to this closure and pass through the shared finish boundary.
        let result = (|| {
            let (Some(width), Some(height)) = (
                NonZeroU32::new(*size.width()),
                NonZeroU32::new(*size.height()),
            ) else {
                return Ok(None);
            };
            let started = Instant::now();
            Framebuffer::pixel_count(size)?;
            self.surface.resize(width, height)?;
            let resized = self.sample_stages.then(Instant::now);
            let mut buffer = self.surface.buffer_mut()?;
            let acquired = self.sample_stages.then(Instant::now);
            let repaint = self
                .damage
                .for_buffer(state, damage, usize::from(buffer.age()));
            let raster_started = self.sample_stages.then(Instant::now);
            Framebuffer::draw_to(
                &mut buffer,
                size,
                color,
                scale,
                items,
                Some(repaint.as_ref()),
            )
            .map_err(|error| match error {
                FramebufferError::BufferLength { actual, expected } => {
                    RenderError::BufferLength { actual, expected }
                }
                error => error.into(),
            })?;
            let prepared = Instant::now();
            window.pre_present_notify();
            // Native partial presentation remains separate from CPU partial rasterization.
            buffer.present()?;
            let present = prepared.elapsed();
            if self.sample_stages {
                self.sampled_prepare = resized.zip(acquired).zip(raster_started).and_then(
                    |((resized, acquired), raster_started)| {
                        SoftwarePrepareTiming::measured(
                            started,
                            resized,
                            acquired,
                            raster_started,
                            prepared,
                        )
                    },
                );
            }
            Ok(Some((prepared - started, present)))
        })();
        self.damage.finish(state, damage, result)
    }
}

#[cfg(test)]
#[path = "presenter_tests.rs"]
mod tests;
