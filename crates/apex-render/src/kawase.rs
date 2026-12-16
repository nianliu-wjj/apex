//! Kawase 降采样链（大半径背景模糊 / 泛光，见 §3.10）。
//!
//! 当模糊半径较大（σ > 16 px）时，Kawase 的 D 链（降采样）+ U 链（上采样并累加细节）
//! 以 O(像素数) 成本近似大半径模糊，成本近似与半径无关；中间缓冲采用线性 `Rgba16Float`
//! 避免带状条纹并天然兼容 HDR。

use bytemuck::{Pod, Zeroable};

/// Kawase uniform 动态偏移最小对齐（字节），确保 D/U 链各 pass 槽位互不覆写。
pub const KAWASE_UNIFORM_ALIGN: usize = 256;

/// Kawase D 链与 U 链 WGSL 着色器源码（见 §3.10.3）。
pub const KAWASE_BLUR_WGSL: &str = r#"
struct P {
    texel: vec2<f32>,
    offset: f32,
    _pad: f32,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> p: P;

@fragment
fn down(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let o = p.texel * p.offset;
    var s = textureSample(src, samp, uv) * 4.0;
    s += textureSample(src, samp, uv + vec2<f32>(-o.x, -o.y));
    s += textureSample(src, samp, uv + vec2<f32>( o.x, -o.y));
    s += textureSample(src, samp, uv + vec2<f32>(-o.x,  o.y));
    s += textureSample(src, samp, uv + vec2<f32>( o.x,  o.y));
    return s / 8.0;
}

@group(0) @binding(0) var coarse: texture_2d<f32>;
@group(0) @binding(1) var fine: texture_2d<f32>;
@group(0) @binding(2) var samp2: sampler;
@group(0) @binding(3) var<uniform> p2: P;

@fragment
fn up(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let o = p2.texel * p2.offset;
    var s = textureSample(coarse, samp2, uv + vec2<f32>(-o.x, 0.0)) * 2.0;
    s += textureSample(coarse, samp2, uv + vec2<f32>( o.x, 0.0)) * 2.0;
    s += textureSample(coarse, samp2, uv + vec2<f32>(0.0, -o.y)) * 2.0;
    s += textureSample(coarse, samp2, uv + vec2<f32>(0.0,  o.y)) * 2.0;
    s += textureSample(coarse, samp2, uv + vec2<f32>(-o.x, -o.y));
    s += textureSample(coarse, samp2, uv + vec2<f32>( o.x, -o.y));
    s += textureSample(coarse, samp2, uv + vec2<f32>(-o.x,  o.y));
    s += textureSample(coarse, samp2, uv + vec2<f32>( o.x,  o.y));
    let upsampled = s / 12.0;
    let detail = textureSample(fine, samp2, uv);
    return mix(upsampled, detail, 0.15);
}
"#;

/// Kawase 单 pass uniform 参数。
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct KawaseUniform {
    texel: [f32; 2],
    offset: f32,
    _pad: f32,
}

impl KawaseUniform {
    /// 源纹理单像素 UV 步长。
    #[must_use]
    pub const fn texel(&self) -> [f32; 2] {
        self.texel
    }

    /// 采样偏移。
    #[must_use]
    pub const fn offset(&self) -> f32 {
        self.offset
    }
}

/// 按 §3.10.2 经验表由模糊半径 σ 决定 Kawase 金字塔级数。
#[must_use]
pub fn kawase_levels(sigma_px: f32) -> usize {
    if !sigma_px.is_finite() || sigma_px <= 0.0 {
        0
    } else if sigma_px <= 8.0 {
        2
    } else if sigma_px <= 16.0 {
        3
    } else if sigma_px <= 32.0 {
        4
    } else {
        5
    }
}

/// 计算从 `D0` 到 `Dn` 各级纹理尺寸（每级减半向上取整，最少 `1×1`）。
#[must_use]
pub fn kawase_pyramid_sizes(width: u32, height: u32, levels: usize) -> Vec<[u32; 2]> {
    let mut sizes = Vec::with_capacity(levels + 1);
    let mut w = width.max(1);
    let mut h = height.max(1);
    sizes.push([w, h]);
    for _ in 0..levels {
        w = w.div_ceil(2).max(1);
        h = h.div_ceil(2).max(1);
        sizes.push([w, h]);
    }
    sizes
}

/// 规划整条 D+U 链的独立 uniform 动态偏移，防止同 submit 互相覆写导致读到错误尺寸。
#[derive(Debug, Clone, PartialEq)]
pub struct KawasePassSchedule {
    pyramid: Vec<[u32; 2]>,
    down_passes: Vec<(u32, KawaseUniform)>,
    up_passes: Vec<(u32, KawaseUniform)>,
}

impl KawasePassSchedule {
    /// 每一级 `D[0..=n]` 的物理尺寸。
    #[must_use]
    pub fn pyramid(&self) -> &[[u32; 2]] {
        &self.pyramid
    }

    /// D 链每一步的 `(dynamic_offset_bytes, uniform)`。
    #[must_use]
    pub fn down_passes(&self) -> &[(u32, KawaseUniform)] {
        &self.down_passes
    }

    /// U 链每一步的 `(dynamic_offset_bytes, uniform)`。
    #[must_use]
    pub fn up_passes(&self) -> &[(u32, KawaseUniform)] {
        &self.up_passes
    }
}

/// 生成一次完整 Kawase D+U 模糊链的 pass 调度表。
#[must_use]
pub fn plan_kawase_chain(width: u32, height: u32, sigma_px: f32) -> KawasePassSchedule {
    let levels = kawase_levels(sigma_px);
    let pyramid = kawase_pyramid_sizes(width, height, levels);
    let mut down_passes = Vec::with_capacity(levels);
    let mut up_passes = Vec::with_capacity(levels);
    let mut slot = 0u32;

    for &[sw, sh] in pyramid.iter().take(levels) {
        let uniform = KawaseUniform {
            texel: [1.0 / sw as f32, 1.0 / sh as f32],
            offset: 0.5,
            _pad: 0.0,
        };
        down_passes.push((slot * KAWASE_UNIFORM_ALIGN as u32, uniform));
        slot += 1;
    }

    for i in (0..levels).rev() {
        let [cw, ch] = pyramid[i + 1];
        let uniform = KawaseUniform {
            texel: [1.0 / cw as f32, 1.0 / ch as f32],
            offset: 1.0,
            _pad: 0.0,
        };
        up_passes.push((slot * KAWASE_UNIFORM_ALIGN as u32, uniform));
        slot += 1;
    }

    KawasePassSchedule {
        pyramid,
        down_passes,
        up_passes,
    }
}

/// 确定性 CPU 线性空间 Kawase D+U 降采样模糊参考实现（用于无黑屏断言与 GPU 对照）。
#[must_use]
pub fn kawase_blur_linear(
    src: &[[f32; 4]],
    width: usize,
    height: usize,
    sigma_px: f32,
) -> Vec<[f32; 4]> {
    if width == 0 || height == 0 || src.len() != width * height {
        return Vec::new();
    }
    let levels = kawase_levels(sigma_px);
    if levels == 0 {
        return src.to_vec();
    }

    let mut down_chain: Vec<(usize, usize, Vec<[f32; 4]>)> = Vec::with_capacity(levels + 1);
    down_chain.push((width, height, src.to_vec()));

    for _ in 0..levels {
        let Some((sw, sh, prev)) = down_chain.last() else {
            break;
        };
        let dw = sw.div_ceil(2).max(1);
        let dh = sh.div_ceil(2).max(1);
        let mut next = vec![[0.0_f32; 4]; dw * dh];
        for y in 0..dh {
            let v = (y as f32 + 0.5) / dh as f32;
            for x in 0..dw {
                let u = (x as f32 + 0.5) / dw as f32;
                let ox = 0.5 / *sw as f32;
                let oy = 0.5 / *sh as f32;
                let c = sample_bilinear(prev, *sw, *sh, u, v);
                let s0 = sample_bilinear(prev, *sw, *sh, u - ox, v - oy);
                let s1 = sample_bilinear(prev, *sw, *sh, u + ox, v - oy);
                let s2 = sample_bilinear(prev, *sw, *sh, u - ox, v + oy);
                let s3 = sample_bilinear(prev, *sw, *sh, u + ox, v + oy);
                let mut acc = [0.0_f32; 4];
                for ch in 0..4 {
                    acc[ch] = (c[ch] * 4.0 + s0[ch] + s1[ch] + s2[ch] + s3[ch]) / 8.0;
                }
                next[y * dw + x] = acc;
            }
        }
        down_chain.push((dw, dh, next));
    }

    let Some(mut cur) = down_chain.last().map(|(_, _, data)| data.clone()) else {
        return src.to_vec();
    };
    for level in (0..levels).rev() {
        let (cw, ch, _) = down_chain[level + 1];
        let (fw, fh, ref fine) = down_chain[level];
        let mut next = vec![[0.0_f32; 4]; fw * fh];
        let ox = 1.0 / cw as f32;
        let oy = 1.0 / ch as f32;
        for y in 0..fh {
            let v = (y as f32 + 0.5) / fh as f32;
            for x in 0..fw {
                let u = (x as f32 + 0.5) / fw as f32;
                let n0 = sample_bilinear(&cur, cw, ch, u - ox, v);
                let n1 = sample_bilinear(&cur, cw, ch, u + ox, v);
                let n2 = sample_bilinear(&cur, cw, ch, u, v - oy);
                let n3 = sample_bilinear(&cur, cw, ch, u, v + oy);
                let d0 = sample_bilinear(&cur, cw, ch, u - ox, v - oy);
                let d1 = sample_bilinear(&cur, cw, ch, u + ox, v - oy);
                let d2 = sample_bilinear(&cur, cw, ch, u - ox, v + oy);
                let d3 = sample_bilinear(&cur, cw, ch, u + ox, v + oy);
                let detail = fine[y * fw + x];
                let mut acc = [0.0_f32; 4];
                for ch_idx in 0..4 {
                    let up = ((n0[ch_idx] + n1[ch_idx] + n2[ch_idx] + n3[ch_idx]) * 2.0
                        + d0[ch_idx]
                        + d1[ch_idx]
                        + d2[ch_idx]
                        + d3[ch_idx])
                        / 12.0;
                    // 混合细节，避免只剩最粗层出现果冻感（§3.10.2）。
                    acc[ch_idx] = up * 0.85 + detail[ch_idx] * 0.15;
                }
                next[y * fw + x] = acc;
            }
        }
        cur = next;
    }
    cur
}

fn sample_bilinear(img: &[[f32; 4]], w: usize, h: usize, u: f32, v: f32) -> [f32; 4] {
    let fx = (u.clamp(0.0, 1.0) * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let fy = (v.clamp(0.0, 1.0) * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let p00 = img[y0 * w + x0];
    let p10 = img[y0 * w + x1];
    let p01 = img[y1 * w + x0];
    let p11 = img[y1 * w + x1];
    let mut out = [0.0_f32; 4];
    for c in 0..4 {
        let top = p00[c] * (1.0 - tx) + p10[c] * tx;
        let bot = p01[c] * (1.0 - tx) + p11[c] * tx;
        out[c] = top * (1.0 - ty) + bot * ty;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kawase_levels_and_uniform_slots_match_spec_without_overlap() {
        assert_eq!(kawase_levels(4.0), 2);
        assert_eq!(kawase_levels(16.0), 3);
        assert_eq!(kawase_levels(24.0), 4);
        assert_eq!(kawase_levels(40.0), 5);

        let plan = plan_kawase_chain(1920, 1080, 24.0);
        assert_eq!(plan.pyramid.len(), 5);
        assert_eq!(plan.pyramid[1], [960, 540]);
        assert_eq!(plan.down_passes.len(), 4);
        assert_eq!(plan.up_passes.len(), 4);

        let mut offsets: Vec<u32> = plan
            .down_passes
            .iter()
            .chain(plan.up_passes.iter())
            .map(|(o, _)| *o)
            .collect();
        offsets.sort_unstable();
        offsets.dedup();
        assert_eq!(
            offsets.len(),
            8,
            "every D/U pass must occupy its own 256B slot"
        );
        assert!(offsets.iter().all(|o| o % 256 == 0));
    }

    #[test]
    fn kawase_linear_preserves_constant_color_without_blackout() {
        let color = [0.6, 0.4, 0.2, 1.0];
        let src = vec![color; 32 * 32];
        let blurred = kawase_blur_linear(&src, 32, 32, 20.0);
        assert_eq!(blurred.len(), src.len());
        for px in &blurred {
            for c in 0..4 {
                assert!(
                    (px[c] - color[c]).abs() < 1e-3,
                    "constant field drifted: expected {}, got {}",
                    color[c],
                    px[c]
                );
            }
        }
    }
}
