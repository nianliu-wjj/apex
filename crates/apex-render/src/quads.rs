use std::ops::Range;

use apex_core::PhysicalSize;
use apex_scene::{Bitmap, BitmapFormat, Fill, PaintItem, Primitive};
use bytemuck::{Pod, Zeroable};

use crate::textures::Textures;
use crate::{GpuError, GpuFrame};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct Instance {
    bounds: [f32; 4],
    clip: [f32; 4],
    top: [f32; 4],
    bottom: [f32; 4],
    shape: [f32; 4],
}

impl From<&PaintItem> for Instance {
    fn from(item: &PaintItem) -> Self {
        let (bounds, top, bottom, shape) = match item.draw() {
            Primitive::Quad(quad) => {
                let (top, bottom) = match quad.fill() {
                    Fill::Solid(color) => (color, color),
                    Fill::Vertical { top, bottom } => (top, bottom),
                };
                (
                    quad.bounds(),
                    top.linear_premultiplied(),
                    bottom.linear_premultiplied(),
                    [quad.radius(), quad.feather(), 0.0, 0.0],
                )
            }
            Primitive::Shadow(shadow) => {
                let quad = shadow.to_analytic_quad();
                let color = shadow.color().linear_premultiplied();
                (
                    quad.bounds(),
                    color,
                    color,
                    [quad.radius(), quad.feather(), 0.0, 0.0],
                )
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
    bindings: wgpu::BindGroup,
    buffer: Option<wgpu::Buffer>,
    cache: Vec<Instance>,
    visible: Vec<usize>,
    batches: Vec<(Range<u32>, Option<Bitmap>)>,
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
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Apex viewport bindings"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: viewport.as_entire_binding(),
            }],
        });
        let textures = Textures::new(device, pipeline.get_bind_group_layout(1));
        Self {
            textures,
            pipeline,
            viewport,
            bindings,
            buffer: None,
            cache: Vec::new(),
            visible: Vec::new(),
            batches: Vec::new(),
            last_viewport: None,
            frame_seq: 0,
        }
    }

    pub(super) fn retire_completed(&mut self, completed_frame: u64) {
        self.textures.retire_completed(completed_frame);
    }

    pub(super) fn residency_stats(&self) -> crate::TextureResidencyStats {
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
        let limit = (device.limits().max_buffer_size / stride).min(u64::from(u32::MAX));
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
        let mut start = None;
        let mut previous_bitmap = None;
        let old_len = self.cache.len();
        self.cache.resize(count, Instance::zeroed());
        for (i, &index) in self.visible.iter().enumerate() {
            let item = &items[index];
            let bitmap = match item.draw() {
                Primitive::Quad(_)
                | Primitive::Shadow(_)
                | Primitive::Path(_)
                | Primitive::Callback(_) => None,
                Primitive::Image(image) => Some(image.bitmap()),
            };
            if let Some(bitmap) = bitmap.filter(|_| bitmap != previous_bitmap) {
                let added = self.textures.ensure(device, queue, bitmap)?;
                frame.set_texture_upload_bytes(*frame.texture_upload_bytes() + added);
            }
            previous_bitmap = bitmap;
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
            let mut next = Instance::from(item);
            next.shape[3] = layer.unwrap_or(0) as f32;
            if reallocate || i >= old_len || self.cache[i] != next {
                self.cache[i] = next;
                start.get_or_insert(i);
            } else if let Some(start) = start.take() {
                let uploaded = upload(queue, buffer, &self.cache, start..i);
                frame.set_instance_upload_bytes(*frame.instance_upload_bytes() + uploaded);
            }
        }
        if let Some(start) = start {
            let uploaded = upload(queue, buffer, &self.cache, start..count);
            frame.set_instance_upload_bytes(*frame.instance_upload_bytes() + uploaded);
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

fn upload(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    cache: &[Instance],
    range: Range<usize>,
) -> u64 {
    let offset = (range.start * size_of::<Instance>()) as u64;
    let bytes = bytemuck::cast_slice(&cache[range]);
    queue.write_buffer(buffer, offset, bytes);
    bytes.len() as u64
}

#[cfg(test)]
#[path = "quads_tests.rs"]
mod tests;
