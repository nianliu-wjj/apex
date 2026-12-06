//! Offscreen layer compositor wiring `LayerSpec` opacity, 16 `BlendMode`s, and bounded
//! offscreen slot pools (<= 8 layers, <= 4096 px per axis) into GPU and deterministic CPU backends.

use apex_core::PhysicalSize;
use apex_scene::{BlendMode, LayerSpec, MAX_OFFSCREEN_LAYERS};

/// Maximum width or height supported by an offscreen compositing texture bucket.
pub const MAX_OFFSCREEN_EXTENT: u32 = 4096;

/// Maps any of the 16 [`BlendMode`] variants to a compatible [`wgpu::BlendState`].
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

/// Opaque lease for an offscreen compositing texture bucket inside [`Compositor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OffscreenSlot(usize);

/// Offscreen layer pool & deterministic CPU/GPU blend compositor.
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

    /// Composites `src` (`0x00RRGGBB`) onto `dst` (`0x00RRGGBB`) using `spec` opacity and blend mode.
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
            let [br, bg, bb] = [
                blend_channel(dr, sr, spec.blend()),
                blend_channel(dg, sg, spec.blend()),
                blend_channel(db, sb, spec.blend()),
            ];
            let or = (dr + (br - dr) * alpha).clamp(0.0, 1.0);
            let og = (dg + (bg - dg) * alpha).clamp(0.0, 1.0);
            let ob = (db + (bb - db) * alpha).clamp(0.0, 1.0);
            dst[i] = (((or * 255.0).round() as u32) << 16)
                | (((og * 255.0).round() as u32) << 8)
                | ((ob * 255.0).round() as u32);
        }
    }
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
