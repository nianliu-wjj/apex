use std::sync::LazyLock;

use apex_core::{Color, PhysicalSize, Point};
use apex_scene::{BitmapFormat, Fill, ImageQuad, PaintItem, PathPrim, Primitive};

static DECODE: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|byte| Color::rgb(byte as u8, 0, 0).linear_rgb()[0] as f32)
});

pub(super) fn draw(
    pixels: &mut [u32],
    size: PhysicalSize,
    scale: f32,
    items: &[PaintItem],
    region: [usize; 4],
) {
    let extent = [*size.width() as f32, *size.height() as f32];
    let stride = *size.width() as usize;
    for item in items {
        let quad = match item.draw() {
            Primitive::Image(image) => {
                draw_image(pixels, size, scale, item, image, region);
                continue;
            }
            Primitive::Path(path) => {
                draw_path(pixels, size, scale, item, path, region);
                continue;
            }
            Primitive::Callback(callback) => {
                let effective = item
                    .clip()
                    .map_or(Some(callback.bounds()), |c| c.intersect(callback.bounds()));
                if let Some(clip_rect) = effective {
                    callback.run_software(pixels, size, scale, clip_rect);
                }
                continue;
            }
            Primitive::Quad(quad) => *quad,
            Primitive::Shadow(shadow) => shadow.to_analytic_quad(),
        };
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
        let (top, bottom, solid) = match quad.fill() {
            Fill::Solid(color) => (
                color.linear_premultiplied(),
                None,
                (*color.alpha() == 255).then(|| color.color().rgb32()),
            ),
            Fill::Vertical { top, bottom } => (
                top.linear_premultiplied(),
                Some(bottom.linear_premultiplied()),
                None,
            ),
        };
        let [w, h] = quad.bounds().size();
        let radius = quad.radius();
        for y in y0.max(region[1])..y1.min(region[3]) {
            let py = (y as f32 + 0.5) / scale;
            if !(ct..cb).contains(&py) {
                continue;
            }
            let u = ((py - t) / h).clamp(0.0, 1.0);
            let color = bottom.map_or(top, |bottom| {
                std::array::from_fn(|i| top[i] + u * (bottom[i] - top[i]))
            });
            for x in x0.max(region[0])..x1.min(region[2]) {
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

fn draw_image(
    pixels: &mut [u32],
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
    let texel = |index: usize, origin: f32, span: f32, first: u32, end: u32| {
        let fraction = ((index as f32 + 0.5) / scale - origin) / span;
        let offset = (fraction * (end - first) as f32).floor() as u32;
        (first + offset.min(end - first - 1)) as usize
    };
    let bitmap = image.bitmap();
    let texture_stride = *bitmap.size().width() as usize;
    let tint = image.tint().linear_premultiplied();
    for y in span(t, b, 1) {
        let sy = texel(y, top, height, st, sb);
        for x in columns.clone() {
            let sx = texel(x, left, width, sl, sr);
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
                let dst = &mut pixels[y * *size.width() as usize + x];
                *dst = blend(*dst, src, coverage);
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

fn draw_path(
    pixels: &mut [u32],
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
    for y in y0.max(region[1])..y1.min(region[3]) {
        let py = (y as f32 + 0.5) / scale;
        if !(ct..cb).contains(&py) {
            continue;
        }
        for x in x0.max(region[0])..x1.min(region[2]) {
            let px = (x as f32 + 0.5) / scale;
            if !(cl..cr).contains(&px) {
                continue;
            }
            if path.contains(Point::new(f64::from(px), f64::from(py))) {
                let dst = &mut pixels[y * stride + x];
                *dst = blend(*dst, fill, 1.0);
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
                draw_rgba_quad(rgba, stride, extent, scale, [cl, ct, cr, cb], *quad);
            }
            Primitive::Shadow(shadow) => {
                draw_rgba_quad(
                    rgba,
                    stride,
                    extent,
                    scale,
                    [cl, ct, cr, cb],
                    shadow.to_analytic_quad(),
                );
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
                    let fy = ((y as f32 + 0.5) / scale - top) / height;
                    let sy =
                        (st + ((fy * (sb - st) as f32).floor() as u32).min(sb - st - 1)) as usize;
                    for x in x0..x1 {
                        let fx = ((x as f32 + 0.5) / scale - left) / width;
                        let sx = (sl + ((fx * (sr - sl) as f32).floor() as u32).min(sr - sl - 1))
                            as usize;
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

/// Rasters `items` into a horizontal slice of rows `[row_start..row_end)` inside `band_pixels`,
/// allowing lock-free parallel rasterization across non-overlapping horizontal stripes.
pub(super) fn draw_band(
    band_pixels: &mut [u32],
    full_size: PhysicalSize,
    scale: f32,
    items: &[PaintItem],
    row_start: usize,
    row_end: usize,
) {
    let stride = *full_size.width() as usize;
    let extent = [*full_size.width() as f32, *full_size.height() as f32];
    let band_rows = row_end.saturating_sub(row_start);
    if band_rows == 0 || stride == 0 {
        return;
    }
    for item in items {
        let quad = match item.draw() {
            Primitive::Quad(quad) => *quad,
            Primitive::Shadow(shadow) => shadow.to_analytic_quad(),
            Primitive::Image(image) => {
                draw_image_band(
                    band_pixels,
                    full_size,
                    scale,
                    item,
                    image,
                    row_start,
                    row_end,
                );
                continue;
            }
            Primitive::Path(path) => {
                draw_path_band(
                    band_pixels,
                    full_size,
                    scale,
                    item,
                    path,
                    row_start,
                    row_end,
                );
                continue;
            }
            Primitive::Callback(_) => continue,
        };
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
        let (top, bottom, solid) = match quad.fill() {
            Fill::Solid(color) => (
                color.linear_premultiplied(),
                None,
                (*color.alpha() == 255).then(|| color.color().rgb32()),
            ),
            Fill::Vertical { top, bottom } => (
                top.linear_premultiplied(),
                Some(bottom.linear_premultiplied()),
                None,
            ),
        };
        let [w, h] = quad.bounds().size();
        let radius = quad.radius();
        for y in y0.max(row_start)..y1.min(row_end) {
            let py = (y as f32 + 0.5) / scale;
            if !(ct..cb).contains(&py) {
                continue;
            }
            let u = ((py - t) / h).clamp(0.0, 1.0);
            let color = bottom.map_or(top, |bottom| {
                std::array::from_fn(|i| top[i] + u * (bottom[i] - top[i]))
            });
            let local_row = (y - row_start) * stride;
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
                    let pixel = &mut band_pixels[local_row + x];
                    *pixel = match solid {
                        Some(packed) if coverage >= 1.0 => packed,
                        _ => blend(*pixel, color, coverage),
                    };
                }
            }
        }
    }
}

fn draw_image_band(
    band_pixels: &mut [u32],
    full_size: PhysicalSize,
    scale: f32,
    item: &PaintItem,
    image: &ImageQuad,
    row_start: usize,
    row_end: usize,
) {
    let bounds = image.bounds();
    let Some(visible) = (match *item.clip() {
        Some(clip) => bounds.intersect(clip),
        None => Some(bounds),
    }) else {
        return;
    };
    let [l, t, r, b] = visible.edges();
    let [left, top, _, _] = bounds.edges();
    let [width, height] = bounds.size();
    let stride = *full_size.width() as usize;
    let x0 = (l * scale - 0.5).ceil().clamp(0.0, stride as f32) as usize;
    let x1 = (r * scale - 0.5).ceil().clamp(0.0, stride as f32) as usize;
    let y0 = (t * scale - 0.5)
        .ceil()
        .clamp(0.0, *full_size.height() as f32) as usize;
    let y1 = (b * scale - 0.5)
        .ceil()
        .clamp(0.0, *full_size.height() as f32) as usize;
    let [sl, st, sr, sb] = image.source();
    let bitmap = image.bitmap();
    let texture_stride = *bitmap.size().width() as usize;
    let tint = image.tint().linear_premultiplied();
    for y in y0.max(row_start)..y1.min(row_end) {
        let fy = ((y as f32 + 0.5) / scale - top) / height;
        let sy = (st + ((fy * (sb - st) as f32).floor() as u32).min(sb - st - 1)) as usize;
        let local_row = (y - row_start) * stride;
        for x in x0..x1 {
            let fx = ((x as f32 + 0.5) / scale - left) / width;
            let sx = (sl + ((fx * (sr - sl) as f32).floor() as u32).min(sr - sl - 1)) as usize;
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
                let dst = &mut band_pixels[local_row + x];
                *dst = blend(*dst, src, coverage);
            }
        }
    }
}

fn draw_path_band(
    band_pixels: &mut [u32],
    full_size: PhysicalSize,
    scale: f32,
    item: &PaintItem,
    path: &PathPrim,
    row_start: usize,
    row_end: usize,
) {
    let extent = [*full_size.width() as f32, *full_size.height() as f32];
    let stride = *full_size.width() as usize;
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
    for y in y0.max(row_start)..y1.min(row_end) {
        let py = (y as f32 + 0.5) / scale;
        if !(ct..cb).contains(&py) {
            continue;
        }
        let local_row = (y - row_start) * stride;
        for x in x0..x1 {
            let px = (x as f32 + 0.5) / scale;
            if !(cl..cr).contains(&px) {
                continue;
            }
            if path.contains(Point::new(f64::from(px), f64::from(py))) {
                let dst = &mut band_pixels[local_row + x];
                *dst = blend(*dst, fill, 1.0);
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
    quad: apex_scene::Quad,
) {
    let [l, t, r, b] = quad.bounds().edges();
    let aa = 0.5 / scale;
    let feather = quad.feather();
    let pad = aa + feather;
    let x0 = ((l - pad).max(cl) * scale).floor().clamp(0.0, extent[0]) as usize;
    let x1 = ((r + pad).min(cr) * scale).ceil().clamp(0.0, extent[0]) as usize;
    let y0 = ((t - pad).max(ct) * scale).floor().clamp(0.0, extent[1]) as usize;
    let y1 = ((b + pad).min(cb) * scale).ceil().clamp(0.0, extent[1]) as usize;
    let (top, bottom) = match quad.fill() {
        Fill::Solid(color) => (color.linear_premultiplied(), None),
        Fill::Vertical { top, bottom } => (
            top.linear_premultiplied(),
            Some(bottom.linear_premultiplied()),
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
        let linear = (src[c] * coverage + dst_lin * inv_a).clamp(0.0, 1.0);
        let encoded = if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        rgba[idx + c] = (encoded * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}
