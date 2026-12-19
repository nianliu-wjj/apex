//! CPU 后端同构离屏图层（见 `docs/apex-optimization-requirements.md` §3.8.9）。
//!
//! 在 `RenderPolicy::CpuOnly` 或无头黄金图路径下，提供与 GPU 纹理图层完全同构的
//! 离屏 pixmap（预乘 sRGB/线性 RGBA）、整数物理像素偏移 blit、整层不透明度与
//! 预乘两趟高斯模糊，保证 CPU 路径逐位确定性可复现。

use std::collections::HashMap;

use apex_base::core::{PhysicalSize, Rect};

/// CPU 离屏图层 pixmap（预乘 alpha 线性浮点 RGBA，保证与 GPU 预乘混合语义一致）。
#[derive(Debug, Clone, PartialEq)]
pub struct SoftwareLayer {
    /// 物理像素宽度。
    width: u32,
    /// 物理像素高度。
    height: u32,
    /// 行主序预乘 `[r, g, b, a]`（`0.0..=1.0`）。
    pixels: Vec<[f32; 4]>,
}

impl SoftwareLayer {
    /// 创建透明清零的 CPU 离屏图层。
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        Self {
            width: w,
            height: h,
            pixels: vec![[0.0; 4]; (w as usize).saturating_mul(h as usize)],
        }
    }

    /// 图层物理像素尺寸。
    #[must_use]
    pub const fn size(&self) -> PhysicalSize {
        PhysicalSize::new(self.width, self.height)
    }

    /// 占用字节数（用于与 GPU 池一致的 64 MiB 预算控制）。
    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.pixels
            .len()
            .saturating_mul(std::mem::size_of::<[f32; 4]>())
    }

    /// 清零为全透明。
    pub fn clear(&mut self) {
        self.pixels.fill([0.0; 4]);
    }

    /// 填充一个轴对齐物理像素矩形（预乘 RGBA）。
    pub fn fill_rect_px(&mut self, x0: u32, y0: u32, x1: u32, y1: u32, premul_rgba: [f32; 4]) {
        let rx0 = x0.min(self.width) as usize;
        let rx1 = x1.min(self.width) as usize;
        let ry0 = y0.min(self.height) as usize;
        let ry1 = y1.min(self.height) as usize;
        let stride = self.width as usize;
        for y in ry0..ry1 {
            let row = &mut self.pixels[y * stride..y * stride + stride];
            for px in &mut row[rx0..rx1] {
                *px = premul_rgba;
            }
        }
    }

    /// 只读访问底层预乘像素。
    #[must_use]
    pub fn pixels(&self) -> &[[f32; 4]] {
        &self.pixels
    }

    /// 对当前图层执行原地两趟可分离预乘高斯模糊（与 `apex-render::blur` 数学同构）。
    pub fn blur_in_place(&mut self, sigma_px: f32) {
        if !sigma_px.is_finite() || sigma_px <= 1e-4 {
            return;
        }
        let radius = ((sigma_px * 3.0).ceil() as isize).clamp(1, 63);
        let denom = 2.0 * sigma_px * sigma_px;
        let mut weights = Vec::with_capacity((radius * 2 + 1) as usize);
        let mut sum = 0.0_f32;
        for i in -radius..=radius {
            let x = i as f32;
            let w = (-x * x / denom).exp();
            weights.push(w);
            sum += w;
        }
        for w in &mut weights {
            *w /= sum;
        }

        let w = self.width as usize;
        let h = self.height as usize;
        let mut temp = vec![[0.0_f32; 4]; w * h];
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let mut acc = [0.0_f32; 4];
                for (k, &weight) in weights.iter().enumerate() {
                    let sx = (x as isize + k as isize - radius).clamp(0, w as isize - 1) as usize;
                    let p = self.pixels[row + sx];
                    for c in 0..4 {
                        acc[c] += p[c] * weight;
                    }
                }
                temp[row + x] = acc;
            }
        }
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0_f32; 4];
                for (k, &weight) in weights.iter().enumerate() {
                    let sy = (y as isize + k as isize - radius).clamp(0, h as isize - 1) as usize;
                    let p = temp[sy * w + x];
                    for c in 0..4 {
                        acc[c] += p[c] * weight;
                    }
                }
                self.pixels[y * w + x] = acc;
            }
        }
    }

    /// 以整数物理偏移和整层不透明度将本图层预乘混合到目标 `0x00RRGGBB` 帧缓冲。
    ///
    /// `origin_px` 必须是整数物理像素原点（见 §3.8.6），确保分数 DPI 下文本不重采样发虚。
    pub fn composite_into_argb(
        &self,
        dst: &mut [u32],
        dst_size: PhysicalSize,
        origin_px: [i32; 2],
        opacity: f32,
        clip_px: Option<[i32; 4]>,
    ) {
        let opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if opacity <= 0.0 {
            return;
        }
        let dw = *dst_size.width() as i32;
        let dh = *dst_size.height() as i32;
        if dst.len() < (dw.max(0) as usize).saturating_mul(dh.max(0) as usize) {
            return;
        }
        let [cl, ct, cr, cb] = clip_px.unwrap_or([0, 0, dw, dh]);
        let cl = cl.clamp(0, dw);
        let ct = ct.clamp(0, dh);
        let cr = cr.clamp(cl, dw);
        let cb = cb.clamp(ct, dh);

        let sw = self.width as i32;
        let sh = self.height as i32;
        let x0 = origin_px[0].max(cl);
        let y0 = origin_px[1].max(ct);
        let x1 = (origin_px[0] + sw).min(cr);
        let y1 = (origin_px[1] + sh).min(cb);

        for dy in y0..y1 {
            let sy = (dy - origin_px[1]) as usize;
            let dst_row = (dy as usize) * (dw as usize);
            let src_row = sy * (self.width as usize);
            for dx in x0..x1 {
                let sx = (dx - origin_px[0]) as usize;
                let src = self.pixels[src_row + sx];
                let sa = (src[3] * opacity).clamp(0.0, 1.0);
                if sa <= 0.0 {
                    continue;
                }
                let sr = (src[0] * opacity).clamp(0.0, 1.0);
                let sg = (src[1] * opacity).clamp(0.0, 1.0);
                let sb = (src[2] * opacity).clamp(0.0, 1.0);

                let bg = dst[dst_row + dx as usize];
                let br = ((bg >> 16) & 0xFF) as f32 / 255.0;
                let bg_g = ((bg >> 8) & 0xFF) as f32 / 255.0;
                let bb = (bg & 0xFF) as f32 / 255.0;

                let inv = 1.0 - sa;
                let out_r = (sr + br * inv).clamp(0.0, 1.0);
                let out_g = (sg + bg_g * inv).clamp(0.0, 1.0);
                let out_b = (sb + bb * inv).clamp(0.0, 1.0);

                let r = (out_r * 255.0).round() as u32;
                let g = (out_g * 255.0).round() as u32;
                let b = (out_b * 255.0).round() as u32;
                dst[dst_row + dx as usize] = (r << 16) | (g << 8) | b;
            }
        }
    }
}

/// CPU 端同构离屏图层缓存池（按 `layer_id` 持久化静态缓存，支持滚动只改合成偏移）。
#[derive(Debug, Default)]
pub struct SoftwareLayerPool {
    layers: HashMap<u64, SoftwareLayer>,
}

impl SoftwareLayerPool {
    /// 获取或新建指定物理尺寸的离屏图层。
    pub fn get_or_alloc(&mut self, id: u64, logical: Rect, scale: f32) -> &mut SoftwareLayer {
        let [lw, lh] = logical.size();
        let w = (lw * scale.max(0.25)).ceil().max(1.0) as u32;
        let h = (lh * scale.max(0.25)).ceil().max(1.0) as u32;
        let needs_recreate = self
            .layers
            .get(&id)
            .is_none_or(|l| *l.size().width() != w || *l.size().height() != h);
        if needs_recreate {
            self.layers.insert(id, SoftwareLayer::new(w, h));
        }
        self.layers
            .entry(id)
            .or_insert_with(|| SoftwareLayer::new(w, h))
    }

    /// 释放指定图层。
    pub fn remove(&mut self, id: u64) {
        self.layers.remove(&id);
    }

    /// 当前总驻留字节数。
    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.layers.values().map(SoftwareLayer::byte_len).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_isolated_layer_composite_is_bit_deterministic_and_matches_inline_fill() {
        let mut layer = SoftwareLayer::new(10, 10);
        // 50% 不透明纯红（预乘 [0.5, 0, 0, 0.5]）覆盖在纯蓝背景上。
        layer.fill_rect_px(2, 2, 8, 8, [0.5, 0.0, 0.0, 0.5]);

        let mut dst_a = vec![0x0000_00FF_u32; 20 * 20];
        let mut dst_b = dst_a.clone();
        layer.composite_into_argb(&mut dst_a, PhysicalSize::new(20, 20), [4, 4], 1.0, None);
        layer.composite_into_argb(&mut dst_b, PhysicalSize::new(20, 20), [4, 4], 1.0, None);

        // 逐位确定性可复现（§3.8.11 #11）。
        assert_eq!(dst_a, dst_b);
        // (4+2, 4+2) = (6, 6) 处应为 0.5 红 + 0.5 蓝 = (128, 0, 128)。
        let px = dst_a[6 * 20 + 6];
        assert_eq!((px >> 16) & 0xFF, 128);
        assert_eq!((px >> 8) & 0xFF, 0);
        assert_eq!(px & 0xFF, 128);
        // 矩形外保持纯蓝不变。
        assert_eq!(dst_a[0], 0x0000_00FF);
    }

    #[test]
    fn cpu_layer_blur_preserves_premultiplied_white_without_dark_halo() {
        let mut layer = SoftwareLayer::new(15, 15);
        layer.fill_rect_px(4, 4, 11, 11, [1.0, 1.0, 1.0, 1.0]);
        layer.blur_in_place(1.5);
        for p in layer.pixels() {
            if p[3] > 1e-4 {
                assert!((p[0] / p[3] - 1.0).abs() < 1e-4);
            }
        }
    }
}
