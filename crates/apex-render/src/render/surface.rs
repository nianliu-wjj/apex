use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use apex_base::core::{Color, PhysicalSize};
use apex_base::scene::{DamageTracker, PaintItem, Primitive};
use thiserror::Error;
use wgpu::{CompositeAlphaMode, PresentMode, SurfaceError, TextureFormat};

use crate::render::batch_v5::AtlasDirtyRegion;
use crate::render::compositor::GpuCompositor;
use crate::render::frame_gate::FrameGate;
use crate::render::paths::PathRenderer;
use crate::render::quads::QuadRenderer;
use crate::render::recovery::{
    GpuRecoveryMachine, GpuRecoveryState, SurfaceAlphaMode, SurfaceOptions,
};
use crate::render::retained::{RetainedTarget, damage_region, paint_region};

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
    /// Visible linear gradients exceed the device's stop-buffer capacity.
    #[error("The frame contains {count} gradient stops; the device limit is {limit}.")]
    GradientStops {
        /// Number of submitted stops.
        count: usize,
        /// Maximum number of drawable stops.
        limit: usize,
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
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, apex_macros::Getter, apex_macros::Setter)]
pub struct GpuFrame {
    draw_calls: u32,
    /// Number of quad and image instances submitted after CPU clipping.
    instances: usize,
    /// Bytes uploaded for draw instances, gradient stops and path geometry.
    instance_upload_bytes: u64,
    texture_upload_bytes: u64,
    /// CPU time preparing quad and path resources.
    prepare_time: Duration,
    /// CPU time acquiring and presenting the surface buffer.
    present_time: Duration,
    /// Latest asynchronously available GPU render-pass timestamp duration.
    sampled_pass_time: Option<Duration>,
}

impl GpuFrame {
    /// Creates a frame report from draw and upload counters. The instance count is unknown.
    #[must_use]
    pub const fn with_all(
        draw_calls: u32,
        instance_upload_bytes: u64,
        texture_upload_bytes: u64,
    ) -> Self {
        Self {
            draw_calls,
            instances: 0,
            instance_upload_bytes,
            texture_upload_bytes,
            prepare_time: Duration::ZERO,
            present_time: Duration::ZERO,
            sampled_pass_time: None,
        }
    }
}

/// 注册到 [`GpuSurface`] 的真实原生 `wgpu` 渲染回调类型（按 `GpuCallback::id()` 绑定）。
pub type GpuRenderCallback =
    Arc<dyn Fn(&wgpu::Device, &wgpu::Queue, &mut wgpu::RenderPass<'_>) + Send + Sync>;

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

struct PassTimestamp {
    query_set: wgpu::QuerySet,
    resolve_buffer: wgpu::Buffer,
    readback_buffer: wgpu::Buffer,
    period_ns: f32,
    pending: Arc<AtomicBool>,
    last_ms: Arc<Mutex<f64>>,
}

/// A wgpu surface with its own device, queue, quad/path pipelines, GPU timing, and recovery tracking.
pub struct GpuSurface {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    options: SurfaceOptions,
    configured_size: Option<PhysicalSize>,
    quads: Option<QuadRenderer>,
    paths: Option<PathRenderer>,
    compositor: Option<GpuCompositor>,
    retained: Option<RetainedTarget>,
    damaged_items: Vec<PaintItem>,
    /// 本帧参与绘制的 GPU 回调（由 `draw_with_damage` 从 `PaintItem` 收集）。
    gpu_callbacks: Vec<std::sync::Arc<dyn apex_base::scene::GpuCallback>>,
    /// 按 `GpuCallback::id()` 注册的真实 `wgpu` 自定义绘制回调表。
    gpu_callback_handlers: std::collections::HashMap<u64, GpuRenderCallback>,
    lost: Arc<AtomicBool>,
    recovery: GpuRecoveryMachine,
    frames: FrameGate,
    last_gpu_time_ms: Arc<Mutex<f64>>,
    pass_timestamp: Option<PassTimestamp>,
}

impl GpuSurface {
    /// Creates a surface from an owned native handle with default opaque vsync options.
    /// # Errors
    /// Returns a typed error when the adapter, device or presentation surface is unavailable.
    pub async fn new(window: impl Into<wgpu::SurfaceTarget<'static>>) -> Result<Self, GpuError> {
        Self::new_with_options(window, SurfaceOptions::default()).await
    }

    /// Creates a surface with explicit alpha compositing (opaque vs premultiplied transparent)
    /// and vertical sync (`Fifo` vs the best available low-latency mode) options.
    /// # Errors
    /// Returns a typed error when the adapter, device or presentation surface is unavailable.
    pub async fn new_with_options(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        options: SurfaceOptions,
    ) -> Result<Self, GpuError> {
        // 默认关闭重量级图形驱动校验层（如 D3D12SDKLayers，仅在显式配置 WGPU_VALIDATION=1 时开启），
        // 避免在开发构建中平白增加 150–300 MB 驱动调试内存占用。
        let flags = if std::env::var("WGPU_VALIDATION")
            .ok()
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        {
            wgpu::InstanceFlags::VALIDATION
        } else {
            wgpu::InstanceFlags::empty()
        };
        let descriptor = wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env().unwrap_or_else(desktop_backends),
            flags,
            ..Default::default()
        };
        let instance = wgpu::Instance::new(&descriptor);
        let surface = instance.create_surface(window)?;
        // 默认优先选择低功耗集成 GPU（可通过 WGPU_POWER_PREF=high 覆盖），避免双显卡设备上因加载大型独显编译器 DLL
        // 而产生数百 MB 常驻内存，同时满足桌面 2D UI 高刷渲染需求。
        let power_preference =
            wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let mut config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or(GpuError::UnsupportedSurface)?;
        // DX12 交换链缓冲数 = maximum_frame_latency + 1。默认 1 = 双缓冲：显存最省、延迟最低，
        // 但 vsync 下没有余量吸收提交抖动；需要时可显式加深以换取更稳定的提交节奏。
        config.desired_maximum_frame_latency = options.frame_latency();
        let capabilities = surface.get_capabilities(&adapter);
        config.format = capabilities
            .formats
            .into_iter()
            .find(TextureFormat::is_srgb)
            .ok_or(GpuError::UnsupportedFormat)?;
        config.alpha_mode = match options.alpha() {
            SurfaceAlphaMode::Opaque => {
                if capabilities
                    .alpha_modes
                    .contains(&CompositeAlphaMode::Opaque)
                {
                    CompositeAlphaMode::Opaque
                } else {
                    config.alpha_mode
                }
            }
            SurfaceAlphaMode::Premultiplied => {
                if capabilities
                    .alpha_modes
                    .contains(&CompositeAlphaMode::PreMultiplied)
                {
                    CompositeAlphaMode::PreMultiplied
                } else if capabilities
                    .alpha_modes
                    .contains(&CompositeAlphaMode::PostMultiplied)
                {
                    CompositeAlphaMode::PostMultiplied
                } else {
                    config.alpha_mode
                }
            }
        };
        config.present_mode = present_mode(options.vsync(), &capabilities.present_modes);
        if options.alpha() == SurfaceAlphaMode::Opaque {
            config.usage |= capabilities.usages & wgpu::TextureUsages::COPY_DST;
        }
        let supports_timestamps = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let required_features = if supports_timestamps {
            wgpu::Features::TIMESTAMP_QUERY
        } else {
            wgpu::Features::empty()
        };
        // 桌面 2D UI 仅需数千个着色器绑定槽；显式收敛 max_non_sampler_bindings=4096 避免 DX12
        // 按默认 1,000,000 预分配 32–64 MB 常驻描述符堆，同时以 Manual 4MiB 块控制 gpu-allocator 堆体积。
        let adapter_limits = adapter.limits();
        let mut required_limits = wgpu::Limits::default().using_resolution(adapter_limits.clone());
        required_limits.max_non_sampler_bindings =
            4096_u32.min(adapter_limits.max_non_sampler_bindings);
        const MB: u64 = 1024 * 1024;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Apex device"),
                required_features,
                required_limits,
                memory_hints: wgpu::MemoryHints::Manual {
                    suballocated_device_memory_block_size: (4 * MB)..(8 * MB),
                },
                ..Default::default()
            })
            .await?;
        let lost = Arc::new(AtomicBool::new(false));
        let callback_flag = Arc::clone(&lost);
        device.set_device_lost_callback(move |reason, message| {
            if reason != wgpu::DeviceLostReason::Destroyed {
                callback_flag.store(true, Ordering::Release);
                #[cfg(feature = "logging")]
                apex_base::log::warn!(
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
            apex_base::log::info!(
                target: "apex.render",
                adapter = %info.name,
                backend = ?info.backend,
                present_mode = ?config.present_mode,
                timestamps = supports_timestamps,
                "Apex GPU device ready"
            );
        }
        let pass_timestamp = supports_timestamps.then(|| {
            let query_set = device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Apex pass timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            });
            let resolve_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Apex timestamp resolve"),
                size: 16,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Apex timestamp readback"),
                size: 16,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            PassTimestamp {
                query_set,
                resolve_buffer,
                readback_buffer,
                period_ns: queue.get_timestamp_period(),
                pending: Arc::new(AtomicBool::new(false)),
                last_ms: Arc::new(Mutex::new(0.0)),
            }
        });
        Ok(Self {
            surface,
            device,
            queue,
            config,
            options,
            configured_size: None,
            quads: None,
            paths: None,
            compositor: None,
            retained: None,
            damaged_items: Vec::new(),
            gpu_callbacks: Vec::new(),
            gpu_callback_handlers: std::collections::HashMap::new(),
            lost,
            recovery: GpuRecoveryMachine::new(),
            frames: FrameGate::default(),
            last_gpu_time_ms: Arc::new(Mutex::new(0.0)),
            pass_timestamp,
        })
    }

    /// 注册一个真实的 `wgpu` 自定义渲染回调（通过 `GpuCallback::id()` 匹配并在 RenderPass 中执行）。
    pub fn register_gpu_callback(&mut self, id: u64, callback: GpuRenderCallback) {
        self.gpu_callback_handlers.insert(id, callback);
    }

    /// 注销指定 ID 的自定义 GPU 渲染回调。
    pub fn unregister_gpu_callback(&mut self, id: u64) -> bool {
        self.gpu_callback_handlers.remove(&id).is_some()
    }

    /// Most recent asynchronous GPU queue completion duration in milliseconds.
    #[must_use]
    pub fn last_gpu_time_ms(&self) -> f64 {
        self.last_gpu_time_ms.lock().map_or(0.0, |v| *v)
    }

    /// Whether hardware per-pass GPU timestamp queries are supported on this adapter.
    #[must_use]
    pub const fn pass_timing_supported(&self) -> bool {
        self.pass_timestamp.is_some()
    }

    /// Most recent per-pass hardware GPU execution duration in milliseconds (`0.0` if unsupported).
    #[must_use]
    pub fn last_pass_gpu_ms(&self) -> f64 {
        self.pass_timestamp
            .as_ref()
            .and_then(|ts| ts.last_ms.lock().ok().map(|v| *v))
            .unwrap_or(0.0)
    }

    /// Current GPU device recovery lifecycle state.
    #[must_use]
    pub const fn recovery_state(&self) -> GpuRecoveryState {
        self.recovery.state()
    }

    /// Incrementally uploads dirty glyph atlas sub-rectangles to the GPU mask texture array,
    /// returning uploaded byte count (`0` when clean or not yet resident).
    pub fn upload_atlas_dirty_rects(
        &mut self,
        bitmap: &apex_base::scene::Bitmap,
        dirty: &[AtlasDirtyRegion],
    ) -> u64 {
        let Some(quads) = &mut self.quads else {
            return 0;
        };
        quads.upload_atlas_dirty_rects(&self.queue, bitmap, dirty)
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
        self.draw_with_damage(size, color, scale, items, None, before_present)
    }

    /// Draws the scene, retaining the previous pixels on opaque, copyable surfaces for sparse damage.
    /// Damage must describe all changes since the previous successful presentation.
    /// # Errors
    /// Returns an error for invalid viewport or scene data, device loss or swapchain failure.
    pub fn draw_with_damage(
        &mut self,
        size: PhysicalSize,
        color: Color,
        scale: f32,
        items: &[PaintItem],
        damage: Option<&DamageTracker>,
        before_present: impl FnOnce(),
    ) -> Result<GpuDraw, GpuError> {
        if scale <= 0.0
            || !scale.is_finite()
            || !((*size.width()).max(*size.height()) as f32 / scale).is_finite()
        {
            return Err(GpuError::Scale(scale));
        }
        if !size.is_drawable() {
            return Ok(GpuDraw::Idle);
        }
        self.device.poll(wgpu::PollType::Poll)?;
        if self.lost.load(Ordering::Acquire) {
            self.recovery.on_device_lost();
            return Err(GpuError::DeviceLost);
        }
        let limit = self.device.limits().max_texture_dimension_2d;
        if *size.width() > limit || *size.height() > limit {
            return Err(GpuError::Extent(size, limit));
        }
        let reconfigure = self.configured_size != Some(size);
        if !self.frames.ready(reconfigure) {
            return Ok(GpuDraw::Retry);
        }
        if reconfigure {
            self.configure(size);
        }
        let acquire_started = Instant::now();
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
                apex_base::log::debug!(target: "apex.render", "GPU surface timed out before creating a frame");
                return Ok(GpuDraw::Retry);
            }
            Err(error) => return Err(GpuError::Acquire(error)),
        };
        let acquire_time = acquire_started.elapsed();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Apex frame"),
            });
        let prepare_started = Instant::now();
        let has_paths = items
            .iter()
            .any(|item| matches!(item.draw(), Primitive::Path(_)));
        // 收集本帧所有需要背景模糊或非 Normal 混合模式的去重 LayerSpec（支持同帧多合成层）。
        let mut composited_layer_specs: Vec<apex_base::scene::LayerSpec> = Vec::new();
        for spec in items.iter().filter_map(|item| *item.layer_spec()) {
            if (spec.backdrop_blur() > 0.0 || spec.blend() != apex_base::scene::BlendMode::Normal)
                && !composited_layer_specs.contains(&spec)
            {
                composited_layer_specs.push(spec);
            }
        }
        let mut retained = self.retained.take();
        let region = damage.and_then(|damage| {
            // shortcut: path, offscreen composited layers, or transparent scenes use full redraw until partial parity is tested.
            (!has_paths
                && composited_layer_specs.is_empty()
                && !items.is_empty()
                && self.config.usage.contains(wgpu::TextureUsages::COPY_DST))
            .then(|| damage_region(size, scale, damage))
            .flatten()
        });
        let mut partial = false;
        let items = if let Some(region) = region {
            if retained
                .as_ref()
                .is_some_and(|target| target.matches(size, scale, color))
            {
                partial = paint_region(&mut self.damaged_items, items, region, color, scale);
                if partial { &self.damaged_items } else { items }
            } else {
                retained = Some(RetainedTarget::new(
                    &self.device,
                    self.config.format,
                    size,
                    scale,
                    color,
                ));
                items
            }
        } else {
            retained = None;
            items
        };
        let view = retained.as_ref().map_or_else(
            || texture.texture.create_view(&Default::default()),
            |target| target.view.clone(),
        );
        // 收集本帧的 GPU 回调。软件回调不走这里：它们由软件光栅器直接调用。
        self.gpu_callbacks.clear();
        self.gpu_callbacks
            .extend(items.iter().filter_map(|item| match item.draw() {
                apex_base::scene::Primitive::Callback(callback) => callback.gpu().cloned(),
                _ => None,
            }));
        if self.quads.is_none() && !items.is_empty() {
            self.quads = Some(QuadRenderer::new(&self.device, self.config.format));
        }
        if self.paths.is_none() && has_paths {
            self.paths = Some(PathRenderer::new(&self.device, self.config.format));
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
        if let Some(paths) = &mut self.paths {
            let uploaded = paths.prepare(&self.device, &self.queue, size, scale, items);
            frame.set_instance_upload_bytes(*frame.instance_upload_bytes() + uploaded);
        }
        frame.prepare_time = prepare_started.elapsed();
        let clear_color = match self.options.alpha() {
            SurfaceAlphaMode::Opaque => {
                let [r, g, b] = color.linear_rgb();
                wgpu::Color { r, g, b, a: 1.0 }
            }
            SurfaceAlphaMode::Premultiplied => wgpu::Color::TRANSPARENT,
        };
        let record_pass_ts = (frame_seq - 1).is_multiple_of(8)
            && self
                .pass_timestamp
                .as_ref()
                .is_some_and(|ts| !ts.pending.load(Ordering::Acquire));
        {
            let timestamp_writes = record_pass_ts
                .then(|| {
                    self.pass_timestamp
                        .as_ref()
                        .map(|ts| wgpu::RenderPassTimestampWrites {
                            query_set: &ts.query_set,
                            beginning_of_pass_write_index: Some(0),
                            end_of_pass_write_index: Some(1),
                        })
                })
                .flatten();
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Apex paint"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: if partial {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(clear_color)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes,
                ..Default::default()
            });
            if !items.is_empty() {
                if let Some(quads) = &self.quads {
                    frame.draw_calls += quads.encode(&mut pass);
                }
                if let Some(paths) = &self.paths {
                    frame.draw_calls += paths.encode(&mut pass);
                }
                // 执行本帧已注册的真实 GPU RenderPass 回调并累计准备字节与提交计数。
                for callback in &self.gpu_callbacks {
                    let prepared = callback.prepare_bytes();
                    frame.set_instance_upload_bytes(*frame.instance_upload_bytes() + prepared);
                    if let Some(handler) = self.gpu_callback_handlers.get(&callback.id()) {
                        handler(&self.device, &self.queue, &mut pass);
                    }
                    frame.draw_calls += callback.draw_calls().max(1);
                }
            }
        }
        // 当帧中存在需要背景模糊或非 Normal 混合模式的 LayerSpec 时，按序执行多图层 Kawase 模糊与 16 混合模式离屏合成。
        if !composited_layer_specs.is_empty()
            && self.config.usage.contains(wgpu::TextureUsages::COPY_SRC)
            && self.config.usage.contains(wgpu::TextureUsages::COPY_DST)
        {
            let comp = self
                .compositor
                .get_or_insert_with(|| GpuCompositor::new(&self.device, self.config.format));
            comp.ensure_slot(&self.device, 0, size);
            comp.ensure_slot(&self.device, 1, size);
            let extent = wgpu::Extent3d {
                width: *size.width(),
                height: *size.height(),
                depth_or_array_layers: 1,
            };
            for layer_spec in composited_layer_specs {
                encoder.copy_texture_to_texture(
                    texture.texture.as_image_copy(),
                    comp.slot_texture(0).as_image_copy(),
                    extent,
                );
                if layer_spec.backdrop_blur() > 0.0 {
                    comp.encode_blur(
                        (&self.device, &self.queue),
                        &mut encoder,
                        (comp.slot_view(0), comp.slot_view(1)),
                        size,
                        layer_spec.backdrop_blur(),
                    );
                    comp.encode_composite(
                        (&self.device, &self.queue),
                        &mut encoder,
                        (comp.slot_view(1), comp.slot_view(0)),
                        &view,
                        layer_spec,
                    );
                    frame.draw_calls += 2;
                } else {
                    // 非模糊混合模式复制到独立目标槽 slot 1，避免源/目标绑定同一纹理视图产生自混合。
                    encoder.copy_texture_to_texture(
                        comp.slot_texture(0).as_image_copy(),
                        comp.slot_texture(1).as_image_copy(),
                        extent,
                    );
                    comp.encode_composite(
                        (&self.device, &self.queue),
                        &mut encoder,
                        (comp.slot_view(0), comp.slot_view(1)),
                        &view,
                        layer_spec,
                    );
                    frame.draw_calls += 1;
                }
            }
        }
        if record_pass_ts && let Some(ts) = &self.pass_timestamp {
            encoder.resolve_query_set(&ts.query_set, 0..2, &ts.resolve_buffer, 0);
            encoder.copy_buffer_to_buffer(&ts.resolve_buffer, 0, &ts.readback_buffer, 0, 16);
        }
        if let Some(target) = &retained {
            target.copy_to(&mut encoder, &texture.texture);
        }
        // 在本帧提交对应的围栏完成后推进完成帧号，并异步记录 GPU 队列完成耗时。
        let submit_started = Instant::now();
        let gpu_time_slot = Arc::clone(&self.last_gpu_time_ms);
        let fence = self.frames.fence_for(frame_seq);
        encoder.on_submitted_work_done(move || {
            let elapsed_ms = submit_started.elapsed().as_secs_f64() * 1000.0;
            if let Ok(mut slot) = gpu_time_slot.lock() {
                *slot = elapsed_ms;
            }
            fence();
        });
        self.queue.submit([encoder.finish()]);
        self.retained = retained;
        self.damaged_items.clear();
        if record_pass_ts && let Some(ts) = &self.pass_timestamp {
            ts.pending.store(true, Ordering::Release);
            let pending = Arc::clone(&ts.pending);
            let last_ms = Arc::clone(&ts.last_ms);
            let period_ns = ts.period_ns;
            let readback = ts.readback_buffer.clone();
            ts.readback_buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |res| {
                    if res.is_ok() {
                        let mapped = readback.slice(..).get_mapped_range();
                        if mapped.len() >= 16 {
                            let start = u64::from_le_bytes([
                                mapped[0], mapped[1], mapped[2], mapped[3], mapped[4], mapped[5],
                                mapped[6], mapped[7],
                            ]);
                            let end = u64::from_le_bytes([
                                mapped[8], mapped[9], mapped[10], mapped[11], mapped[12],
                                mapped[13], mapped[14], mapped[15],
                            ]);
                            let ms =
                                (end.saturating_sub(start) as f64 * f64::from(period_ns)) / 1e6;
                            if let Ok(mut slot) = last_ms.lock() {
                                *slot = ms;
                            }
                        }
                        drop(mapped);
                        readback.unmap();
                    }
                    pending.store(false, Ordering::Release);
                });
        }
        let present_started = Instant::now();
        before_present();
        if texture.suboptimal {
            self.configured_size = None;
        }
        texture.present();
        frame.present_time = acquire_time + present_started.elapsed();
        let pass_ms = self.last_pass_gpu_ms();
        frame.sampled_pass_time =
            (pass_ms > 0.0).then(|| Duration::from_secs_f64(pass_ms / 1000.0));
        Ok(GpuDraw::Presented(frame))
    }

    /// Returns current GPU texture residency occupancy and LRU eviction telemetry.
    #[must_use]
    pub fn texture_residency_stats(&self) -> crate::render::TextureResidencyStats {
        self.quads.as_ref().map_or_else(
            || {
                let mut stats = crate::render::TextureResidencyStats::default();
                stats.set_budget_bytes(crate::render::DEFAULT_TEXTURE_BUDGET_BYTES);
                stats
            },
            QuadRenderer::residency_stats,
        )
    }

    fn configure(&mut self, size: PhysicalSize) {
        self.config.width = *size.width();
        self.config.height = *size.height();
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

fn present_mode(vsync: bool, supported: &[PresentMode]) -> PresentMode {
    if vsync {
        return PresentMode::Fifo;
    }
    // AutoNoVsync is a fallback policy, not a reported surface capability.
    [PresentMode::Immediate, PresentMode::Mailbox]
        .into_iter()
        .find(|mode| supported.contains(mode))
        .unwrap_or(PresentMode::Fifo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_the_best_supported_present_mode_for_vsync() {
        use PresentMode::*;
        let supported = [Fifo, Mailbox, Immediate];
        assert_eq!(present_mode(true, &supported), Fifo);
        assert_eq!(present_mode(false, &supported), Immediate);
        assert_eq!(present_mode(false, &[Fifo, Mailbox]), Mailbox);
        assert_eq!(present_mode(false, &[Fifo]), Fifo);
    }
}

#[cfg(all(test, target_os = "windows"))]
#[path = "surface_tests.rs"]
mod native_tests;
