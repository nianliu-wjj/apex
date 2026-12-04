use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use apex_core::{Color, PhysicalSize};
use apex_scene::PaintItem;
use thiserror::Error;
use wgpu::{CompositeAlphaMode, SurfaceError, TextureFormat};

use crate::frame_gate::{FrameGate, MAX_IN_FLIGHT};
use crate::quads::QuadRenderer;

/// GPU initialization or presentation failed.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum GpuError {
    /// The native handle could not be turned into a drawable surface.
    #[error("Could not create a GPU surface for the window.")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),
    /// No compatible graphics adapter was found.
    #[error("Could not select a graphics adapter compatible with the window.")]
    Adapter(#[from] wgpu::RequestAdapterError),
    /// The graphics adapter could not create a device.
    #[error("Could not create the selected graphics device.")]
    Device(#[from] wgpu::RequestDeviceError),
    /// Surface presentation is not supported by the selected device.
    #[error("The selected adapter does not support presentation to this window.")]
    UnsupportedSurface,
    /// The surface offers no sRGB format for correct alpha blending.
    #[error("The surface provides no sRGB format.")]
    UnsupportedFormat,
    /// The logical-to-physical scale cannot be used for rendering.
    #[error("Invalid GPU raster scale: {0}.")]
    Scale(f32),
    /// The scene exceeds the device's per-buffer instance capacity.
    #[error("The scene contains {count} instances; the device limit is {limit}.")]
    Instances {
        /// Number of submitted instances.
        count: usize,
        /// Maximum number of drawable instances.
        limit: u64,
    },
    /// The physical extent exceeds the GPU's texture dimension limit.
    #[error("The window size {0:?} exceeds the GPU surface dimension limit ({1}).")]
    Extent(PhysicalSize, u32),
    /// A sampled bitmap exceeds the device's texture dimension limit.
    #[error("Bitmap size {0:?} exceeds the GPU texture dimension limit ({1}).")]
    BitmapExtent(PhysicalSize, u32),
    /// A frame could not be drawn after attempting to recover the swapchain.
    #[error("Could not acquire a GPU surface texture.")]
    Acquire(#[from] SurfaceError),
    /// The device was lost, so its resources cannot be used for another frame.
    #[error("The graphics device was lost.")]
    DeviceLost,
    /// The graphics device could not check completion of submitted work.
    #[error("Could not poll GPU frame completion.")]
    Poll(#[from] wgpu::PollError),
}

/// Measurements for one successfully presented GPU frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GpuFrame {
    /// Instanced draw submissions, excluding the clear operation.
    pub draw_calls: u32,
    /// Bytes written to the instance buffer, excluding viewport uniforms.
    pub instance_upload_bytes: u64,
    /// Bytes written to textures for newly used bitmaps or atlas pages.
    pub texture_upload_bytes: u64,
}

/// Result of attempting to draw to a GPU surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuDraw {
    /// A new frame was presented.
    Presented(GpuFrame),
    /// The surface is busy. Keep current state and retry later, not in a tight loop.
    Retry,
    /// The extent is empty. Wait for a resize instead of retrying.
    Idle,
}

/// A wgpu surface with its own device and queue.
pub struct GpuSurface {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    configured_size: Option<PhysicalSize>,
    quads: Option<QuadRenderer>,
    lost: Arc<AtomicBool>,
    frames: FrameGate,
}

impl GpuSurface {
    /// Creates a surface from an owned native handle without taking a dependency on the host.
    /// # Errors
    /// Returns a typed error when the adapter, device or presentation surface is unavailable.
    pub async fn new(window: impl Into<wgpu::SurfaceTarget<'static>>) -> Result<Self, GpuError> {
        let descriptor = wgpu::InstanceDescriptor {
            backends: desktop_backends(),
            ..Default::default()
        };
        let instance = wgpu::Instance::new(&descriptor);
        let surface = instance.create_surface(window)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let mut config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or(GpuError::UnsupportedSurface)?;
        config.desired_maximum_frame_latency = MAX_IN_FLIGHT;
        let capabilities = surface.get_capabilities(&adapter);
        config.format = capabilities
            .formats
            .into_iter()
            .find(TextureFormat::is_srgb)
            .ok_or(GpuError::UnsupportedFormat)?;
        if capabilities
            .alpha_modes
            .contains(&CompositeAlphaMode::Opaque)
        {
            config.alpha_mode = CompositeAlphaMode::Opaque;
        }
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Apex device"),
                required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await?;
        let lost = Arc::new(AtomicBool::new(false));
        let callback_flag = Arc::clone(&lost);
        device.set_device_lost_callback(move |reason, message| {
            if reason != wgpu::DeviceLostReason::Destroyed {
                callback_flag.store(true, Ordering::Release);
                #[cfg(feature = "logging")]
                apex_log::warn!(
                    target: "apex.render",
                    reason = ?reason,
                    message = %message,
                    "Apex GPU device lost"
                );
                #[cfg(not(feature = "logging"))]
                let _ = message;
            }
        });
        #[cfg(feature = "logging")]
        {
            let info = adapter.get_info();
            apex_log::info!(
                target: "apex.render",
                adapter = %info.name,
                backend = ?info.backend,
                "Apex GPU device ready"
            );
        }
        Ok(Self {
            surface,
            device,
            queue,
            config,
            configured_size: None,
            quads: None,
            lost,
            frames: FrameGate::default(),
        })
    }

    /// Clears and presents once. Non-drawable extents and surface timeouts submit nothing.
    /// `before_present` runs only when there is a rendered frame to present.
    /// # Errors
    /// Returns an error for an invalid extent, device loss or an unrecoverable swapchain failure.
    pub fn clear(
        &mut self,
        size: PhysicalSize,
        color: Color,
        before_present: impl FnOnce(),
    ) -> Result<bool, GpuError> {
        Ok(matches!(
            self.draw(size, color, 1.0, &[], before_present)?,
            GpuDraw::Presented(_)
        ))
    }

    /// Clears and draws a retained scene in painter's order before presenting.
    /// At most two submitted frames may remain in flight before a draw must be retried.
    /// # Errors
    /// Returns an error for invalid viewport or scene data, device loss or swapchain failure.
    pub fn draw(
        &mut self,
        size: PhysicalSize,
        color: Color,
        scale: f32,
        items: &[PaintItem],
        before_present: impl FnOnce(),
    ) -> Result<GpuDraw, GpuError> {
        if scale <= 0.0
            || !scale.is_finite()
            || !(size.width.max(size.height) as f32 / scale).is_finite()
        {
            return Err(GpuError::Scale(scale));
        }
        if !size.is_drawable() {
            return Ok(GpuDraw::Idle);
        }
        self.device.poll(wgpu::PollType::Poll)?;
        if self.lost.load(Ordering::Acquire) {
            return Err(GpuError::DeviceLost);
        }
        let limit = self.device.limits().max_texture_dimension_2d;
        if size.width > limit || size.height > limit {
            return Err(GpuError::Extent(size, limit));
        }
        let reconfigure = self.configured_size != Some(size);
        if !self.frames.ready(reconfigure) {
            return Ok(GpuDraw::Retry);
        }
        if reconfigure {
            self.configure(size);
        }
        let mut acquisition = self.surface.get_current_texture();
        if matches!(
            acquisition,
            Err(SurfaceError::Outdated | SurfaceError::Lost)
        ) {
            self.configured_size = None;
            if !self.frames.ready(true) {
                return Ok(GpuDraw::Retry);
            }
            self.configure(size);
            acquisition = self.surface.get_current_texture();
        }
        let texture = match acquisition {
            Ok(texture) => texture,
            Err(SurfaceError::Timeout) => {
                #[cfg(feature = "logging")]
                apex_log::debug!(target: "apex.render", "GPU surface timed out before creating a frame");
                return Ok(GpuDraw::Retry);
            }
            Err(error) => return Err(GpuError::Acquire(error)),
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Apex frame"),
            });
        if self.quads.is_none() && !items.is_empty() {
            self.quads = Some(QuadRenderer::new(&self.device, self.config.format));
        }
        let completed_frame = self.frames.completed_frame();
        let frame_seq = self.frames.next_frame_seq();
        let mut frame = match &mut self.quads {
            Some(quads) => {
                quads.retire_completed(completed_frame);
                quads.prepare_for_frame(&self.device, &self.queue, size, scale, items, frame_seq)?
            }
            None => GpuFrame::default(),
        };
        let [r, g, b] = color.linear_rgb();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Apex paint"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if !items.is_empty()
                && let Some(quads) = &self.quads
            {
                frame.draw_calls = quads.encode(&mut pass);
            }
        }
        // 在本帧提交对应的围栏完成后推进完成帧号，延迟删除队列据此安全回收纹理资源。
        encoder.on_submitted_work_done(self.frames.fence_for(frame_seq));
        self.queue.submit([encoder.finish()]);
        before_present();
        if texture.suboptimal {
            self.configured_size = None;
        }
        texture.present();
        Ok(GpuDraw::Presented(frame))
    }

    /// Returns current GPU texture residency occupancy and LRU eviction telemetry.
    #[must_use]
    pub fn texture_residency_stats(&self) -> crate::TextureResidencyStats {
        self.quads.as_ref().map_or_else(
            || crate::TextureResidencyStats {
                budget_bytes: crate::DEFAULT_TEXTURE_BUDGET_BYTES,
                ..Default::default()
            },
            QuadRenderer::residency_stats,
        )
    }

    fn configure(&mut self, size: PhysicalSize) {
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
        self.configured_size = Some(size);
    }
}

fn desktop_backends() -> wgpu::Backends {
    if cfg!(target_os = "windows") {
        wgpu::Backends::DX12
    } else if cfg!(target_os = "macos") {
        wgpu::Backends::METAL
    } else {
        wgpu::Backends::VULKAN
    }
}
