use std::ops::Range;

use apex_core::PhysicalSize;
use apex_scene::{Fill, PaintItem};
use bytemuck::{Pod, Zeroable};

use crate::GpuError;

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
        let quad = item.quad;
        let (top, bottom) = match quad.fill() {
            Fill::Solid(color) => (color, color),
            Fill::Vertical { top, bottom } => (top, bottom),
        };
        Self {
            bounds: quad.bounds().edges(),
            clip: item
                .clip
                .map_or([-f32::MAX, -f32::MAX, f32::MAX, f32::MAX], |clip| {
                    clip.edges()
                }),
            top: top.linear_premultiplied(),
            bottom: bottom.linear_premultiplied(),
            shape: [quad.radius(), quad.feather(), 0.0, 0.0],
        }
    }
}

pub(super) struct QuadRenderer {
    pipeline: wgpu::RenderPipeline,
    viewport: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    buffer: Option<wgpu::Buffer>,
    cache: Vec<Instance>,
    batches: Vec<Range<u32>>,
    last_viewport: Option<(PhysicalSize, f32)>,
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
        Self {
            pipeline,
            viewport,
            bindings,
            buffer: None,
            cache: Vec::new(),
            batches: Vec::new(),
            last_viewport: None,
        }
    }

    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: PhysicalSize,
        scale: f32,
        items: &[PaintItem],
    ) -> Result<u64, GpuError> {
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
                bytemuck::bytes_of(&[size.width as f32, size.height as f32, scale, 0.0]),
            );
            self.last_viewport = Some((size, scale));
        }
        self.batches.clear();
        if items.is_empty() {
            return Ok(0);
        }
        let required = items.len() as u64 * stride;
        let reallocate = self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.size() < required);
        if reallocate {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Apex quad instances"),
                size: (items.len() as u64).next_power_of_two().min(limit) * stride,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let Some(buffer) = &self.buffer else {
            return Ok(0);
        };
        let mut start = None;
        let mut uploaded = 0;
        let mut previous = None;
        let old_len = self.cache.len();
        self.cache.resize(items.len(), Instance::zeroed());
        for (i, item) in items.iter().enumerate() {
            // Quad draws all use the same pipeline, no atlas, and premultiplied source-over.
            let key = (item.layer, item.clip);
            if previous == Some(key)
                && let Some(last) = self.batches.last_mut()
            {
                last.end += 1;
            } else {
                self.batches.push(i as u32..i as u32 + 1);
                previous = Some(key);
            }
            let next = Instance::from(item);
            if reallocate || i >= old_len || self.cache[i] != next {
                self.cache[i] = next;
                start.get_or_insert(i);
            } else if let Some(start) = start.take() {
                uploaded += upload(queue, buffer, &self.cache, start..i);
            }
        }
        if let Some(start) = start {
            uploaded += upload(queue, buffer, &self.cache, start..items.len());
        }
        Ok(uploaded)
    }

    pub(super) fn encode(&self, pass: &mut wgpu::RenderPass<'_>) -> u32 {
        let Some(buffer) = &self.buffer else { return 0 };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        for batch in &self.batches {
            pass.draw(0..6, batch.clone());
        }
        self.batches.len() as u32
    }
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
