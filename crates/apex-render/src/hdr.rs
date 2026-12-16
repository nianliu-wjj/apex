//! HDR 多格式管线管理与线性中间目标（见 §3.9）。
//!
//! 路线：所有图层先合成到统一线性 `Rgba16Float` 中间缓冲（`1.0 = SDR 参考白`），
//! 最后由单一 output transform pass 编码到目标表面格式（SDR / scRGB / HDR10），
//! 管线数量与目标格式彻底解耦，避免 `(层格式 × 目标格式)` 组合爆炸与重复 gamma 编码。

use bytemuck::{Pod, Zeroable};

/// 默认 SDR 参考白点亮度（Windows 默认约 200 nits，可经 uniform 动态调整）。
pub const DEFAULT_REF_WHITE_NITS: f32 = 200.0;

/// scRGB 标准参考白（80 nits，线性 `1.0`）。
pub const SCRGB_WHITE_NITS: f32 = 80.0;

/// ST.2084 PQ 峰值亮度（10,000 nits）。
pub const PQ_PEAK_NITS: f32 = 10_000.0;

/// 合成输入源格式类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// 已在线性空间的 RGBA（含硬件解码的 sRGB 与 scRGB）。
    RgbaLinear,
    /// HDR10 ST.2084 PQ 编码（`Rgb10a2Unorm`）。
    Pq10,
    /// 双平面 NV12。
    Nv12,
    /// 外部 YUV。
    ExternalYuv,
}

/// 目标输出表面色彩模式。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetMode {
    /// 标准动态范围表面。
    #[default]
    Sdr,
    /// 线性扩展 scRGB（`Rgba16Float`）。
    ScRgb,
    /// HDR10 PQ 编码（`Rgb10a2Unorm`）。
    Hdr10,
}

impl TargetMode {
    /// 对应 WGSL `override TARGET_MODE: u32` 的常量值。
    #[must_use]
    pub const fn shader_override_value(self) -> u32 {
        match self {
            Self::Sdr => 0,
            Self::ScRgb => 1,
            Self::Hdr10 => 2,
        }
    }
}

/// 合成混合模式键。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendKind {
    /// 标准预乘源覆盖混合。
    Normal,
    /// 预乘线性累加（泛光/粒子）。
    PremultipliedAdd,
}

/// 管线缓存键（见 §3.9.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CompositeKey {
    source: SourceKind,
    target: TargetMode,
    blend: BlendKind,
}

impl CompositeKey {
    /// 构造管线缓存键。
    #[must_use]
    pub const fn new(source: SourceKind, target: TargetMode, blend: BlendKind) -> Self {
        Self {
            source,
            target,
            blend,
        }
    }

    /// 输入源格式。
    #[must_use]
    pub const fn source(&self) -> SourceKind {
        self.source
    }

    /// 输出表面模式。
    #[must_use]
    pub const fn target(&self) -> TargetMode {
        self.target
    }

    /// 混合方式。
    #[must_use]
    pub const fn blend(&self) -> BlendKind {
        self.blend
    }
}

/// Output Transform Pass Uniform 参数。
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct HdrOutputUniform {
    ref_white_nits: f32,
    hardware_srgb_encode: u32,
    _pad: [u32; 2],
}

impl HdrOutputUniform {
    /// 构造 HDR Output Transform uniform 参数。
    #[must_use]
    pub const fn new(ref_white_nits: f32, hardware_srgb_encode: bool) -> Self {
        Self {
            ref_white_nits,
            hardware_srgb_encode: if hardware_srgb_encode { 1 } else { 0 },
            _pad: [0; 2],
        }
    }

    /// SDR 参考白点亮度（nits）。
    #[must_use]
    pub const fn ref_white_nits(&self) -> f32 {
        self.ref_white_nits
    }

    /// 目标表面是否为硬件 sRGB 编码。
    #[must_use]
    pub const fn hardware_srgb_encode(&self) -> bool {
        self.hardware_srgb_encode != 0
    }
}

/// HDR Output Transform WGSL 着色器源码（单个 shader 经 `TARGET_MODE` override 编成三条专用管线）。
pub const HDR_OUTPUT_WGSL: &str = r#"
override TARGET_MODE: u32 = 0u;

struct OutputParams {
    ref_white_nits: f32,
    hardware_srgb_encode: u32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0) var linear_hdr: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> params: OutputParams;

fn pq_encode_scalar(nits: f32) -> f32 {
    let m1 = 2610.0 / 16384.0;
    let m2 = 2523.0 / 4096.0 * 128.0;
    let c1 = 3424.0 / 4096.0;
    let c2 = 2413.0 / 4096.0 * 32.0;
    let c3 = 2392.0 / 4096.0 * 32.0;
    let y = pow(clamp(nits / 10000.0, 0.0, 1.0), m1);
    return pow((c1 + c2 * y) / (1.0 + c3 * y), m2);
}

fn pq_encode(nits: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        pq_encode_scalar(nits.x),
        pq_encode_scalar(nits.y),
        pq_encode_scalar(nits.z),
    );
}

@fragment
fn fs(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let src = textureSample(linear_hdr, samp, uv);
    let rgb = max(src.rgb, vec3<f32>(0.0));
    if (TARGET_MODE == 0u) {
        let mapped = clamp(rgb / (1.0 + rgb), vec3<f32>(0.0), vec3<f32>(1.0));
        if (params.hardware_srgb_encode != 0u) {
            return vec4<f32>(mapped, 1.0);
        }
        return vec4<f32>(pow(mapped, vec3<f32>(1.0 / 2.2)), 1.0);
    } else if (TARGET_MODE == 1u) {
        return vec4<f32>(rgb * (params.ref_white_nits / 80.0), src.a);
    } else {
        return vec4<f32>(pq_encode(rgb * params.ref_white_nits), 1.0);
    }
}
"#;

/// ST.2084 PQ 解码：码值 `e ∈ [0, 1]` → 绝对亮度 nits `[0, 10000]`。
#[must_use]
pub fn pq_decode(e: f32) -> f32 {
    let m1 = 2610.0_f64 / 16384.0;
    let m2 = 2523.0_f64 / 4096.0 * 128.0;
    let c1 = 3424.0_f64 / 4096.0;
    let c2 = 2413.0_f64 / 4096.0 * 32.0;
    let c3 = 2392.0_f64 / 4096.0 * 32.0;
    let clamped = f64::from(e.clamp(0.0, 1.0));
    let p = clamped.powf(1.0 / m2);
    let num = (p - c1).max(0.0);
    let den = (c2 - c3 * p).max(1e-12);
    ((num / den).powf(1.0 / m1) * f64::from(PQ_PEAK_NITS)) as f32
}

/// ST.2084 PQ 编码：绝对亮度 nits `[0, 10000]` → 码值 `[0, 1]`。
#[must_use]
pub fn pq_encode(nits: f32) -> f32 {
    let m1 = 2610.0_f64 / 16384.0;
    let m2 = 2523.0_f64 / 4096.0 * 128.0;
    let c1 = 3424.0_f64 / 4096.0;
    let c2 = 2413.0_f64 / 4096.0 * 32.0;
    let c3 = 2392.0_f64 / 4096.0 * 32.0;
    let y = f64::from((nits / PQ_PEAK_NITS).clamp(0.0, 1.0)).powf(m1);
    (((c1 + c2 * y) / (1.0 + c3 * y)).powf(m2)) as f32
}

/// 将输入层线性色归一化到统一线性空间（`1.0 = SDR 参考白`）。
#[must_use]
pub fn normalize_to_sdr_white(rgb: [f32; 3], source: SourceKind, ref_white_nits: f32) -> [f32; 3] {
    let ref_white = if ref_white_nits.is_finite() && ref_white_nits > 1.0 {
        ref_white_nits
    } else {
        DEFAULT_REF_WHITE_NITS
    };
    match source {
        SourceKind::RgbaLinear => rgb,
        SourceKind::Pq10 => rgb.map(|c| pq_decode(c) / ref_white),
        SourceKind::Nv12 | SourceKind::ExternalYuv => rgb,
    }
}

/// 将 scRGB（1.0 = 80 nits）归一化到相对 SDR 参考白。
#[must_use]
pub fn scrgb_to_relative_white(scrgb: [f32; 3], ref_white_nits: f32) -> [f32; 3] {
    let ref_white = if ref_white_nits.is_finite() && ref_white_nits > 1.0 {
        ref_white_nits
    } else {
        DEFAULT_REF_WHITE_NITS
    };
    let factor = SCRGB_WHITE_NITS / ref_white;
    scrgb.map(|c| c * factor)
}

/// 统一 Output Transform 参考实现（见 §3.9.4，严格防止 SDR 重复 gamma 编码）。
#[must_use]
pub fn output_transform(
    relative_rgb: [f32; 3],
    target: TargetMode,
    ref_white_nits: f32,
    hardware_srgb_target: bool,
) -> [f32; 4] {
    let ref_white = if ref_white_nits.is_finite() && ref_white_nits > 1.0 {
        ref_white_nits
    } else {
        DEFAULT_REF_WHITE_NITS
    };
    let c = relative_rgb.map(|v| v.max(0.0));
    match target {
        TargetMode::Sdr => {
            // Reinhard 色调映射，保留 SDR 范围内高光细节。
            let mapped = c.map(|v| (v / (1.0 + v)).clamp(0.0, 1.0));
            if hardware_srgb_target {
                [mapped[0], mapped[1], mapped[2], 1.0]
            } else {
                let encoded = mapped.map(|v| v.powf(1.0 / 2.2));
                [encoded[0], encoded[1], encoded[2], 1.0]
            }
        }
        TargetMode::ScRgb => {
            let scale = ref_white / SCRGB_WHITE_NITS;
            [c[0] * scale, c[1] * scale, c[2] * scale, 1.0]
        }
        TargetMode::Hdr10 => {
            let encoded = c.map(|v| pq_encode(v * ref_white));
            [encoded[0], encoded[1], encoded[2], 1.0]
        }
    }
}

/// 表面 HDR 格式协商（见 §3.9.5）：优先 HDR10 → scRGB → SDR 回退。
#[must_use]
pub fn negotiate_target_mode(
    supports_rgb10a2_unorm: bool,
    supports_rgba16_float: bool,
    hdr_enabled: bool,
) -> TargetMode {
    if !hdr_enabled {
        return TargetMode::Sdr;
    }
    if supports_rgb10a2_unorm {
        TargetMode::Hdr10
    } else if supports_rgba16_float {
        TargetMode::ScRgb
    } else {
        TargetMode::Sdr
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pq_encode_decode_roundtrip_is_accurate_across_full_hdr_range() {
        for nits in [0.0_f32, 1.0, 18.0, 80.0, 200.0, 1000.0, 4000.0, 10000.0] {
            let code = pq_encode(nits);
            let recovered = pq_decode(code);
            let tol = (nits * 1e-4).max(1e-3);
            assert!(
                (recovered - nits).abs() <= tol,
                "PQ roundtrip failed at {nits} nits: code={code}, recovered={recovered}"
            );
        }
    }

    #[test]
    fn calibration_patches_for_sdr_white_mid_gray_and_bt2408_skin_match_reference() {
        let ref_white = 200.0_f32;
        // 1. SDR 白（相对白 1.0）→ scRGB = 200/80 = 2.5；HDR10 = PQ(200 nits) ≈ 0.5807
        let scrgb_white = output_transform([1.0, 1.0, 1.0], TargetMode::ScRgb, ref_white, false);
        assert!((scrgb_white[0] - 2.5).abs() < 1e-4);

        let hdr10_white = output_transform([1.0, 1.0, 1.0], TargetMode::Hdr10, ref_white, false);
        assert!((hdr10_white[0] - pq_encode(200.0)).abs() < 1e-5);
        assert!((hdr10_white[0] - 0.5807).abs() < 0.002);

        // 2. 0.5 灰在 SDR 硬件 sRGB 与软件 gamma 之间绝不重复编码：
        let sdr_hw = output_transform([0.5, 0.5, 0.5], TargetMode::Sdr, ref_white, true);
        let sdr_sw = output_transform([0.5, 0.5, 0.5], TargetMode::Sdr, ref_white, false);
        assert!((sdr_hw[0] - (0.5 / 1.5)).abs() < 1e-5);
        assert!((sdr_sw[0] - (0.5_f32 / 1.5).powf(1.0 / 2.2)).abs() < 1e-5);

        // 3. BT.2408 肤色（约 70% 相对 SDR 白 ≈ 140 nits）往返 HDR10 保持精确。
        let skin = [0.70, 0.52, 0.42];
        let pq_skin = output_transform(skin, TargetMode::Hdr10, ref_white, false);
        let back = normalize_to_sdr_white(
            [pq_skin[0], pq_skin[1], pq_skin[2]],
            SourceKind::Pq10,
            ref_white,
        );
        for c in 0..3 {
            assert!((back[c] - skin[c]).abs() < 1e-4);
        }
    }

    #[test]
    fn surface_negotiation_falls_back_cleanly_to_sdr_when_hdr_unavailable() {
        assert_eq!(negotiate_target_mode(true, true, true), TargetMode::Hdr10);
        assert_eq!(negotiate_target_mode(false, true, true), TargetMode::ScRgb);
        assert_eq!(negotiate_target_mode(false, false, true), TargetMode::Sdr);
        assert_eq!(negotiate_target_mode(true, true, false), TargetMode::Sdr);
    }
}
