//! Deterministic, screen-capture-free software backdrop materials (Mica, MicaAlt, Acrylic,
//! Glass, Smoke) with low-frequency color fields and cached 96x96 grain noise.

use std::sync::LazyLock;

use apex_base::core::{Color, PhysicalSize};

const GRAIN_SIZE: usize = 96;

/// 预生成 96×96 确定性哈希噪声纹理，零运行时随机数分配且跨帧完全稳定。
static GRAIN_TILE: LazyLock<[i16; GRAIN_SIZE * GRAIN_SIZE]> = LazyLock::new(|| {
    let mut tile = [0i16; GRAIN_SIZE * GRAIN_SIZE];
    for y in 0..GRAIN_SIZE {
        for x in 0..GRAIN_SIZE {
            let mut h = (x as u32).wrapping_mul(374_761_393)
                ^ (y as u32).wrapping_mul(668_265_263)
                ^ 0x9e37_79b9;
            h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
            h ^= h >> 16;
            tile[y * GRAIN_SIZE + x] = ((h & 0xff) as i16) - 128;
        }
    }
    tile
});

/// Five surface material presets aligned with native desktop backdrop semantics.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MaterialKind {
    /// Subtle wallpaper-inspired low-frequency tint responding to window focus.
    #[default]
    Mica,
    /// Deeper tabbed-titlebar variant of Mica.
    MicaAlt,
    /// Frosted translucent tint with cached grain texture.
    Acrylic,
    /// Specular glass sheen with subtle vertical luminosity gradient.
    Glass,
    /// Dimming modal scrim overlay.
    Smoke,
}

/// Configuration for deterministic opaque software material synthesis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialSurfaceParams {
    kind: MaterialKind,
    tint: Color,
    luminosity: f32,
    tint_opacity: f32,
    focused: bool,
    grain_strength: f32,
}

impl MaterialSurfaceParams {
    /// Creates default parameters for `kind`.
    #[must_use]
    pub const fn new(kind: MaterialKind) -> Self {
        let (tint, luminosity, tint_opacity, grain_strength) = match kind {
            MaterialKind::Mica => (Color::rgb(243, 245, 249), 0.90, 0.80, 0.015),
            MaterialKind::MicaAlt => (Color::rgb(232, 236, 244), 0.85, 0.86, 0.015),
            MaterialKind::Acrylic => (Color::rgb(248, 250, 252), 0.82, 0.72, 0.045),
            MaterialKind::Glass => (Color::rgb(240, 246, 255), 0.78, 0.65, 0.025),
            MaterialKind::Smoke => (Color::rgb(24, 28, 36), 0.50, 0.60, 0.0),
        };
        Self {
            kind,
            tint,
            luminosity,
            tint_opacity,
            focused: true,
            grain_strength,
        }
    }

    /// Sets the material base tint color.
    #[must_use]
    pub const fn with_tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    /// Sets whether the window currently has focus (unfocused Mica flattens cleanly).
    #[must_use]
    pub const fn with_focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets tint opacity in `0.0..=1.0`.
    #[must_use]
    pub fn with_tint_opacity(mut self, opacity: f32) -> Self {
        self.tint_opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            0.8
        };
        self
    }

    /// Configured material preset.
    #[must_use]
    pub const fn kind(self) -> MaterialKind {
        self.kind
    }
}

/// Renders a fully opaque, frame-deterministic `0x00RRGGBB` software material surface without
/// capturing the screen or invoking expensive per-frame CPU Gaussian blur.
#[must_use]
pub fn render_material_backdrop(size: PhysicalSize, params: MaterialSurfaceParams) -> Vec<u32> {
    let width = *size.width() as usize;
    let height = *size.height() as usize;
    let total = width.saturating_mul(height);
    if total == 0 {
        return Vec::new();
    }
    let tr = f32::from(*params.tint.red());
    let tg = f32::from(*params.tint.green());
    let tb = f32::from(*params.tint.blue());
    // 失焦时 Mica/MicaAlt 自动退化为柔和中性底色，还原桌面原生焦点反馈。
    let field_weight = if params.focused {
        match params.kind {
            MaterialKind::Mica => 0.14,
            MaterialKind::MicaAlt => 0.20,
            MaterialKind::Acrylic => 0.18,
            MaterialKind::Glass => 0.24,
            MaterialKind::Smoke => 0.04,
        }
    } else {
        0.02
    };
    let grain = &*GRAIN_TILE;
    let inv_w = 1.0 / (width.max(1) as f32);
    let inv_h = 1.0 / (height.max(1) as f32);

    let mut out = vec![0u32; total];
    for y in 0..height {
        let ny = y as f32 * inv_h;
        let gy = (y % GRAIN_SIZE) * GRAIN_SIZE;
        for x in 0..width {
            let nx = x as f32 * inv_w;
            // 低频柔和色场（无截屏依赖，VM/远程桌面下帧间完全一致）。
            let wave_r = ((nx * 2.4 + ny * 1.1).sin() * 0.5 + 0.5) * 255.0;
            let wave_g = ((nx * 1.7 - ny * 2.1).cos() * 0.5 + 0.5) * 255.0;
            let wave_b = ((nx * 1.3 + ny * 2.7).sin() * 0.5 + 0.5) * 255.0;

            let noise = f32::from(grain[gy + (x % GRAIN_SIZE)]) * params.grain_strength;
            let mix = (params.tint_opacity * params.luminosity).clamp(0.0, 1.0);
            let r = (tr * mix
                + wave_r * field_weight
                + tr * (1.0 - mix - field_weight).max(0.0)
                + noise)
                .round()
                .clamp(0.0, 255.0) as u8;
            let g = (tg * mix
                + wave_g * field_weight
                + tg * (1.0 - mix - field_weight).max(0.0)
                + noise)
                .round()
                .clamp(0.0, 255.0) as u8;
            let b = (tb * mix
                + wave_b * field_weight
                + tb * (1.0 - mix - field_weight).max(0.0)
                + noise)
                .round()
                .clamp(0.0, 255.0) as u8;
            out[y * width + x] = Color::rgb(r, g, b).rgb32();
        }
    }
    out
}
