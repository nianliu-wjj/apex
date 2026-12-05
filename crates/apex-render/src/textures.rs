//! GPU texture upload and byte-budgeted LRU residency backing for `QuadRenderer`.

use apex_scene::{Bitmap, BitmapFormat};

use crate::GpuError;
use crate::residency::{DEFAULT_TEXTURE_BUDGET_BYTES, ResidencyCache, TextureResidencyStats};

pub(super) struct Textures {
    layout: wgpu::BindGroupLayout,
    empty: wgpu::BindGroup,
    cache: ResidencyCache<wgpu::BindGroup>,
    frame_seq: u64,
}

impl Textures {
    pub(super) fn new(device: &wgpu::Device, layout: wgpu::BindGroupLayout) -> Self {
        let texture = texture(device, wgpu::TextureFormat::R8Unorm, 1, 1);
        Self {
            empty: binding(device, &layout, &texture),
            layout,
            cache: ResidencyCache::new(DEFAULT_TEXTURE_BUDGET_BYTES),
            frame_seq: 0,
        }
    }

    pub(super) fn begin(&mut self, frame_seq: u64) {
        self.frame_seq = frame_seq;
        self.cache.begin_frame(frame_seq);
    }

    pub(super) fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bitmap: &Bitmap,
    ) -> Result<u64, GpuError> {
        let layout = &self.layout;
        let (_hit, uploaded) = self.cache.ensure(bitmap, self.frame_seq, || {
            let size = bitmap.size();
            let limit = device.limits().max_texture_dimension_2d;
            if *size.width() > limit || *size.height() > limit {
                return Err(GpuError::BitmapExtent(size, limit));
            }
            let format = match bitmap.format() {
                BitmapFormat::Rgba8Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
                BitmapFormat::Mask8 => wgpu::TextureFormat::R8Unorm,
            };
            let tex = texture(device, format, *size.width(), *size.height());
            queue.write_texture(
                tex.as_image_copy(),
                bitmap.bytes(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(*size.width() * bitmap.format().bytes_per_pixel()),
                    rows_per_image: None,
                },
                tex.size(),
            );
            Ok(binding(device, layout, &tex))
        })?;
        Ok(uploaded)
    }

    pub(super) fn end(&mut self) {
        self.cache.end_frame(self.frame_seq);
    }

    pub(super) fn retire_completed(&mut self, completed_frame: u64) {
        self.cache.retire_completed(completed_frame);
    }

    pub(super) fn stats(&self) -> TextureResidencyStats {
        self.cache.stats()
    }

    pub(super) fn binding(&self, bitmap: Option<&Bitmap>) -> &wgpu::BindGroup {
        bitmap
            .and_then(|asset| self.cache.get(asset))
            .map_or(&self.empty, |group| group)
    }
}

fn texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Apex bitmap"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn binding(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Apex bitmap page"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&view),
        }],
    })
}
