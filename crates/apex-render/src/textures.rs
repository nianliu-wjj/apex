use std::collections::HashMap;
use std::collections::hash_map::Entry;

use apex_scene::{Bitmap, BitmapFormat};

use crate::GpuError;

pub(super) struct Textures {
    layout: wgpu::BindGroupLayout,
    empty: wgpu::BindGroup,
    assets: HashMap<Bitmap, (wgpu::BindGroup, bool)>,
}

impl Textures {
    pub(super) fn new(device: &wgpu::Device, layout: wgpu::BindGroupLayout) -> Self {
        let texture = texture(device, wgpu::TextureFormat::R8Unorm, 1, 1);
        Self {
            empty: binding(device, &layout, &texture),
            layout,
            assets: HashMap::new(),
        }
    }

    pub(super) fn begin(&mut self) {
        for (_, used) in self.assets.values_mut() {
            *used = false;
        }
    }

    pub(super) fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bitmap: &Bitmap,
    ) -> Result<u64, GpuError> {
        match self.assets.entry(bitmap.clone()) {
            Entry::Occupied(mut asset) => {
                asset.get_mut().1 = true;
                Ok(0)
            }
            Entry::Vacant(asset) => {
                let size = bitmap.size();
                let limit = device.limits().max_texture_dimension_2d;
                if size.width > limit || size.height > limit {
                    return Err(GpuError::BitmapExtent(size, limit));
                }
                let format = match bitmap.format() {
                    BitmapFormat::Rgba8Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
                    BitmapFormat::Mask8 => wgpu::TextureFormat::R8Unorm,
                };
                let texture = texture(device, format, size.width, size.height);
                queue.write_texture(
                    texture.as_image_copy(),
                    bitmap.bytes(),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(size.width * bitmap.format().bytes_per_pixel()),
                        rows_per_image: None,
                    },
                    texture.size(),
                );
                asset.insert((binding(device, &self.layout, &texture), true));
                Ok(bitmap.bytes().len() as u64)
            }
        }
    }

    pub(super) fn end(&mut self) {
        // shortcut: keep only the active frame's textures until a GPU residency budget is measured.
        self.assets.retain(|_, (_, used)| *used);
    }

    pub(super) fn binding(&self, bitmap: Option<&Bitmap>) -> &wgpu::BindGroup {
        bitmap
            .and_then(|asset| self.assets.get(asset))
            .map_or(&self.empty, |(group, _)| group)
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
