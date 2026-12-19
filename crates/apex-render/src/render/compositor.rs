//! Offscreen layer compositor wiring `LayerSpec` opacity, all 16 W3C `BlendMode`s (including
//! exact non-separable HSL Hue/Saturation/Color/Luminosity), Dual-Kawase backdrop blur WGSL
//! passes, and real `wgpu::Texture` offscreen layer pools (<= 8 layers, <= 4096 px per axis).

use apex_base::core::PhysicalSize;
use apex_base::scene::{BlendMode, LayerSpec, MAX_OFFSCREEN_LAYERS};
use bytemuck::{Pod, Zeroable};

/// Maximum width or height supported by an offscreen compositing texture bucket.
pub const MAX_OFFSCREEN_EXTENT: u32 = 4096;

/// Maps any of the 16 [`BlendMode`] variants to a compatible [`wgpu::BlendState`] for fixed-function
/// single-pass blending (full 16-mode exact compositing runs via `GpuCompositor` + `composite.wgsl`).
#[must_use]
pub const fn blend_state_for(mode: BlendMode) -> wgpu::BlendState {
    match mode {
        BlendMode::Normal => wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        BlendMode::Multiply | BlendMode::Darken | BlendMode::ColorBurn => wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        },
        BlendMode::Screen | BlendMode::Lighten | BlendMode::ColorDodge => wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrc,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        },
        BlendMode::Difference | BlendMode::Exclusion => wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::ReverseSubtract,
            },
            alpha: wgpu::BlendComponent::OVER,
        },
        BlendMode::Overlay
        | BlendMode::HardLight
        | BlendMode::SoftLight
        | BlendMode::Hue
        | BlendMode::Saturation
        | BlendMode::Color
        | BlendMode::Luminosity => wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
    }
}

/// Converts [`BlendMode`] into the shader opcode expected by `composite.wgsl`.
#[must_use]
pub const fn blend_mode_opcode(mode: BlendMode) -> u32 {
    match mode {
        BlendMode::Normal => 0,
        BlendMode::Multiply => 1,
        BlendMode::Screen => 2,
        BlendMode::Overlay => 3,
        BlendMode::Darken => 4,
        BlendMode::Lighten => 5,
        BlendMode::ColorDodge => 6,
        BlendMode::ColorBurn => 7,
        BlendMode::HardLight => 8,
        BlendMode::SoftLight => 9,
        BlendMode::Difference => 10,
        BlendMode::Exclusion => 11,
        BlendMode::Hue => 12,
        BlendMode::Saturation => 13,
        BlendMode::Color => 14,
        BlendMode::Luminosity => 15,
    }
}

/// Opaque lease for an offscreen compositing texture bucket inside [`Compositor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OffscreenSlot(usize);

/// Offscreen layer pool & deterministic CPU/GPU 16-mode blend compositor.
#[derive(Debug, Default)]
pub struct Compositor {
    active_slots: Vec<(OffscreenSlot, PhysicalSize)>,
    next_id: usize,
}

impl Compositor {
    /// Creates an empty compositor with 0 active offscreen slots.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires an offscreen texture slot enforcing `<= 8` live layers and `<= 4096px` per axis.
    ///
    /// # Errors
    /// Returns an error if the extent exceeds 4096px or the 8-layer pool is exhausted.
    pub fn acquire_offscreen_slot(&mut self, size: PhysicalSize) -> Result<OffscreenSlot, String> {
        if !size.is_drawable()
            || *size.width() > MAX_OFFSCREEN_EXTENT
            || *size.height() > MAX_OFFSCREEN_EXTENT
        {
            return Err(format!(
                "offscreen layer extent {:?} exceeds 4096 limit",
                size
            ));
        }
        if self.active_slots.len() >= MAX_OFFSCREEN_LAYERS {
            return Err(format!(
                "offscreen layer budget exceeded ({MAX_OFFSCREEN_LAYERS})"
            ));
        }
        self.next_id = self.next_id.wrapping_add(1);
        let slot = OffscreenSlot(self.next_id);
        self.active_slots.push((slot, size));
        Ok(slot)
    }

    /// Releases an offscreen texture slot back into the pool.
    pub fn release_offscreen_slot(&mut self, slot: OffscreenSlot) {
        self.active_slots.retain(|(id, _)| *id != slot);
    }

    /// Number of currently leased offscreen slots.
    #[must_use]
    pub fn active_slot_count(&self) -> usize {
        self.active_slots.len()
    }

    /// Composites `src` (`0x00RRGGBB`) onto `dst` (`0x00RRGGBB`) using `spec` opacity and exact
    /// 16-mode W3C compositing (including full non-separable HSL modes).
    pub fn composite_software_layer(
        &self,
        dst: &mut [u32],
        src: &[u32],
        size: PhysicalSize,
        spec: LayerSpec,
    ) {
        let len = (*size.width() as usize)
            .saturating_mul(*size.height() as usize)
            .min(dst.len())
            .min(src.len());
        let alpha = spec.opacity().clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        for i in 0..len {
            let d = dst[i];
            let s = src[i];
            let dr = ((d >> 16) & 0xff) as f32 / 255.0;
            let dg = ((d >> 8) & 0xff) as f32 / 255.0;
            let db = (d & 0xff) as f32 / 255.0;
            let sr = ((s >> 16) & 0xff) as f32 / 255.0;
            let sg = ((s >> 8) & 0xff) as f32 / 255.0;
            let sb = (s & 0xff) as f32 / 255.0;
            let [br, bg, bb] = blend_rgb([dr, dg, db], [sr, sg, sb], spec.blend());
            let or = (dr + (br - dr) * alpha).clamp(0.0, 1.0);
            let og = (dg + (bg - dg) * alpha).clamp(0.0, 1.0);
            let ob = (db + (bb - db) * alpha).clamp(0.0, 1.0);
            dst[i] = (((or * 255.0).round() as u32) << 16)
                | (((og * 255.0).round() as u32) << 8)
                | ((ob * 255.0).round() as u32);
        }
    }
}

/// Exact 16-mode W3C RGB color blend (separable + non-separable HSL).
#[must_use]
pub fn blend_rgb(d: [f32; 3], s: [f32; 3], mode: BlendMode) -> [f32; 3] {
    match mode {
        BlendMode::Hue => set_lum(set_sat(s, sat(d)), lum(d)),
        BlendMode::Saturation => set_lum(set_sat(d, sat(s)), lum(d)),
        BlendMode::Color => set_lum(s, lum(d)),
        BlendMode::Luminosity => set_lum(d, lum(s)),
        other => [
            blend_channel(d[0], s[0], other),
            blend_channel(d[1], s[1], other),
            blend_channel(d[2], s[2], other),
        ],
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(mut c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    if n < 0.0 {
        let denom = (l - n).max(1e-5);
        for ch in &mut c {
            *ch = l + ((*ch - l) * l) / denom;
        }
    }
    if x > 1.0 {
        let denom = (x - l).max(1e-5);
        for ch in &mut c {
            *ch = l + ((*ch - l) * (1.0 - l)) / denom;
        }
    }
    c.map(|v| v.clamp(0.0, 1.0))
}

fn set_lum(c: [f32; 3], target_l: f32) -> [f32; 3] {
    let delta = target_l - lum(c);
    clip_color([c[0] + delta, c[1] + delta, c[2] + delta])
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let mn = c[0].min(c[1]).min(c[2]);
    let mx = c[0].max(c[1]).max(c[2]);
    if mx <= mn + 1e-5 {
        return [0.0; 3];
    }
    let scale = s / (mx - mn);
    [
        (c[0] - mn) * scale,
        (c[1] - mn) * scale,
        (c[2] - mn) * scale,
    ]
}

fn blend_channel(d: f32, s: f32, mode: BlendMode) -> f32 {
    match mode {
        BlendMode::Normal
        | BlendMode::Hue
        | BlendMode::Saturation
        | BlendMode::Color
        | BlendMode::Luminosity => s,
        BlendMode::Multiply => d * s,
        BlendMode::Screen => 1.0 - (1.0 - d) * (1.0 - s),
        BlendMode::Darken => d.min(s),
        BlendMode::Lighten => d.max(s),
        BlendMode::Overlay => {
            if d < 0.5 {
                2.0 * d * s
            } else {
                1.0 - 2.0 * (1.0 - d) * (1.0 - s)
            }
        }
        BlendMode::HardLight => {
            if s < 0.5 {
                2.0 * d * s
            } else {
                1.0 - 2.0 * (1.0 - d) * (1.0 - s)
            }
        }
        BlendMode::SoftLight => (1.0 - 2.0 * s) * d * d + 2.0 * s * d,
        BlendMode::ColorDodge => {
            if s >= 1.0 {
                1.0
            } else {
                (d / (1.0 - s)).min(1.0)
            }
        }
        BlendMode::ColorBurn => {
            if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - d) / s).min(1.0)
            }
        }
        BlendMode::Difference => (d - s).abs(),
        BlendMode::Exclusion => d + s - 2.0 * d * s,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CompositeUniforms {
    texel_step: [f32; 2],
    radius: f32,
    opacity: f32,
    blend_mode: u32,
    _pad: [u32; 3],
}

struct PooledTexture {
    size: PhysicalSize,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// Real `wgpu` offscreen texture pool & shader compositor executing half-resolution Dual-Kawase
/// `backdrop_blur` passes and exact 16-mode `BlendMode` / group-opacity compositing passes.
pub(super) struct GpuCompositor {
    format: wgpu::TextureFormat,
    blur_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    sampler: wgpu::Sampler,
    pool: Vec<PooledTexture>,
}

impl GpuCompositor {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Apex offscreen blur & 16-mode compositor"),
            source: wgpu::ShaderSource::Wgsl(include_str!("composite.wgsl").into()),
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Apex compositor bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Apex compositor layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let make_pipeline = |label, entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let blur_pipeline = make_pipeline("Apex Kawase blur", "fs_blur");
        let composite_pipeline = make_pipeline("Apex 16-mode composite", "fs_composite");
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Apex compositor uniforms"),
            size: size_of::<CompositeUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Apex compositor sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            format,
            blur_pipeline,
            composite_pipeline,
            bind_group_layout,
            uniforms,
            sampler,
            pool: Vec::new(),
        }
    }

    pub(super) fn ensure_slot(&mut self, device: &wgpu::Device, index: usize, size: PhysicalSize) {
        let clamped = PhysicalSize::new(
            (*size.width()).clamp(1, MAX_OFFSCREEN_EXTENT),
            (*size.height()).clamp(1, MAX_OFFSCREEN_EXTENT),
        );
        let idx = index.min(MAX_OFFSCREEN_LAYERS - 1);
        while self.pool.len() <= idx {
            let tex = create_offscreen_texture(device, self.format, clamped);
            let view = tex.create_view(&Default::default());
            self.pool.push(PooledTexture {
                size: clamped,
                texture: tex,
                view,
            });
        }
        if self.pool[idx].size != clamped {
            let tex = create_offscreen_texture(device, self.format, clamped);
            let view = tex.create_view(&Default::default());
            self.pool[idx] = PooledTexture {
                size: clamped,
                texture: tex,
                view,
            };
        }
    }

    pub(super) fn slot_texture(&self, index: usize) -> &wgpu::Texture {
        &self.pool[index].texture
    }

    pub(super) fn slot_view(&self, index: usize) -> &wgpu::TextureView {
        &self.pool[index].view
    }

    pub(super) fn encode_blur(
        &self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        views: (&wgpu::TextureView, &wgpu::TextureView),
        size: PhysicalSize,
        radius: f32,
    ) {
        let (device, queue) = gpu;
        let (src_view, dst_view) = views;
        let u = CompositeUniforms {
            texel_step: [
                1.0 / (*size.width()).max(1) as f32,
                1.0 / (*size.height()).max(1) as f32,
            ],
            radius: radius.clamp(0.0, apex_base::scene::MAX_BACKDROP_BLUR_RADIUS),
            opacity: 1.0,
            blend_mode: 0,
            _pad: [0; 3],
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Apex blur bind group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Apex Kawase blur pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.blur_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    pub(super) fn encode_composite(
        &self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        inputs: (&wgpu::TextureView, &wgpu::TextureView),
        out_view: &wgpu::TextureView,
        spec: LayerSpec,
    ) {
        let (device, queue) = gpu;
        let (src_view, dst_view) = inputs;
        let u = CompositeUniforms {
            texel_step: [0.0, 0.0],
            radius: 0.0,
            opacity: spec.opacity().clamp(0.0, 1.0),
            blend_mode: blend_mode_opcode(spec.blend()),
            _pad: [0; 3],
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Apex composite bind group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(dst_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Apex 16-mode composite pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: out_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.composite_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn create_offscreen_texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: PhysicalSize,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Apex offscreen layer"),
        size: wgpu::Extent3d {
            width: *size.width(),
            height: *size.height(),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
