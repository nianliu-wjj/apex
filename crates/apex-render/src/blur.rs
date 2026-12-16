//! 两趟可分离高斯模糊（见 §3.8.4）。
//!
//! 关键不变量：
//! - **预乘 alpha 直接卷积**（禁止反预乘再模糊，杜绝半透明边缘黑边）；
//! - **透明边缘填充** `pad = ceil(3σ)`，避免 `ClampToEdge` 拖出硬边；
//! - **大半径降采样**：σ > 6 px 时先降到 1/2 或 1/4 分辨率做两趟，成本降 4–16×；
//! - **Uniform 动态偏移对齐**：H/V 两趟使用独立 256 字节对齐槽，禁止同一 submit 内互相覆写。

use bytemuck::{Pod, Zeroable};

/// 动态 uniform 最小对齐步长（wgpu 规范下限 256 字节）。
pub const BLUR_UNIFORM_ALIGN: usize = 256;

/// 最大卷积核半径（物理像素，防止寄存器压力爆炸）。
pub const MAX_BLUR_RADIUS_PX: i32 = 63;

/// 两趟可分离高斯模糊 WGSL 着色器（H/V 两趟共享同一源码，仅 `dir` 不同）。
pub const SEPARABLE_BLUR_WGSL: &str = r#"
struct Blur {
    dir: vec2<f32>,
    texel: vec2<f32>,
    radius: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> b: Blur;

@fragment
fn fs(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let sigma = max(b.radius / 3.0, 1e-4);
    let step = b.texel * b.dir;
    let n = clamp(i32(b.radius), 1, 63);
    var acc = vec4<f32>(0.0);
    var total = 0.0;
    for (var i = -n; i <= n; i++) {
        let x = f32(i);
        let w = exp(-x * x / (2.0 * sigma * sigma));
        acc += textureSampleLevel(src, samp, uv + step * x, 0.0) * w;
        total += w;
    }
    return acc / total;
}
"#;

/// 单趟模糊 uniform 参数（与 WGSL `struct Blur` 布局严格一致）。
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct BlurUniform {
    dir: [f32; 2],
    texel: [f32; 2],
    radius: f32,
    _pad: [f32; 3],
}

impl BlurUniform {
    /// 采样方向。
    #[must_use]
    pub const fn dir(&self) -> [f32; 2] {
        self.dir
    }

    /// 目标纹理单像素 UV 步长。
    #[must_use]
    pub const fn texel(&self) -> [f32; 2] {
        self.texel
    }

    /// 物理像素模糊半径。
    #[must_use]
    pub const fn radius(&self) -> f32 {
        self.radius
    }

    /// 构造水平与垂直两趟独立的 uniform 描述。
    #[must_use]
    pub fn horizontal_and_vertical(width: u32, height: u32, sigma_px: f32) -> (Self, Self) {
        let texel = [1.0 / width.max(1) as f32, 1.0 / height.max(1) as f32];
        let radius = (sigma_px.max(0.0) * 3.0).clamp(1.0, MAX_BLUR_RADIUS_PX as f32);
        let h = Self {
            dir: [1.0, 0.0],
            texel,
            radius,
            _pad: [0.0; 3],
        };
        let v = Self {
            dir: [0.0, 1.0],
            texel,
            radius,
            _pad: [0.0; 3],
        };
        (h, v)
    }
}

/// H/V 两趟模糊的动态偏移规划（确保同一 `queue.submit` 内绝不覆写彼此 uniform）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlurPassPlan {
    h_offset_bytes: u32,
    v_offset_bytes: u32,
    downsample_factor: u32,
    pad_px: u32,
}

impl BlurPassPlan {
    /// H pass 动态 uniform 字节偏移（256 字节对齐）。
    #[must_use]
    pub const fn h_offset_bytes(&self) -> u32 {
        self.h_offset_bytes
    }

    /// V pass 动态 uniform 字节偏移（256 字节对齐）。
    #[must_use]
    pub const fn v_offset_bytes(&self) -> u32 {
        self.v_offset_bytes
    }

    /// 推荐降采样倍数（1 / 2 / 4）。
    #[must_use]
    pub const fn downsample_factor(&self) -> u32 {
        self.downsample_factor
    }

    /// 透明边缘外扩像素 `ceil(3σ)`。
    #[must_use]
    pub const fn pad_px(&self) -> u32 {
        self.pad_px
    }
}

/// 计算防止 `ClampToEdge` 硬边所需的透明边缘填充 `ceil(3σ)`（见 §3.8.4）。
#[must_use]
pub fn blur_padding_px(sigma_px: f32) -> u32 {
    if !sigma_px.is_finite() || sigma_px <= 0.0 {
        return 0;
    }
    (sigma_px * 3.0).ceil().min(256.0) as u32
}

/// 大半径降采样倍率决策：σ ≤ 6 → 1×；6 < σ ≤ 12 → 2×；σ > 12 → 4×。
#[must_use]
pub fn blur_downsample_factor(sigma_px: f32) -> u32 {
    if !sigma_px.is_finite() || sigma_px <= 6.0 {
        1
    } else if sigma_px <= 12.0 {
        2
    } else {
        4
    }
}

/// 为指定图层索引规划互不冲突的 H/V uniform 偏移与降采样策略。
#[must_use]
pub fn plan_blur_passes(layer_slot: u32, sigma_px: f32) -> BlurPassPlan {
    let base = layer_slot
        .saturating_mul(2)
        .saturating_mul(BLUR_UNIFORM_ALIGN as u32);
    BlurPassPlan {
        h_offset_bytes: base,
        v_offset_bytes: base.saturating_add(BLUR_UNIFORM_ALIGN as u32),
        downsample_factor: blur_downsample_factor(sigma_px),
        pad_px: blur_padding_px(sigma_px),
    }
}

/// 计算归一化一维高斯权重表（长度 `2 * radius + 1`）。
#[must_use]
pub fn gaussian_weights(sigma_px: f32) -> Vec<f32> {
    if !sigma_px.is_finite() || sigma_px <= 1e-4 {
        return vec![1.0];
    }
    let radius = ((sigma_px * 3.0).ceil() as i32).clamp(1, MAX_BLUR_RADIUS_PX);
    let denom = 2.0 * sigma_px * sigma_px;
    let mut weights = Vec::with_capacity((radius * 2 + 1) as usize);
    let mut total = 0.0_f32;
    for i in -radius..=radius {
        let x = i as f32;
        let w = (-x * x / denom).exp();
        weights.push(w);
        total += w;
    }
    for w in &mut weights {
        *w /= total;
    }
    weights
}

/// 确定性两趟可分离预乘 alpha 高斯模糊（CPU 同构与 GPU 像素对照基线）。
///
/// 输入/输出均为 `[r, g, b, a]` 预乘浮点缓冲（长度 `width * height`）。
/// 整体对 RGBA 四通道直接卷积，绝不反预乘，保证半透明边缘无黑边。
#[must_use]
pub fn blur_premultiplied_rgba(
    src: &[[f32; 4]],
    width: usize,
    height: usize,
    sigma_px: f32,
) -> Vec<[f32; 4]> {
    if width == 0 || height == 0 || src.len() != width * height {
        return Vec::new();
    }
    let weights = gaussian_weights(sigma_px);
    if weights.len() == 1 {
        return src.to_vec();
    }
    let radius = (weights.len() / 2) as isize;
    let mut temp = vec![[0.0_f32; 4]; width * height];
    let mut dst = vec![[0.0_f32; 4]; width * height];

    // H pass: src -> temp
    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            let mut acc = [0.0_f32; 4];
            for (k, &w) in weights.iter().enumerate() {
                let sx = (x as isize + k as isize - radius).clamp(0, width as isize - 1) as usize;
                let p = src[row + sx];
                for c in 0..4 {
                    acc[c] += p[c] * w;
                }
            }
            temp[row + x] = acc;
        }
    }

    // V pass: temp -> dst
    for y in 0..height {
        for x in 0..width {
            let mut acc = [0.0_f32; 4];
            for (k, &w) in weights.iter().enumerate() {
                let sy = (y as isize + k as isize - radius).clamp(0, height as isize - 1) as usize;
                let p = temp[sy * width + x];
                for c in 0..4 {
                    acc[c] += p[c] * w;
                }
            }
            dst[y * width + x] = acc;
        }
    }
    dst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplied_blur_never_creates_dark_fringe_on_transparent_edge() {
        // 纯白不透明方块放在全透明背景中（预乘色均满足 r==g==b==a），
        // 模糊后任意像素的 r/a 必须严格保持 1.0，绝不出现反预乘黑边。
        let (w, h) = (25, 25);
        let pad = blur_padding_px(2.0) as usize;
        assert_eq!(pad, 6);
        let mut img = vec![[0.0_f32; 4]; w * h];
        for y in pad..(h - pad) {
            for x in pad..(w - pad) {
                img[y * w + x] = [1.0, 1.0, 1.0, 1.0];
            }
        }
        let blurred = blur_premultiplied_rgba(&img, w, h, 2.0);
        for p in &blurred {
            if p[3] > 1e-4 {
                let unpremul_r = p[0] / p[3];
                assert!(
                    (unpremul_r - 1.0).abs() < 1e-4,
                    "dark fringe detected: r={} a={}",
                    p[0],
                    p[3]
                );
            }
        }
        // 外扩 pad = ceil(3σ) 后最外圈边缘接近 0，无硬边裁断。
        assert!(blurred[0][3] < 0.01);
    }

    #[test]
    fn blur_pass_plan_assigns_distinct_256_byte_aligned_offsets() {
        let p0 = plan_blur_passes(0, 4.0);
        let p1 = plan_blur_passes(1, 10.0);
        assert_eq!(p0.h_offset_bytes % 256, 0);
        assert_eq!(p0.v_offset_bytes % 256, 0);
        assert_ne!(p0.h_offset_bytes, p0.v_offset_bytes);
        assert!(p1.h_offset_bytes >= p0.v_offset_bytes + 256);
        assert_eq!(p0.downsample_factor, 1);
        assert_eq!(p1.downsample_factor, 2);
        assert_eq!(blur_downsample_factor(20.0), 4);
    }
}
