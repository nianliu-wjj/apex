use std::hash::{Hash, Hasher};
use std::ops::Range;

use apex_base::core::PhysicalSize;
use apex_base::scene::{Bitmap, BitmapFormat, BlendMode, Fill, PaintItem, Primitive};
use bytemuck::{Pod, Zeroable};

use crate::render::batch_v5::{AtlasDirtyRegion, BatchKeyV2, BatchPlannerV2, StagingRingBelt};
use crate::render::textures::Textures;
use crate::render::{GpuError, GpuFrame};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct Instance {
    bounds: [f32; 4],
    clip: [f32; 4],
    top: [f32; 4],
    bottom: [f32; 4],
    shape: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct GpuStop {
    color: [f32; 4],
    offset: f32,
    _pad: [f32; 3],
}

impl Instance {
    fn new(item: &PaintItem, stops: &mut Vec<GpuStop>) -> Self {
        let (bounds, top, bottom, shape) = match item.draw() {
            Primitive::Quad(quad) => {
                let (top, bottom, mode) = match quad.fill() {
                    Fill::Solid(color) => {
                        let channels = color.linear_premultiplied();
                        (channels, channels, 0.0)
                    }
                    Fill::Vertical { top, bottom } => (
                        top.linear_premultiplied(),
                        bottom.linear_premultiplied(),
                        0.0,
                    ),
                    Fill::VerticalSrgb { top, bottom } => {
                        (top.srgb_premultiplied(), bottom.srgb_premultiplied(), 5.0)
                    }
                    Fill::LinearSrgb(gradient) => {
                        let [dx, dy] = gradient.axis(quad.bounds().size());
                        let from = stops.len();
                        stops.extend(gradient.stops().iter().map(|&(offset, color)| GpuStop {
                            color,
                            offset,
                            _pad: [0.0; 3],
                        }));
                        (
                            [dx, dy, from as f32, stops.len() as f32],
                            [1.0, 0.0, 0.0, 0.0],
                            6.0,
                        )
                    }
                };
                (
                    quad.bounds(),
                    top,
                    bottom,
                    [quad.radius(), quad.feather(), mode, quad.stroke()],
                )
            }
            Primitive::Shadow(shadow) => {
                let color = shadow.color().linear_premultiplied();
                let corners = shadow.effective_corners();
                if shadow.is_inset() {
                    (
                        shadow.rect(),
                        color,
                        corners,
                        [shadow.spread(), shadow.blur().max(0.0), 4.0, 0.0],
                    )
                } else {
                    (
                        shadow.core_bounds(),
                        color,
                        corners,
                        [shadow.radius(), shadow.blur().max(0.0), 3.0, 0.0],
                    )
                }
            }
            Primitive::Image(image) => {
                let mode = match image.bitmap().format() {
                    BitmapFormat::Rgba8Srgb => 1.0,
                    BitmapFormat::Mask8 => 2.0,
                };
                (
                    image.bounds(),
                    image.tint().linear_premultiplied(),
                    image.source().map(|edge| edge as f32),
                    [0.0, 0.0, mode, 0.0],
                )
            }
            Primitive::Path(path) => (path.bounds(), [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 0.0]),
            Primitive::Callback(cb) => (cb.bounds(), [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 0.0]),
        };
        let opacity = item
            .layer_spec()
            .filter(|s| s.blend() == BlendMode::Normal && s.backdrop_blur() <= 0.0)
            .map_or(1.0, |s| s.opacity().clamp(0.0, 1.0));
        let top = if opacity < 1.0 && shape[2] != 6.0 {
            [
                top[0] * opacity,
                top[1] * opacity,
                top[2] * opacity,
                top[3] * opacity,
            ]
        } else {
            top
        };
        let bottom = if shape[2] == 6.0 {
            [opacity, 0.0, 0.0, 0.0]
        } else if opacity < 1.0 && matches!(shape[2], 0.0 | 5.0) {
            [
                bottom[0] * opacity,
                bottom[1] * opacity,
                bottom[2] * opacity,
                bottom[3] * opacity,
            ]
        } else {
            bottom
        };
        Self {
            bounds: bounds.edges(),
            clip: item
                .clip()
                .map_or([-f32::MAX, -f32::MAX, f32::MAX, f32::MAX], |clip| {
                    clip.edges()
                }),
            top,
            bottom,
            shape,
        }
    }
}

pub(super) struct QuadRenderer {
    pipeline: wgpu::RenderPipeline,
    viewport: wgpu::Buffer,
    gradient_buffer: wgpu::Buffer,
    gradient_stops: Vec<GpuStop>,
    cached_stops: Vec<GpuStop>,
    bindings: wgpu::BindGroup,
    buffer: Option<wgpu::Buffer>,
    cache: Vec<Instance>,
    visible: Vec<usize>,
    ordered: Vec<usize>,
    batches: Vec<(Range<u32>, Option<Bitmap>)>,
    planner: BatchPlannerV2,
    staging_belt: StagingRingBelt,
    textures: Textures,
    last_viewport: Option<(PhysicalSize, f32)>,
    frame_seq: u64,
}

impl QuadRenderer {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Apex SDF quads"),
            source: wgpu::ShaderSource::Wgsl(include_str!("quads.wgsl").into()),
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4,
            2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Apex quads"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                }],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let viewport = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Apex viewport"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let gradient_buffer = gradient_buffer(device, 1);
        let bindings = viewport_bindings(device, &pipeline, &viewport, &gradient_buffer);
        let textures = Textures::new(device, pipeline.get_bind_group_layout(1));
        Self {
            textures,
            pipeline,
            viewport,
            gradient_buffer,
            gradient_stops: Vec::new(),
            cached_stops: Vec::new(),
            bindings,
            buffer: None,
            cache: Vec::new(),
            visible: Vec::new(),
            ordered: Vec::new(),
            batches: Vec::new(),
            planner: BatchPlannerV2::new(),
            staging_belt: StagingRingBelt::with_slot_capacity(8 * 1024),
            last_viewport: None,
            frame_seq: 0,
        }
    }

    pub(super) fn upload_atlas_dirty_rects(
        &mut self,
        queue: &wgpu::Queue,
        bitmap: &Bitmap,
        dirty: &[AtlasDirtyRegion],
    ) -> u64 {
        self.textures.upload_dirty_rects(queue, bitmap, dirty)
    }

    pub(super) fn retire_completed(&mut self, completed_frame: u64) {
        self.textures.retire_completed(completed_frame);
    }

    pub(super) fn residency_stats(&self) -> crate::render::TextureResidencyStats {
        self.textures.stats()
    }

    #[cfg(test)]
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: PhysicalSize,
        scale: f32,
        items: &[PaintItem],
    ) -> Result<GpuFrame, GpuError> {
        let next_seq = self.frame_seq.saturating_add(1);
        self.prepare_for_frame(device, queue, size, scale, items, next_seq)
    }

    pub(super) fn prepare_for_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: PhysicalSize,
        scale: f32,
        items: &[PaintItem],
        frame_seq: u64,
    ) -> Result<GpuFrame, GpuError> {
        self.frame_seq = frame_seq;
        let stride = size_of::<Instance>() as u64;
        let limits = device.limits();
        let limit = (limits.max_buffer_size / stride).min(u64::from(u32::MAX));
        if items.len() as u64 > limit {
            return Err(GpuError::Instances {
                count: items.len(),
                limit,
            });
        }
        if self.last_viewport != Some((size, scale)) {
            queue.write_buffer(
                &self.viewport,
                0,
                bytemuck::bytes_of(&[*size.width() as f32, *size.height() as f32, scale, 0.0]),
            );
            self.last_viewport = Some((size, scale));
        }
        self.batches.clear();
        self.staging_belt.begin_frame(frame_seq);
        self.textures.begin(frame_seq);
        let mut frame = GpuFrame::default();
        if items.is_empty() {
            self.textures.end();
            return Ok(frame);
        }
        let extent = [*size.width() as f32 / scale, *size.height() as f32 / scale];
        self.visible.clear();
        self.visible.extend(
            items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| visible(item, extent, scale).then_some(index)),
        );
        let count = self.visible.len();
        frame.set_instances(count);
        if count == 0 {
            self.textures.end();
            return Ok(frame);
        }
        // 第一趟确保所有可见纹理驻留并统计是否存在独立纹理绑定（存在交替独立纹理时启用 BatchPlannerV2 遮挡安全全局合批）。
        let mut previous_bitmap = None;
        let mut has_dedicated_binding = false;
        let mut stop_count = 0_usize;
        let stop_limit = (u64::from(limits.max_storage_buffer_binding_size)
            .min(limits.max_buffer_size)
            / size_of::<GpuStop>() as u64)
            .min(1 << 24) as usize; // Instance attributes store exact integer indices in f32.
        for &index in &self.visible {
            let item = &items[index];
            let bitmap = match item.draw() {
                Primitive::Quad(quad) => {
                    if let Fill::LinearSrgb(gradient) = quad.fill() {
                        stop_count = stop_count.saturating_add(gradient.stops().len());
                        if stop_count > stop_limit {
                            self.textures.end();
                            return Err(GpuError::GradientStops {
                                count: stop_count,
                                limit: stop_limit,
                            });
                        }
                    }
                    None
                }
                Primitive::Shadow(_) | Primitive::Path(_) | Primitive::Callback(_) => None,
                Primitive::Image(image) => Some(image.bitmap()),
            };
            if let Some(bitmap) = bitmap.filter(|_| bitmap != previous_bitmap) {
                let added = self.textures.ensure(device, queue, bitmap)?;
                frame.set_texture_upload_bytes(*frame.texture_upload_bytes() + added);
            }
            previous_bitmap = bitmap;
            if let Some(bitmap) = bitmap
                && self.textures.layer(bitmap).is_none()
            {
                has_dedicated_binding = true;
            }
        }
        self.ordered.clear();
        if has_dedicated_binding && count > 2 {
            // 使用 BatchPlannerV2 在严格保持重叠图元画师序的前提下，全局合并非重叠的同绑定批次。
            let plan_inputs: Vec<(apex_base::core::Rect, BatchKeyV2)> = self
                .visible
                .iter()
                .map(|&index| {
                    let item = &items[index];
                    let bounds = draw_bounds(item.draw());
                    let page_key = match item.draw() {
                        Primitive::Image(img) if self.textures.layer(img.bitmap()).is_none() => {
                            let mut hasher = std::collections::hash_map::DefaultHasher::new();
                            img.bitmap().hash(&mut hasher);
                            (hasher.finish() as u32).max(1)
                        }
                        _ => 0,
                    };
                    (
                        bounds,
                        BatchKeyV2::new(0, page_key, 0, BlendMode::Normal, 0),
                    )
                })
                .collect();
            let planned = self.planner.plan(&plan_inputs);
            for batch in planned {
                for &vis_pos in batch.item_indices() {
                    self.ordered.push(self.visible[vis_pos]);
                }
            }
        } else {
            self.ordered.extend_from_slice(&self.visible);
        }

        let required = count as u64 * stride;
        let reallocate = self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.size() < required);
        if reallocate {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Apex quad instances"),
                size: (count as u64).next_power_of_two().min(limit) * stride,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let Some(buffer) = &self.buffer else {
            return Ok(frame);
        };
        self.gradient_stops.clear();
        self.gradient_stops.reserve(stop_count);
        let mut start = None;
        let old_len = self.cache.len();
        self.cache.resize(count, Instance::zeroed());
        for (i, &index) in self.ordered.iter().enumerate() {
            let item = &items[index];
            let bitmap = match item.draw() {
                Primitive::Quad(_)
                | Primitive::Shadow(_)
                | Primitive::Path(_)
                | Primitive::Callback(_) => None,
                Primitive::Image(image) => Some(image.bitmap()),
            };
            let layer = bitmap.and_then(|bitmap| self.textures.layer(bitmap));
            let binding = bitmap.filter(|_| layer.is_none());
            // Clip and texture layer are per-instance, so neither changes painter order.
            if let Some((last, previous)) = self.batches.last_mut()
                && previous.as_ref() == binding
            {
                last.end += 1;
            } else {
                self.batches
                    .push((i as u32..i as u32 + 1, binding.cloned()));
            }
            let mut next = Instance::new(item, &mut self.gradient_stops);
            if next.shape[2] == 1.0 || next.shape[2] == 2.0 {
                next.shape[3] = layer.unwrap_or(0) as f32;
            }
            if reallocate || i >= old_len || self.cache[i] != next {
                self.cache[i] = next;
                start.get_or_insert(i);
            } else if let Some(start) = start.take() {
                let uploaded = upload(queue, buffer, &self.cache, start..i, &mut self.staging_belt);
                frame.set_instance_upload_bytes(*frame.instance_upload_bytes() + uploaded);
            }
        }
        if let Some(start) = start {
            let uploaded = upload(
                queue,
                buffer,
                &self.cache,
                start..count,
                &mut self.staging_belt,
            );
            frame.set_instance_upload_bytes(*frame.instance_upload_bytes() + uploaded);
        }
        if stop_count != 0 && self.gradient_stops != self.cached_stops {
            let data = bytemuck::cast_slice(&self.gradient_stops);
            if self.gradient_buffer.size() < data.len() as u64 {
                self.gradient_buffer =
                    gradient_buffer(device, stop_count.next_power_of_two().min(stop_limit));
                self.bindings = viewport_bindings(
                    device,
                    &self.pipeline,
                    &self.viewport,
                    &self.gradient_buffer,
                );
            }
            queue.write_buffer(&self.gradient_buffer, 0, data);
            frame.set_instance_upload_bytes(*frame.instance_upload_bytes() + data.len() as u64);
            std::mem::swap(&mut self.gradient_stops, &mut self.cached_stops);
        }
        self.textures.end();
        Ok(frame)
    }

    pub(super) fn encode(&self, pass: &mut wgpu::RenderPass<'_>) -> u32 {
        let Some(buffer) = &self.buffer else { return 0 };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        for (batch, bitmap) in &self.batches {
            pass.set_bind_group(1, self.textures.binding(bitmap.as_ref()), &[]);
            pass.draw(0..6, batch.clone());
        }
        self.batches.len() as u32
    }
}

fn gradient_buffer(device: &wgpu::Device, len: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Apex gradient stops"),
        size: len as u64 * size_of::<GpuStop>() as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn viewport_bindings(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    viewport: &wgpu::Buffer,
    stops: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Apex viewport and gradient bindings"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: viewport.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: stops.as_entire_binding(),
            },
        ],
    })
}

fn visible(item: &PaintItem, extent: [f32; 2], scale: f32) -> bool {
    let clip = item
        .clip()
        .map_or([0.0, 0.0, extent[0], extent[1]], |clip| clip.edges());
    intersects_clip(item.draw(), extent, clip, scale)
}

pub(super) fn intersects_clip(
    draw: &Primitive,
    [width, height]: [f32; 2],
    [cl, ct, cr, cb]: [f32; 4],
    scale: f32,
) -> bool {
    let (bounds, pad) = match draw {
        Primitive::Quad(quad) => (quad.bounds(), 0.5 / scale + quad.feather()),
        Primitive::Shadow(shadow) => {
            let quad = shadow.to_analytic_quad();
            (quad.bounds(), 0.5 / scale + quad.feather())
        }
        Primitive::Image(image) => (image.bounds(), 0.0),
        Primitive::Path(_) | Primitive::Callback(_) => return false,
    };
    let [l, t, r, b] = bounds.edges();
    let left = cl.max(0.0);
    let top = ct.max(0.0);
    let right = cr.min(width);
    let bottom = cb.min(height);
    left < right
        && top < bottom
        && l - pad < right
        && t - pad < bottom
        && r + pad > left
        && b + pad > top
}

fn draw_bounds(draw: &Primitive) -> apex_base::core::Rect {
    match draw {
        Primitive::Quad(q) => q.bounds(),
        Primitive::Shadow(s) => s.expanded_bounds(),
        Primitive::Image(i) => i.bounds(),
        Primitive::Path(p) => p.bounds(),
        Primitive::Callback(c) => c.bounds(),
    }
}

fn upload(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    cache: &[Instance],
    range: Range<usize>,
    _staging: &mut StagingRingBelt,
) -> u64 {
    let offset = (range.start * size_of::<Instance>()) as u64;
    let bytes = bytemuck::cast_slice(&cache[range]);
    queue.write_buffer(buffer, offset, bytes);
    bytes.len() as u64
}

#[cfg(test)]
#[path = "quads_tests.rs"]
mod tests;
