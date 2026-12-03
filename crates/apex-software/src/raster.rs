use std::sync::LazyLock;

use apex_core::{Color, PhysicalSize};
use apex_scene::{Fill, PaintItem};

static DECODE: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|byte| {
        Color {
            red: byte as u8,
            ..Color::default()
        }
        .linear_rgb()[0] as f32
    })
});

pub(super) fn draw(pixels: &mut [u32], size: PhysicalSize, scale: f32, items: &[PaintItem]) {
    let extent = [size.width as f32, size.height as f32];
    let stride = size.width as usize;
    for item in items {
        let quad = item.quad;
        let [l, t, r, b] = quad.bounds().edges();
        let aa = 0.5 / scale;
        let feather = quad.feather();
        let pad = aa + feather;
        let [cl, ct, cr, cb] = item.clip.map_or(
            [
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::INFINITY,
            ],
            |clip| clip.edges(),
        );
        let x0 = ((l - pad).max(cl) * scale).floor().clamp(0.0, extent[0]) as usize;
        let x1 = ((r + pad).min(cr) * scale).ceil().clamp(0.0, extent[0]) as usize;
        let y0 = ((t - pad).max(ct) * scale).floor().clamp(0.0, extent[1]) as usize;
        let y1 = ((b + pad).min(cb) * scale).ceil().clamp(0.0, extent[1]) as usize;
        let (top, bottom, solid) = match quad.fill() {
            Fill::Solid(color) => (
                color.linear_premultiplied(),
                None,
                (color.alpha == 255).then(|| color.color.rgb32()),
            ),
            Fill::Vertical { top, bottom } => (
                top.linear_premultiplied(),
                Some(bottom.linear_premultiplied()),
                None,
            ),
        };
        let [w, h] = quad.bounds().size();
        let radius = quad.radius();
        for y in y0..y1 {
            let py = (y as f32 + 0.5) / scale;
            if !(ct..cb).contains(&py) {
                continue;
            }
            let u = ((py - t) / h).clamp(0.0, 1.0);
            let color = bottom.map_or(top, |bottom| {
                std::array::from_fn(|i| top[i] + u * (bottom[i] - top[i]))
            });
            for x in x0..x1 {
                let px = (x as f32 + 0.5) / scale;
                if !(cl..cr).contains(&px) {
                    continue;
                }
                let qx = ((px - l) - w * 0.5).abs() - w * 0.5 + radius;
                let qy = ((py - t) - h * 0.5).abs() - h * 0.5 + radius;
                let distance = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
                let coverage = ((aa + feather - distance) / (2.0 * aa + feather)).clamp(0.0, 1.0);
                if coverage > 0.0 {
                    let pixel = &mut pixels[y * stride + x];
                    *pixel = match solid {
                        Some(packed) if coverage >= 1.0 => packed,
                        _ => blend(*pixel, color, coverage),
                    };
                }
            }
        }
    }
}

fn blend(dst: u32, src: [f32; 4], coverage: f32) -> u32 {
    let inverse_alpha = 1.0 - src[3] * coverage;
    let mut result = 0;
    for (shift, src) in [16, 8, 0].into_iter().zip(src) {
        let dst_channel = DECODE[((dst >> shift) & 255) as usize];
        let linear = src * coverage + dst_channel * inverse_alpha;
        let encoded = if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        result |= ((encoded * 255.0).round().clamp(0.0, 255.0) as u32) << shift;
    }
    result
}
