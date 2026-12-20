use std::ops::Range;
use std::sync::LazyLock;

use apex_base::core::{Color, PhysicalSize, Point};
use apex_base::scene::{
    BitmapFormat, BlendMode, Fill, ImageQuad, LayerSpec, PaintItem, PathPrim, Primitive, ShadowQuad,
};

static DECODE: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|byte| Color::rgb(byte as u8, 0, 0).linear_rgb()[0] as f32)
});

const ENCODE_STEPS: usize = 4096;
static ENCODE: LazyLock<([u8; ENCODE_STEPS], [f32; 256])> = LazyLock::new(|| {
    let ramp = std::array::from_fn(|i| encode_reference(i as f32 / ENCODE_STEPS as f32));
    let mut next = [f32::INFINITY; 256];
    // Each bucket spans at most one byte transition. Locate it at the exact f32 boundary.
    for (value, threshold) in next[..255].iter_mut().enumerate() {
        let (mut lo, mut hi) = (0, 1.0_f32.to_bits());
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if usize::from(encode_reference(f32::from_bits(mid))) > value {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        *threshold = f32::from_bits(hi);
    }
    (ramp, next)
});

fn encode_reference(linear: f32) -> u8 {
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

fn encode_byte(linear: f32) -> u8 {
    let (ramp, next) = &*ENCODE;
    let bucket = ((linear * ENCODE_STEPS as f32) as usize).min(ENCODE_STEPS - 1);
    let base = ramp[bucket];
    base.saturating_add(u8::from(linear >= next[usize::from(base)]))
}

/// Perceptual text coverage gamma correction LUT (`cpui.render.gamma-lut`, γ ≈ 1.43).
static TEXT_GAMMA_LUT: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|byte| (byte as f32 / 255.0).powf(1.0 / 1.43).clamp(0.0, 1.0))
});

/// Evaluates the perceptual text coverage gamma correction LUT for an 8-bit glyph mask sample.
#[must_use]
pub fn text_gamma_lut(alpha: u8) -> f32 {
    TEXT_GAMMA_LUT[usize::from(alpha)]
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() <= f32::EPSILON {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn corner_radius(px: f32, py: f32, c: [f32; 4]) -> f32 {
    let top = if px > 0.0 { c[1] } else { c[0] };
    let bot = if px > 0.0 { c[2] } else { c[3] };
    if py > 0.0 { bot } else { top }
}

struct PixelRows<'a> {
    pixels: &'a mut [u32],
    first_row: usize,
}

impl PixelRows<'_> {
    fn row(&mut self, y: usize, stride: usize) -> &mut [u32] {
        let start = (y - self.first_row) * stride;
        &mut self.pixels[start..start + stride]
    }
}

/// Resolved fill sampler: vertical gradients are constant along each row, while angled
/// linear gradients vary per pixel and add their horizontal projection in [`Self::at_pixel`].
struct QuadPaint {
    fill: Fill,
    axis: [f32; 2],
}

fn lerp_color(from: [f32; 4], to: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|index| from[index] + (to[index] - from[index]) * t)
}

/// Packs an opaque linear-light premultiplied color into `0x00RRGGBB`.
fn pack_opaque_linear(color: [f32; 4]) -> u32 {
    (u32::from(encode_byte(color[0])) << 16)
        | (u32::from(encode_byte(color[1])) << 8)
        | u32::from(encode_byte(color[2]))
}

impl QuadPaint {
    fn new(quad: &apex_base::scene::Quad) -> Self {
        let axis = match quad.fill() {
            Fill::LinearSrgb(gradient) => gradient.axis(quad.bounds().size()),
            _ => [0.0, 0.0],
        };
        Self {
            fill: quad.fill().clone(),
            axis,
        }
    }

    /// Samples the fill at vertical position `u` in `0.0..=1.0` for the current pixel row.
    fn at_row(&self, u: f32) -> [f32; 4] {
        match &self.fill {
            Fill::Solid(color) => color.linear_premultiplied(),
            Fill::Vertical { top, bottom } => {
                lerp_color(top.linear_premultiplied(), bottom.linear_premultiplied(), u)
            }
            Fill::VerticalSrgb { top, bottom } => linearize_srgb(lerp_color(
                top.srgb_premultiplied(),
                bottom.srgb_premultiplied(),
                u,
            )),
            // Angled gradients are evaluated per pixel from the full offset.
            Fill::LinearSrgb(_) => [0.0; 4],
        }
    }

    /// Refines a row sample at `offset` (pixel center relative to the quad center) for
    /// fills whose value varies horizontally; other fills reuse the row color unchanged.
    fn at_pixel(&self, row: [f32; 4], offset: [f32; 2]) -> [f32; 4] {
        match &self.fill {
            Fill::LinearSrgb(gradient) => {
                let fraction = 0.5 + offset[0] * self.axis[0] + offset[1] * self.axis[1];
                linearize_srgb(gradient.srgb_at(fraction))
            }
            _ => row,
        }
    }
}

pub(super) fn draw(
    pixels: &mut [u32],
    size: PhysicalSize,
    scale: f32,
    items: &[PaintItem],
    region: [usize; 4],
    first_row: usize,
) {
    let mut pixels = PixelRows { pixels, first_row };
    let extent = [*size.width() as f32, *size.height() as f32];
    let stride = *size.width() as usize;
    for item in items {
        let layer_spec = *item.layer_spec();
        if let Some(spec) = layer_spec
            && spec.backdrop_blur() > 0.0
            && let Some(blur_bounds) = primitive_bounds(item.draw(), *item.clip())
        {
            debug_assert_eq!(pixels.pixels.len(), stride * *size.height() as usize);
            apply_box_blur(
                pixels.pixels,
                size,
                scale,
                blur_bounds,
                spec.backdrop_blur(),
                region,
            );
        }
        let layer_opacity = layer_spec.map_or(1.0, |s| s.opacity().clamp(0.0, 1.0));
        let blend_mode = layer_spec.map_or(BlendMode::Normal, LayerSpec::blend);
        if layer_opacity <= 0.0 {
            continue;
        }
        let quad = match item.draw() {
            Primitive::Image(image) => {
                draw_image(&mut pixels, size, scale, item, image, region);
                continue;
            }
            Primitive::Path(path) => {
                draw_path(&mut pixels, size, scale, item, path, region);
                continue;
            }
            Primitive::Callback(callback) => {
                let effective = item
                    .clip()
                    .map_or(Some(callback.bounds()), |c| c.intersect(callback.bounds()));
                if let Some(clip_rect) = effective {
                    debug_assert_eq!(pixels.pixels.len(), stride * *size.height() as usize);
                    callback.run_software(pixels.pixels, size, scale, clip_rect);
                }
                continue;
            }
            Primitive::Shadow(shadow) => {
                draw_shadow(
                    &mut pixels,
                    size,
                    scale,
                    item,
                    *shadow,
                    region,
                    layer_opacity,
                );
                continue;
            }
            Primitive::Quad(quad) => quad,
        };
        // Fully transparent normal-blend quads leave every pixel unchanged.
        if let Fill::Solid(color) = quad.fill()
            && *color.alpha() == 0
            && blend_mode == BlendMode::Normal
        {
            continue;
        }
        let [l, t, r, b] = quad.bounds().edges();
        let aa = 0.5 / scale;
        let feather = quad.feather();
        let pad = aa + feather;
        let [cl, ct, cr, cb] = item.clip().map_or(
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
        let columns = x0.max(region[0])..x1.min(region[2]);
        let rows = y0.max(region[1])..y1.min(region[3]);
        if columns.is_empty() || rows.is_empty() {
            continue;
        }
        let paint = QuadPaint::new(quad);
        let solid = match quad.fill() {
            Fill::Solid(color)
                if *color.alpha() == 255
                    && layer_opacity >= 1.0
                    && blend_mode == BlendMode::Normal =>
            {
                Some(color.color().rgb32())
            }
            _ => None,
        };
        let [w, h] = quad.bounds().size();
        let half = [w * 0.5, h * 0.5];
        let radius = quad.radius();
        // Rounded rectangles whose radius fits inside the box can split each row into a
        // fully-opaque middle span (plain `fill`) and two narrow analytic-AA fringes.
        // This keeps the exact `quad_coverage` result on fringe pixels while avoiding
        // scalar coverage evaluation for every interior pixel (the dominant software cost).
        // Vertical gradients are constant along each row, so opaque rows can use the same
        // packed row fill as solid quads instead of per-pixel coverage/blend.
        let row_opaque_fill = matches!(
            quad.fill(),
            Fill::Vertical { .. } | Fill::VerticalSrgb { .. }
        ) && layer_opacity >= 1.0
            && blend_mode == BlendMode::Normal;
        let fast_round = (solid.is_some() || row_opaque_fill)
            && quad.stroke() == 0.0
            && feather == 0.0
            && (2.0 * aa).is_finite()
            && 2.0 * radius <= w
            && 2.0 * radius <= h;
        let clip_lo = ((cl * scale - 0.5).ceil().max(0.0) as usize).min(columns.end);
        let clip_hi = ((cr * scale - 0.5).ceil().max(0.0) as usize).min(columns.end);
        for y in rows {
            let py = (y as f32 + 0.5) / scale;
            if !(ct..cb).contains(&py) {
                continue;
            }
            let u = ((py - t) / h).clamp(0.0, 1.0);
            let color = paint.at_row(u);
            let row_packed = solid.or_else(|| {
                (row_opaque_fill && color[3] >= 1.0).then(|| pack_opaque_linear(color))
            });
            let row = pixels.row(y, stride);
            let mut paint_edge = |span: Range<usize>| {
                for x in span {
                    let px = (x as f32 + 0.5) / scale;
                    if !(cl..cr).contains(&px) {
                        continue;
                    }
                    let coverage = quad_coverage(quad, [px - l, py - t], half, aa) * layer_opacity;
                    if coverage > 0.0 {
                        let pixel = &mut row[x];
                        if let Some(packed) = row_packed
                            && coverage >= 1.0
                        {
                            *pixel = packed;
                        } else {
                            let color = paint.at_pixel(color, [px - l - half[0], py - t - half[1]]);
                            *pixel = if blend_mode == BlendMode::Normal {
                                blend(*pixel, color, coverage)
                            } else {
                                blend_with_mode(*pixel, color, coverage, blend_mode)
                            };
                        }
                    }
                }
            };
            if fast_round && let Some(packed) = row_packed {
                // Vertical distance past the corner-circle centres (negative in the straight band).
                let dy = ((t + radius) - py).max(py - (b - radius));
                if radius == 0.0 && dy <= -aa {
                    // Square-corner interior rows: coverage depends only on the horizontal
                    // distance, so the analytic fringe skips `quad_coverage`/`box_distance`.
                    let fs = ((l * scale - 0.5).ceil() as usize)
                        .saturating_add(1)
                        .max(columns.start)
                        .max(clip_lo);
                    let fe = ((r * scale - 0.5).floor().max(0.0) as usize)
                        .min(columns.end)
                        .min(clip_hi);
                    if fs < fe {
                        let mut paint_fringe = |span: Range<usize>| {
                            for x in span {
                                let px = (x as f32 + 0.5) / scale;
                                if !(cl..cr).contains(&px) {
                                    continue;
                                }
                                let outside = (l - px).max(px - r);
                                let coverage = ((aa - outside) / (2.0 * aa)).clamp(0.0, 1.0);
                                if coverage > 0.0 {
                                    let pixel = &mut row[x];
                                    *pixel = if coverage >= 1.0 {
                                        packed
                                    } else {
                                        blend(*pixel, color, coverage)
                                    };
                                }
                            }
                        };
                        paint_fringe(columns.start..fs);
                        paint_fringe(fe..columns.end);
                        row[fs..fe].fill(packed);
                        continue;
                    }
                }
                let (full_l, full_r) = if dy > 0.0 {
                    if dy >= radius + aa {
                        continue;
                    }
                    if dy <= radius - aa {
                        let dx = if radius > 0.0 {
                            radius - ((radius - aa).powi(2) - dy * dy).max(0.0).sqrt()
                        } else {
                            0.0
                        };
                        (l + dx, r - dx)
                    } else {
                        (f32::INFINITY, f32::NEG_INFINITY)
                    }
                } else {
                    (l + aa, r - aa)
                };
                if full_l < full_r {
                    // +1 pixel safety margin on each side guarantees every filled centre is >= 1.0 coverage.
                    let fs = ((full_l * scale - 0.5).ceil() as usize)
                        .saturating_add(1)
                        .max(columns.start)
                        .max(clip_lo);
                    let fe = ((full_r * scale - 0.5).floor().max(0.0) as usize)
                        .min(columns.end)
                        .min(clip_hi);
                    if fs < fe {
                        paint_edge(columns.start..fs);
                        paint_edge(fe..columns.end);
                        row[fs..fe].fill(packed);
                        continue;
                    }
                }
            }
            paint_edge(columns.clone());
        }
    }
}

fn linearize_srgb(mut color: [f32; 4]) -> [f32; 4] {
    let alpha = color[3];
    if alpha > 0.0 {
        for channel in &mut color[..3] {
            let encoded = *channel / alpha;
            *channel = alpha
                * if encoded <= 0.04045 {
                    encoded / 12.92
                } else {
                    ((encoded + 0.055) / 1.055).powf(2.4)
                };
        }
    }
    color
}

#[inline]
fn box_distance(x: f32, y: f32) -> f32 {
    // The Euclidean term is only needed outside both axes, at a corner.
    if x <= 0.0 || y <= 0.0 {
        x.max(y)
    } else {
        x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0)
    }
}

#[inline]
fn quad_coverage(quad: &apex_base::scene::Quad, p: [f32; 2], [w, h]: [f32; 2], aa: f32) -> f32 {
    let x = (p[0] - w).abs() - w;
    let y = (p[1] - h).abs() - h;
    let radius = quad.radius();
    let feather = quad.feather();
    let qx = x + radius;
    let qy = y + radius;
    let distance = box_distance(qx, qy) - radius;
    let coverage = ((aa + feather - distance) / (2.0 * aa + feather)).clamp(0.0, 1.0);
    let stroke = quad.stroke();
    if stroke <= 0.0 || stroke >= w.min(h) || coverage == 0.0 {
        return coverage;
    }
    let inner = if stroke <= radius {
        distance + stroke
    } else {
        let x = x + stroke;
        let y = y + stroke;
        box_distance(x, y)
    };
    (coverage - ((aa - inner) / (2.0 * aa)).clamp(0.0, 1.0)).max(0.0)
}

fn draw_shadow(
    pixels: &mut PixelRows<'_>,
    size: PhysicalSize,
    scale: f32,
    item: &PaintItem,
    shadow: ShadowQuad,
    region: [usize; 4],
    opacity: f32,
) {
    let extent = [*size.width() as f32, *size.height() as f32];
    let stride = *size.width() as usize;
    let bounds = if shadow.is_inset() {
        shadow.rect()
    } else {
        shadow.core_bounds()
    };
    let [l, t, r, b] = bounds.edges();
    let [w, h] = bounds.size();
    let aa = 0.5 / scale;
    let blur = shadow.blur().max(aa);
    let pad = if shadow.is_inset() { aa } else { aa + blur };
    let corners = shadow.effective_corners();
    let [cl, ct, cr, cb] = item.clip().map_or(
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
    let color = shadow.color().linear_premultiplied();
    let spread = shadow.spread();
    for y in y0.max(region[1])..y1.min(region[3]) {
        let py = (y as f32 + 0.5) / scale;
        if !(ct..cb).contains(&py) {
            continue;
        }
        let dy = (py - t) - h * 0.5;
        let row = pixels.row(y, stride);
        for (x, pixel) in row
            .iter_mut()
            .enumerate()
            .take(x1.min(region[2]))
            .skip(x0.max(region[0]))
        {
            let px = (x as f32 + 0.5) / scale;
            if !(cl..cr).contains(&px) {
                continue;
            }
            let dx = (px - l) - w * 0.5;
            let rad = corner_radius(dx, dy, corners);
            let qx = dx.abs() - w * 0.5 + rad;
            let qy = dy.abs() - h * 0.5 + rad;
            let d = box_distance(qx, qy) - rad;
            let alpha = if shadow.is_inset() {
                let inside = ((aa - d) / (2.0 * aa)).clamp(0.0, 1.0);
                inside * smoothstep(-blur, 0.0, d + spread)
            } else {
                1.0 - smoothstep(-blur, blur, d)
            } * opacity;
            if alpha > 0.0 {
                *pixel = blend(*pixel, color, alpha);
            }
        }
    }
}

fn primitive_bounds(
    draw: &Primitive,
    clip: Option<apex_base::core::Rect>,
) -> Option<apex_base::core::Rect> {
    let raw = match draw {
        Primitive::Quad(q) => q.bounds(),
        Primitive::Shadow(s) => s.expanded_bounds(),
        Primitive::Image(i) => i.bounds(),
        Primitive::Path(p) => p.bounds(),
        Primitive::Callback(c) => c.bounds(),
    };
    match clip {
        Some(c) => raw.intersect(c),
        None => Some(raw),
    }
}

fn apply_box_blur(
    pixels: &mut [u32],
    size: PhysicalSize,
    scale: f32,
    bounds: apex_base::core::Rect,
    radius_logical: f32,
    region: [usize; 4],
) {
    let stride = *size.width() as usize;
    let h_max = *size.height() as usize;
    let [l, t, r, b] = bounds.edges();
    let x0 = ((l * scale).floor().clamp(0.0, stride as f32) as usize).max(region[0]);
    let x1 = ((r * scale).ceil().clamp(0.0, stride as f32) as usize).min(region[2]);
    let y0 = ((t * scale).floor().clamp(0.0, h_max as f32) as usize).max(region[1]);
    let y1 = ((b * scale).ceil().clamp(0.0, h_max as f32) as usize).min(region[3]);
    let bw = x1.saturating_sub(x0);
    let bh = y1.saturating_sub(y0);
    if bw < 2 || bh < 2 {
        return;
    }
    let rad = ((radius_logical * scale * 0.5).round() as usize).clamp(1, 16);
    let mut horiz = vec![0_u32; bw * bh];
    // 水平一维盒式模糊
    for row in 0..bh {
        let py = y0 + row;
        for col in 0..bw {
            let px = x0 + col;
            let lo = px.saturating_sub(rad).max(x0);
            let hi = (px + rad + 1).min(x1);
            let (mut sr, mut sg, mut sb) = (0_u32, 0_u32, 0_u32);
            for sx in lo..hi {
                let p = pixels[py * stride + sx];
                sr += (p >> 16) & 0xff;
                sg += (p >> 8) & 0xff;
                sb += p & 0xff;
            }
            let n = (hi - lo).max(1) as u32;
            horiz[row * bw + col] = ((sr / n) << 16) | ((sg / n) << 8) | (sb / n);
        }
    }
    // 垂直一维盒式模糊写回
    for row in 0..bh {
        let py = y0 + row;
        let lo = row.saturating_sub(rad);
        let hi = (row + rad + 1).min(bh);
        let n = (hi - lo).max(1) as u32;
        for col in 0..bw {
            let (mut sr, mut sg, mut sb) = (0_u32, 0_u32, 0_u32);
            for sy in lo..hi {
                let p = horiz[sy * bw + col];
                sr += (p >> 16) & 0xff;
                sg += (p >> 8) & 0xff;
                sb += p & 0xff;
            }
            pixels[py * stride + (x0 + col)] = ((sr / n) << 16) | ((sg / n) << 8) | (sb / n);
        }
    }
}

fn blend_with_mode(dst_packed: u32, src_premul: [f32; 4], coverage: f32, mode: BlendMode) -> u32 {
    let sa = (src_premul[3] * coverage).clamp(0.0, 1.0);
    if sa <= 1e-5 {
        return dst_packed;
    }
    let dr = ((dst_packed >> 16) & 0xff) as f32 / 255.0;
    let dg = ((dst_packed >> 8) & 0xff) as f32 / 255.0;
    let db = (dst_packed & 0xff) as f32 / 255.0;
    let inv = if src_premul[3] > 1e-5 {
        1.0 / src_premul[3]
    } else {
        0.0
    };
    let srgb = |lin: f32| {
        let v = lin.clamp(0.0, 1.0);
        if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    let s = [
        srgb(src_premul[0] * inv),
        srgb(src_premul[1] * inv),
        srgb(src_premul[2] * inv),
    ];
    let b = soft_blend_rgb([dr, dg, db], s, mode);
    let or = (dr + (b[0] - dr) * sa).clamp(0.0, 1.0);
    let og = (dg + (b[1] - dg) * sa).clamp(0.0, 1.0);
    let ob = (db + (b[2] - db) * sa).clamp(0.0, 1.0);
    (((or * 255.0).round() as u32) << 16)
        | (((og * 255.0).round() as u32) << 8)
        | ((ob * 255.0).round() as u32)
}

fn soft_blend_rgb(d: [f32; 3], s: [f32; 3], mode: BlendMode) -> [f32; 3] {
    let lum = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let sat = |c: [f32; 3]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
    let set_lum = |c: [f32; 3], l: f32| {
        let dl = l - lum(c);
        let mut out = [c[0] + dl, c[1] + dl, c[2] + dl];
        let ll = lum(out);
        let n = out[0].min(out[1]).min(out[2]);
        let x = out[0].max(out[1]).max(out[2]);
        if n < 0.0 {
            let den = (ll - n).max(1e-5);
            for ch in &mut out {
                *ch = ll + ((*ch - ll) * ll) / den;
            }
        }
        if x > 1.0 {
            let den = (x - ll).max(1e-5);
            for ch in &mut out {
                *ch = ll + ((*ch - ll) * (1.0 - ll)) / den;
            }
        }
        out.map(|v| v.clamp(0.0, 1.0))
    };
    let set_sat = |c: [f32; 3], target_s: f32| {
        let mn = c[0].min(c[1]).min(c[2]);
        let mx = c[0].max(c[1]).max(c[2]);
        if mx <= mn + 1e-5 {
            return [0.0; 3];
        }
        let sc = target_s / (mx - mn);
        [(c[0] - mn) * sc, (c[1] - mn) * sc, (c[2] - mn) * sc]
    };
    match mode {
        BlendMode::Hue => set_lum(set_sat(s, sat(d)), lum(d)),
        BlendMode::Saturation => set_lum(set_sat(d, sat(s)), lum(d)),
        BlendMode::Color => set_lum(s, lum(d)),
        BlendMode::Luminosity => set_lum(d, lum(s)),
        _ => [
            soft_blend_ch(d[0], s[0], mode),
            soft_blend_ch(d[1], s[1], mode),
            soft_blend_ch(d[2], s[2], mode),
        ],
    }
}

fn soft_blend_ch(d: f32, s: f32, mode: BlendMode) -> f32 {
    match mode {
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
        _ => s,
    }
}

fn draw_image(
    pixels: &mut PixelRows<'_>,
    size: PhysicalSize,
    scale: f32,
    item: &PaintItem,
    image: &ImageQuad,
    region: [usize; 4],
) {
    let bounds = image.bounds();
    let visible = match *item.clip() {
        Some(clip) => bounds.intersect(clip),
        None => Some(bounds),
    };
    let Some(visible) = visible else { return };
    let [l, t, r, b] = visible.edges();
    let [left, top, _, _] = bounds.edges();
    let [width, height] = bounds.size();
    let span = |low: f32, high: f32, axis: usize| {
        let limit = region[axis + 2];
        let pixel = |edge: f32| (edge * scale - 0.5).ceil().clamp(0.0, limit as f32) as usize;
        pixel(low).max(region[axis])..pixel(high)
    };
    let columns = span(l, r, 0);
    let [sl, st, sr, sb] = image.source();
    let bitmap = image.bitmap();
    let texture_stride = *bitmap.size().width() as usize;
    let tint = image.tint().linear_premultiplied();
    let layer = *item.layer_spec();
    let opacity = layer.map_or(1.0, LayerSpec::opacity);
    let mode = layer.map_or(BlendMode::Normal, LayerSpec::blend);
    for y in span(t, b, 1) {
        let sy = image_texel(y, scale, top, height, st, sb);
        let row = pixels.row(y, *size.width() as usize);
        for x in columns.clone() {
            let sx = image_texel(x, scale, left, width, sl, sr);
            let index = sy * texture_stride + sx;
            let (src, coverage) = match bitmap.format() {
                BitmapFormat::Mask8 => (tint, f32::from(bitmap.bytes()[index]) / 255.0),
                BitmapFormat::Rgba8Srgb => {
                    let start = index * 4;
                    let rgba = &bitmap.bytes()[start..start + 4];
                    let mut src = tint;
                    for (channel, byte) in src.iter_mut().zip(&rgba[..3]) {
                        *channel *= DECODE[usize::from(*byte)];
                    }
                    (src, f32::from(rgba[3]) / 255.0)
                }
            };
            if coverage > 0.0 {
                let dst = &mut row[x];
                *dst = if mode == BlendMode::Normal {
                    blend(*dst, src, coverage * opacity)
                } else {
                    blend_with_mode(*dst, src, coverage * opacity, mode)
                };
            }
        }
    }
}

fn image_texel(index: usize, scale: f32, origin: f32, span: f32, first: u32, end: u32) -> usize {
    // Compute the ratio first so identity sizes preserve exact integer texel boundaries.
    let offset =
        (((index as f32 + 0.5) / scale - origin) * ((end - first) as f32 / span)).floor() as u32;
    (first + offset.min(end - first - 1)) as usize
}

fn blend(dst: u32, src: [f32; 4], coverage: f32) -> u32 {
    let inverse_alpha = 1.0 - src[3] * coverage;
    let mut result = 0;
    for (shift, src) in [16, 8, 0].into_iter().zip(src) {
        let dst_channel = DECODE[((dst >> shift) & 255) as usize];
        let linear = src * coverage + dst_channel * inverse_alpha;
        result |= u32::from(encode_byte(linear)) << shift;
    }
    result
}

fn draw_path(
    pixels: &mut PixelRows<'_>,
    size: PhysicalSize,
    scale: f32,
    item: &PaintItem,
    path: &PathPrim,
    region: [usize; 4],
) {
    let extent = [*size.width() as f32, *size.height() as f32];
    let stride = *size.width() as usize;
    let pad = path.stroke().map_or(0.0, |s| s.width() * 0.5 + 1.0);
    let [l, t, r, b] = path.bounds().edges();
    let [cl, ct, cr, cb] = item.clip().map_or(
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
    let fill = path.fill().linear_premultiplied();
    let layer = *item.layer_spec();
    let opacity = layer.map_or(1.0, LayerSpec::opacity);
    let mode = layer.map_or(BlendMode::Normal, LayerSpec::blend);
    for y in y0.max(region[1])..y1.min(region[3]) {
        let py = (y as f32 + 0.5) / scale;
        if !(ct..cb).contains(&py) {
            continue;
        }
        let row = pixels.row(y, stride);
        for (x, pixel) in row
            .iter_mut()
            .enumerate()
            .take(x1.min(region[2]))
            .skip(x0.max(region[0]))
        {
            let px = (x as f32 + 0.5) / scale;
            if !(cl..cr).contains(&px) {
                continue;
            }
            if path.contains(Point::new(f64::from(px), f64::from(py))) {
                *pixel = if mode == BlendMode::Normal {
                    blend(*pixel, fill, opacity)
                } else {
                    blend_with_mode(*pixel, fill, opacity, mode)
                };
            }
        }
    }
}

/// Premultiplied linear-light RGBA8 rasterizer for transparent surfaces (`alpha = 0` outside primitives).
pub(super) fn draw_rgba(rgba: &mut [u8], size: PhysicalSize, scale: f32, items: &[PaintItem]) {
    let extent = [*size.width() as f32, *size.height() as f32];
    let stride = *size.width() as usize;
    for item in items {
        let [cl, ct, cr, cb] = item.clip().map_or(
            [
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::INFINITY,
            ],
            |clip| clip.edges(),
        );
        match item.draw() {
            Primitive::Quad(quad) => {
                draw_rgba_quad(rgba, stride, extent, scale, [cl, ct, cr, cb], quad);
            }
            Primitive::Shadow(shadow) => {
                draw_rgba_shadow(rgba, stride, extent, scale, [cl, ct, cr, cb], *shadow);
            }
            Primitive::Path(path) => {
                let pad = path.stroke().map_or(0.0, |s| s.width() * 0.5 + 1.0);
                let [l, t, r, b] = path.bounds().edges();
                let x0 = ((l - pad).max(cl) * scale).floor().clamp(0.0, extent[0]) as usize;
                let x1 = ((r + pad).min(cr) * scale).ceil().clamp(0.0, extent[0]) as usize;
                let y0 = ((t - pad).max(ct) * scale).floor().clamp(0.0, extent[1]) as usize;
                let y1 = ((b + pad).min(cb) * scale).ceil().clamp(0.0, extent[1]) as usize;
                let fill = path.fill().linear_premultiplied();
                for y in y0..y1 {
                    let py = (y as f32 + 0.5) / scale;
                    if !(ct..cb).contains(&py) {
                        continue;
                    }
                    for x in x0..x1 {
                        let px = (x as f32 + 0.5) / scale;
                        if !(cl..cr).contains(&px) {
                            continue;
                        }
                        if path.contains(Point::new(f64::from(px), f64::from(py))) {
                            blend_rgba_premul(rgba, (y * stride + x) * 4, fill, 1.0);
                        }
                    }
                }
            }
            Primitive::Image(image) => {
                let bounds = image.bounds();
                let visible = match *item.clip() {
                    Some(clip) => bounds.intersect(clip),
                    None => Some(bounds),
                };
                let Some(visible) = visible else { continue };
                let [l, t, r, b] = visible.edges();
                let [left, top, _, _] = bounds.edges();
                let [width, height] = bounds.size();
                let x0 = (l * scale - 0.5).ceil().clamp(0.0, extent[0]) as usize;
                let x1 = (r * scale - 0.5).ceil().clamp(0.0, extent[0]) as usize;
                let y0 = (t * scale - 0.5).ceil().clamp(0.0, extent[1]) as usize;
                let y1 = (b * scale - 0.5).ceil().clamp(0.0, extent[1]) as usize;
                let [sl, st, sr, sb] = image.source();
                let bitmap = image.bitmap();
                let texture_stride = *bitmap.size().width() as usize;
                let tint = image.tint().linear_premultiplied();
                for y in y0..y1 {
                    let sy = image_texel(y, scale, top, height, st, sb);
                    for x in x0..x1 {
                        let sx = image_texel(x, scale, left, width, sl, sr);
                        let index = sy * texture_stride + sx;
                        let (src, coverage) = match bitmap.format() {
                            BitmapFormat::Mask8 => (tint, f32::from(bitmap.bytes()[index]) / 255.0),
                            BitmapFormat::Rgba8Srgb => {
                                let start = index * 4;
                                let px = &bitmap.bytes()[start..start + 4];
                                let mut src = tint;
                                for (channel, byte) in src.iter_mut().zip(&px[..3]) {
                                    *channel *= DECODE[usize::from(*byte)];
                                }
                                (src, f32::from(px[3]) / 255.0)
                            }
                        };
                        if coverage > 0.0 {
                            blend_rgba_premul(rgba, (y * stride + x) * 4, src, coverage);
                        }
                    }
                }
            }
            Primitive::Callback(_) => {
                // 自定义软件回调在 RGBA8 离屏通道暂不直接覆写，由调用方按需转入 opaque 缓冲。
            }
        }
    }
}

fn draw_rgba_shadow(
    rgba: &mut [u8],
    stride: usize,
    extent: [f32; 2],
    scale: f32,
    [cl, ct, cr, cb]: [f32; 4],
    shadow: ShadowQuad,
) {
    let bounds = if shadow.is_inset() {
        shadow.rect()
    } else {
        shadow.core_bounds()
    };
    let [l, t, r, b] = bounds.edges();
    let [w, h] = bounds.size();
    let aa = 0.5 / scale;
    let blur = shadow.blur().max(aa);
    let pad = if shadow.is_inset() { aa } else { aa + blur };
    let corners = shadow.effective_corners();
    let x0 = ((l - pad).max(cl) * scale).floor().clamp(0.0, extent[0]) as usize;
    let x1 = ((r + pad).min(cr) * scale).ceil().clamp(0.0, extent[0]) as usize;
    let y0 = ((t - pad).max(ct) * scale).floor().clamp(0.0, extent[1]) as usize;
    let y1 = ((b + pad).min(cb) * scale).ceil().clamp(0.0, extent[1]) as usize;
    let color = shadow.color().linear_premultiplied();
    let spread = shadow.spread();
    for y in y0..y1 {
        let py = (y as f32 + 0.5) / scale;
        if !(ct..cb).contains(&py) {
            continue;
        }
        let dy = (py - t) - h * 0.5;
        for x in x0..x1 {
            let px = (x as f32 + 0.5) / scale;
            if !(cl..cr).contains(&px) {
                continue;
            }
            let dx = (px - l) - w * 0.5;
            let rad = corner_radius(dx, dy, corners);
            let qx = dx.abs() - w * 0.5 + rad;
            let qy = dy.abs() - h * 0.5 + rad;
            let d = box_distance(qx, qy) - rad;
            let alpha = if shadow.is_inset() {
                let inside = ((aa - d) / (2.0 * aa)).clamp(0.0, 1.0);
                inside * smoothstep(-blur, 0.0, d + spread)
            } else {
                1.0 - smoothstep(-blur, blur, d)
            };
            if alpha > 0.0 {
                blend_rgba_premul(rgba, (y * stride + x) * 4, color, alpha);
            }
        }
    }
}

fn draw_rgba_quad(
    rgba: &mut [u8],
    stride: usize,
    extent: [f32; 2],
    scale: f32,
    [cl, ct, cr, cb]: [f32; 4],
    quad: &apex_base::scene::Quad,
) {
    let [l, t, r, b] = quad.bounds().edges();
    let aa = 0.5 / scale;
    let feather = quad.feather();
    let pad = aa + feather;
    let x0 = ((l - pad).max(cl) * scale).floor().clamp(0.0, extent[0]) as usize;
    let x1 = ((r + pad).min(cr) * scale).ceil().clamp(0.0, extent[0]) as usize;
    let y0 = ((t - pad).max(ct) * scale).floor().clamp(0.0, extent[1]) as usize;
    let y1 = ((b + pad).min(cb) * scale).ceil().clamp(0.0, extent[1]) as usize;
    let paint = QuadPaint::new(quad);
    let [w, h] = quad.bounds().size();
    let half = [w * 0.5, h * 0.5];
    for y in y0..y1 {
        let py = (y as f32 + 0.5) / scale;
        if !(ct..cb).contains(&py) {
            continue;
        }
        let u = ((py - t) / h).clamp(0.0, 1.0);
        let color = paint.at_row(u);
        for x in x0..x1 {
            let px = (x as f32 + 0.5) / scale;
            if !(cl..cr).contains(&px) {
                continue;
            }
            let coverage = quad_coverage(quad, [px - l, py - t], half, aa);
            if coverage > 0.0 {
                let color = paint.at_pixel(color, [px - l - half[0], py - t - half[1]]);
                blend_rgba_premul(rgba, (y * stride + x) * 4, color, coverage);
            }
        }
    }
}

fn blend_rgba_premul(rgba: &mut [u8], idx: usize, src: [f32; 4], coverage: f32) {
    let src_a = (src[3] * coverage).clamp(0.0, 1.0);
    let inv_a = 1.0 - src_a;
    let dst_a = f32::from(rgba[idx + 3]) / 255.0;
    let out_a = (src_a + dst_a * inv_a).clamp(0.0, 1.0);
    for c in 0..3 {
        let dst_lin = DECODE[usize::from(rgba[idx + c])];
        rgba[idx + c] = encode_byte(src[c] * coverage + dst_lin * inv_a);
    }
    rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

#[cfg(test)]
mod tests {
    use super::{ENCODE, ENCODE_STEPS, box_distance, encode_byte, encode_reference};

    #[test]
    fn box_distance_matches_scalar_formula() {
        let values = [
            f32::NEG_INFINITY,
            -f32::MAX,
            -1.0,
            -0.125,
            -f32::MIN_POSITIVE,
            -f32::from_bits(1),
            -0.0,
            0.0,
            f32::from_bits(1),
            f32::MIN_POSITIVE,
            0.125,
            1.0,
            f32::MAX,
            f32::INFINITY,
            f32::NAN,
        ];
        for x in values {
            for y in values {
                let expected = x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0);
                let actual = box_distance(x, y);
                assert!(
                    actual == expected || (actual.is_nan() && expected.is_nan()),
                    "{x}, {y}"
                );
            }
        }
    }

    #[test]
    fn blend_encoding_matches_srgb_rounding_at_every_byte_transition() {
        let (_, next) = &*ENCODE;
        assert!(
            next.windows(2)
                .all(|pair| pair[1] - pair[0] > 1.0 / ENCODE_STEPS as f32)
        );
        for (byte, &threshold) in (0_u8..255).zip(next) {
            assert_eq!(encode_byte(threshold.next_down()), byte);
            assert_eq!(encode_byte(threshold), byte + 1);
            assert_eq!(encode_byte(threshold.next_up()), byte + 1);
        }
        for i in 0..=65_536 {
            let linear = i as f32 / 65_536.0;
            assert_eq!(encode_byte(linear), encode_reference(linear));
        }
        assert_eq!(encode_byte(-0.1), 0);
        assert_eq!(encode_byte(1.1), 255);
    }
}
