use std::borrow::Cow;
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use apex_platform::Window;
#[cfg(feature = "gpu")]
use apex_render::{GpuDraw, GpuError, GpuFrame, GpuSurface, SurfaceOptions};
use apex_scene::{DamageTracker, MultiBufferDamage, PaintItem};
use apex_software::{Framebuffer, FramebufferError};
use softbuffer::{Context, Rect as SoftbufferRect, SoftBufferError, Surface};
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
    #[cfg(feature = "gpu")]
    #[error("GPU rendering failed.")]
    Gpu(#[from] GpuError),
    /// A software framebuffer could not be resized.
    #[error("Software rendering failed.")]
    Framebuffer(#[from] FramebufferError),
    /// The compositor could not create or present a software buffer.
    #[error("Could not present the native software buffer.")]
    Software(#[from] SoftBufferError),
    /// 本构建未编译 GPU 后端，但调用方显式要求了 GPU。
    #[error("This build has no GPU backend compiled; rebuild with the `gpu` feature.")]
    GpuUnavailable,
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
    #[cfg(feature = "gpu")]
    Gpu(Box<GpuSurface>),
    Software(SoftwarePresenter),
}

pub(crate) enum Draw {
    #[cfg(feature = "gpu")]
    Presented(Backend, Option<GpuFrame>, Duration, Duration),
    #[cfg(not(feature = "gpu"))]
    Presented(Backend, Option<()>, Duration, Duration),
    /// 仅有 GPU 后端的表面在超时/丢失时会请求重试；软件路径不会产生该状态。
    #[cfg(feature = "gpu")]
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
        #[cfg(feature = "gpu")]
        if backend == Backend::Gpu {
            let mut options = SurfaceOptions::default().with_vsync(vsync);
            // 诊断开关：`APEX_GPU_FRAME_LATENCY=N` 加深交换链，用于在保持 vsync 的前提下
            // 测量「提交抖动是否被双缓冲放大」这一假设。未设置时保持生产默认（双缓冲）。
            if let Some(latency) = std::env::var("APEX_GPU_FRAME_LATENCY")
                .ok()
                .and_then(|value| value.trim().parse::<u32>().ok())
            {
                options = options.with_frame_latency(latency);
            }
            let surface =
                pollster::block_on(GpuSurface::new_with_options(window.clone(), options))?;
            #[cfg(feature = "logging")]
            apex_log::info!(target: "apex.render", "GPU presenter initialized");
            return Ok(Self::Gpu(Box::new(surface)));
        }
        // 未编译 GPU 后端时，显式要求 GPU 的调用必须得到明确错误而不是静默降级。
        #[cfg(not(feature = "gpu"))]
        if backend == Backend::Gpu {
            let _ = vsync;
            return Err(RenderError::GpuUnavailable);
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
            #[cfg(feature = "gpu")]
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
        #[cfg(feature = "gpu")]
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
            // 当本帧确有局部脏区且总面积小于全屏时走原生局部 BitBlt/损伤提交；
            // OS expose（空脏区）或全量重绘始终走整帧 present，确保被遮挡恢复区不留残影。
            if let Some(damage_rects) = physical_present_damage(repaint.as_ref(), size, scale) {
                buffer.present_with_damage(&damage_rects)?;
            } else {
                buffer.present()?;
            }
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

/// 将 `DamageTracker` 的逻辑脏区换算为与 `Framebuffer::draw_to` 严格一致的物理像素矩形，
/// 供 `softbuffer::Buffer::present_with_damage` 在 Windows（局部 `BitBlt`）/macOS/Linux 上提交。
///
/// 返回 `None` 表示应当回退到整帧 `present()`（全量重绘、无效缩放、空脏区 expose 或脏区覆盖整屏）。
pub(crate) fn physical_present_damage(
    damage: &DamageTracker,
    size: PhysicalSize,
    scale: f32,
) -> Option<Vec<SoftbufferRect>> {
    if damage.is_full_redraw() || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let width = *size.width();
    let height = *size.height();
    let surface_area = u64::from(width).checked_mul(u64::from(height))?;
    if surface_area == 0 || damage.rects().is_empty() {
        return None;
    }
    let pixel = |edge: f32, round: fn(f32) -> f32, pad: f32, limit: u32| -> u32 {
        (round(edge * scale) + pad).clamp(0.0, limit as f32) as u32
    };
    let mut out = Vec::with_capacity(damage.rects().len());
    let mut covered_area: u64 = 0;
    for rect in damage.rects() {
        let [l, t, r, b] = rect.edges();
        // 与 Framebuffer::draw_to 保持完全相同的 ±1 物理像素抗锯齿外扩边界。
        let x0 = pixel(l, f32::floor, -1.0, width);
        let y0 = pixel(t, f32::floor, -1.0, height);
        let x1 = pixel(r, f32::ceil, 1.0, width);
        let y1 = pixel(b, f32::ceil, 1.0, height);
        let Some(w) = NonZeroU32::new(x1.saturating_sub(x0)) else {
            continue;
        };
        let Some(h) = NonZeroU32::new(y1.saturating_sub(y0)) else {
            continue;
        };
        covered_area = covered_area.saturating_add(u64::from(w.get()) * u64::from(h.get()));
        out.push(SoftbufferRect {
            x: x0,
            y: y0,
            width: w,
            height: h,
        });
    }
    if out.is_empty() || covered_area >= surface_area {
        return None;
    }
    Some(out)
}

#[cfg(test)]
#[path = "presenter_tests.rs"]
mod tests;
