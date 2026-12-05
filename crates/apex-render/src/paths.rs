//! GPU triangulated vector path renderer consuming [`apex_scene::PathPrim::triangles`] (#76).

use apex_core::PhysicalSize;
use apex_scene::{PaintItem, Primitive};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct PathVertex {
    pos: [f32; 2],
    color: [f32; 4],
    clip: [f32; 4],
}

/// Renders arbitrary triangulated polygon paths directly on the GPU via `TriangleList`.
pub(super) struct PathRenderer {
    pipeline: wgpu::RenderPipeline,
    viewport: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    vertex_buffer: Option<wgpu::Buffer>,
    vertices: Vec<PathVertex>,
    last_viewport: Option<(PhysicalSize, f32)>,
}

impl PathRenderer {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Apex GPU vector paths"),
            source: wgpu::ShaderSource::Wgsl(include_str!("path.wgsl").into()),
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Apex path triangles"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: size_of::<PathVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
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
            label: Some("Apex path viewport"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Apex path viewport bindings"),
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
            vertex_buffer: None,
            vertices: Vec::new(),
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
    ) -> u64 {
        self.vertices.clear();
        for item in items {
            let Primitive::Path(path) = item.draw() else {
                continue;
            };
            let color = path.fill().linear_premultiplied();
            let clip = item
                .clip()
                .map_or([-f32::MAX, -f32::MAX, f32::MAX, f32::MAX], |c| c.edges());
            for [a, b, c] in path.triangles() {
                self.vertices.push(PathVertex {
                    pos: a,
                    color,
                    clip,
                });
                self.vertices.push(PathVertex {
                    pos: b,
                    color,
                    clip,
                });
                self.vertices.push(PathVertex {
                    pos: c,
                    color,
                    clip,
                });
            }
        }
        if self.vertices.is_empty() {
            return 0;
        }
        if self.last_viewport != Some((size, scale)) {
            queue.write_buffer(
                &self.viewport,
                0,
                bytemuck::bytes_of(&[*size.width() as f32, *size.height() as f32, scale, 0.0]),
            );
            self.last_viewport = Some((size, scale));
        }
        let bytes = bytemuck::cast_slice(&self.vertices);
        let required = bytes.len() as u64;
        if self
            .vertex_buffer
            .as_ref()
            .is_none_or(|buf| buf.size() < required)
        {
            self.vertex_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Apex GPU path vertices"),
                size: required.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buf) = &self.vertex_buffer {
            queue.write_buffer(buf, 0, bytes);
            required
        } else {
            0
        }
    }

    pub(super) fn encode(&self, pass: &mut wgpu::RenderPass<'_>) -> u32 {
        let Some(buf) = &self.vertex_buffer else {
            return 0;
        };
        if self.vertices.is_empty() {
            return 0;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.set_vertex_buffer(0, buf.slice(..));
        pass.draw(0..self.vertices.len() as u32, 0..1);
        1
    }
}
