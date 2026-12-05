//! GPU texture upload and byte-budgeted LRU residency backing for `QuadRenderer`.

use std::sync::{Arc, Weak};

use apex_scene::{Bitmap, BitmapFormat};

use crate::GpuError;
use crate::residency::{DEFAULT_TEXTURE_BUDGET_BYTES, ResidencyCache, TextureResidencyStats};

const MASK_WIDTH: u32 = 512;
const MASK_HEIGHT: u32 = 128;
const MASK_LAYERS: u32 = 256;
const MASK_LAYER_RESERVE: usize = 24;

enum ResidentTexture {
    Shared { layer: u32, _lease: Arc<()> },
    Dedicated(wgpu::BindGroup),
}

pub(super) struct Textures {
    layout: wgpu::BindGroupLayout,
    mask_array: wgpu::Texture,
    shared: wgpu::BindGroup,
    layers: Vec<Weak<()>>,
    cache: ResidencyCache<ResidentTexture>,
    frame_seq: u64,
    completed_frame: u64,
}

impl Textures {
    pub(super) fn new(device: &wgpu::Device, layout: wgpu::BindGroupLayout) -> Self {
        let count = MASK_LAYERS.min(device.limits().max_texture_array_layers);
        let mask_array = texture(
            device,
            wgpu::TextureFormat::R8Unorm,
            MASK_WIDTH,
            MASK_HEIGHT,
            count,
        );
        Self {
            shared: binding(device, &layout, &mask_array),
            mask_array,
            layers: (0..count).map(|_| Weak::new()).collect(),
            layout,
            cache: ResidencyCache::new(DEFAULT_TEXTURE_BUDGET_BYTES),
            frame_seq: 0,
            completed_frame: 0,
        }
    }

    pub(super) fn begin(&mut self, frame_seq: u64) {
        self.frame_seq = frame_seq;
        self.cache.begin_frame(frame_seq);
        let free = self
            .layers
            .iter()
            .filter(|slot| slot.strong_count() == 0)
            .count();
        let reserve = MASK_LAYER_RESERVE.min(self.layers.len());
        // Reuse only completed layers, and keep recent pages warm for changing labels.
        if free < reserve {
            self.cache.evict_completed_matching(
                self.completed_frame.min(frame_seq.saturating_sub(4)),
                reserve - free,
                |texture| matches!(texture, ResidentTexture::Shared { .. }),
            );
        }
    }

    pub(super) fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bitmap: &Bitmap,
    ) -> Result<u64, GpuError> {
        let layout = &self.layout;
        let layers = &mut self.layers;
        let mask_array = &self.mask_array;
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
            // shortcut: large images or a full mask array keep their own binding; grow only if profiling shows sustained misses.
            if bitmap.format() == BitmapFormat::Mask8
                && *size.width() <= MASK_WIDTH
                && *size.height() <= MASK_HEIGHT
                && let Some((index, slot)) = layers
                    .iter_mut()
                    .enumerate()
                    .find(|(_, slot)| slot.strong_count() == 0)
            {
                let layer = index as u32;
                let lease = Arc::new(());
                *slot = Arc::downgrade(&lease);
                upload(queue, mask_array, layer, bitmap);
                return Ok(ResidentTexture::Shared {
                    layer,
                    _lease: lease,
                });
            }
            let tex = texture(device, format, *size.width(), *size.height(), 1);
            upload(queue, &tex, 0, bitmap);
            Ok(ResidentTexture::Dedicated(binding(device, layout, &tex)))
        })?;
        Ok(uploaded)
    }

    pub(super) fn end(&mut self) {
        self.cache.end_frame(self.frame_seq);
    }

    pub(super) fn retire_completed(&mut self, completed_frame: u64) {
        self.completed_frame = self.completed_frame.max(completed_frame);
        self.cache.retire_completed(completed_frame);
    }

    pub(super) fn stats(&self) -> TextureResidencyStats {
        self.cache.stats()
    }

    pub(super) fn layer(&self, bitmap: &Bitmap) -> Option<u32> {
        match self.cache.get(bitmap) {
            Some(ResidentTexture::Shared { layer, .. }) => Some(*layer),
            _ => None,
        }
    }

    pub(super) fn binding(&self, bitmap: Option<&Bitmap>) -> &wgpu::BindGroup {
        match bitmap.and_then(|asset| self.cache.get(asset)) {
            Some(ResidentTexture::Dedicated(group)) => group,
            _ => &self.shared,
        }
    }
}

fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, layer: u32, bitmap: &Bitmap) {
    let size = bitmap.size();
    let mut target = texture.as_image_copy();
    target.origin.z = layer;
    queue.write_texture(
        target,
        bitmap.bytes(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(*size.width() * bitmap.format().bytes_per_pixel()),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: *size.width(),
            height: *size.height(),
            depth_or_array_layers: 1,
        },
    );
}

fn texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    layers: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Apex bitmap"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: layers,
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
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Apex bitmap page"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&view),
        }],
    })
}

#[cfg(test)]
#[path = "textures_tests.rs"]
mod tests;
