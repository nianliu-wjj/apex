use std::sync::LazyLock;

use apex_macros::{AllArgsConstructor, Getter, Setter};

/// Every source channel is a byte; share the exact transfer curve between text, quads and contrast.
static LINEAR_SRGB: LazyLock<[f64; 256]> = LazyLock::new(|| {
    std::array::from_fn(|channel| {
        let encoded = channel as f64 / 255.0;
        if encoded <= 0.04045 {
            encoded / 12.92
        } else {
            ((encoded + 0.055) / 1.055).powf(2.4)
        }
    })
});

/// An opaque sRGB color.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Getter, Setter, AllArgsConstructor)]
pub struct Color {
    red: u8,
    green: u8,
    blue: u8,
}

impl Color {
    /// Creates an opaque color from encoded sRGB channels.
    #[must_use]
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Packs sRGB as `0x00RRGGBB` for native software presentation.
    #[must_use]
    pub const fn rgb32(self) -> u32 {
        ((self.red as u32) << 16) | ((self.green as u32) << 8) | self.blue as u32
    }

    /// Returns RGB channels as normalized values in linear light.
    #[must_use]
    pub fn linear_rgb(self) -> [f64; 3] {
        let table = &*LINEAR_SRGB;
        [self.red, self.green, self.blue].map(|channel| table[usize::from(channel)])
    }

    /// Creates an sRGB [`Color`] from normalized linear-light `[r, g, b]` channels.
    #[must_use]
    pub fn from_linear_rgb(linear: [f64; 3]) -> Self {
        let [r, g, b] = linear.map(encode_srgb_channel);
        Self::rgb(r, g, b)
    }

    /// Computes WCAG 2.1 relative luminance in `0.0..=1.0`.
    #[must_use]
    pub fn relative_luminance(self) -> f64 {
        let [r, g, b] = self.linear_rgb();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// Computes WCAG 2.1 contrast ratio against `other` in `1.0..=21.0`.
    #[must_use]
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (bright + 0.05) / (dark + 0.05)
    }

    /// Returns whether `self` and `other` meet WCAG AA normal-text contrast (`>= 4.5:1`).
    #[must_use]
    pub fn meets_wcag_aa(self, other: Self) -> bool {
        self.contrast_ratio(other) >= 4.5
    }

    /// Returns whether `self` and `other` meet WCAG AA large-text / UI contrast (`>= 3.0:1`).
    #[must_use]
    pub fn meets_wcag_aa_large(self, other: Self) -> bool {
        self.contrast_ratio(other) >= 3.0
    }

    /// Adjusts lightness in OKLab space until contrast against `background` reaches `target_ratio`.
    ///
    /// Preserves hue/chroma as closely as possible and falls back to black/white if needed.
    #[must_use]
    pub fn lift_contrast(self, background: Self, target_ratio: f64) -> Self {
        let target = if target_ratio.is_finite() {
            target_ratio.clamp(1.0, 21.0)
        } else {
            4.5
        };
        if self.contrast_ratio(background) >= target {
            return self;
        }
        // 根据背景亮度决定向更亮（L -> 1.0）还是更暗（L -> 0.0）方向二分拉升对比度。
        let bg_lum = background.relative_luminance();
        let lighten = bg_lum < 0.179;
        let base = OklabColor::from_color(self);
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        let mut best = if lighten {
            Self::rgb(255, 255, 255)
        } else {
            Self::rgb(0, 0, 0)
        };
        for _ in 0..18 {
            let mid = (lo + hi) * 0.5;
            let l = if lighten {
                base.lightness + (1.0 - base.lightness) * mid
            } else {
                base.lightness * (1.0 - mid)
            };
            // 极端亮度下按比例收敛色度，防止 sRGB 裁剪偏色。
            let chroma_scale = (1.0 - mid * 0.65).clamp(0.0, 1.0);
            let candidate =
                OklabColor::new(l, base.a * chroma_scale, base.b * chroma_scale).to_color();
            if candidate.contrast_ratio(background) >= target {
                best = candidate;
                hi = mid;
            } else {
                lo = mid;
            }
        }
        if best.contrast_ratio(background) >= target {
            best
        } else {
            let white = Self::rgb(255, 255, 255);
            let black = Self::rgb(0, 0, 0);
            if white.contrast_ratio(background) >= black.contrast_ratio(background) {
                white
            } else {
                black
            }
        }
    }

    /// Converts polar OKLCH coordinates (`lightness` in `0.0..=1.0`, `chroma >= 0.0`,
    /// `hue_deg` in degrees) into clamped sRGB [`Color`] (`tw.token.colors` / `uno.token.wind4.colors`).
    #[must_use]
    pub fn from_oklch(lightness: f64, chroma: f64, hue_deg: f64) -> Self {
        let l = if lightness.is_finite() {
            lightness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let c = if chroma.is_finite() {
            chroma.max(0.0)
        } else {
            0.0
        };
        let rad = if hue_deg.is_finite() {
            hue_deg.to_radians()
        } else {
            0.0
        };
        OklabColor::new(l, c * rad.cos(), c * rad.sin()).to_color()
    }

    /// Perceptually uniform OKLab color interpolation (`color-mix(in oklab, self, other)`).
    #[must_use]
    pub fn mix_oklab(self, other: Self, ratio: f64) -> Self {
        OklabColor::from_color(self)
            .lerp(OklabColor::from_color(other), ratio)
            .to_color()
    }

    /// Derives interactive state colors (`base`, `hover`, `pressed`, `subtle`, `border`, `on_accent`)
    /// from a single seed accent color for light or dark surfaces.
    #[must_use]
    pub fn derive_interactive_palette(self, dark_surface: bool) -> SeedPalette {
        let base_lab = OklabColor::from_color(self);
        // 暗色背景上 hover 略提亮、pressed 略压暗；浅色背景上相反，保证直观反馈。
        let hover_l = if dark_surface {
            (base_lab.lightness + 0.07).min(0.96)
        } else {
            (base_lab.lightness - 0.06).max(0.08)
        };
        let pressed_l = if dark_surface {
            (base_lab.lightness - 0.06).max(0.08)
        } else {
            (base_lab.lightness - 0.13).max(0.05)
        };
        let subtle_target = if dark_surface {
            OklabColor::from_color(Self::rgb(24, 28, 36))
        } else {
            OklabColor::from_color(Self::rgb(248, 250, 252))
        };
        let hover = OklabColor::new(hover_l, base_lab.a, base_lab.b).to_color();
        let pressed = OklabColor::new(pressed_l, base_lab.a, base_lab.b).to_color();
        let subtle = subtle_target.lerp(base_lab, 0.18).to_color();
        let border = subtle_target.lerp(base_lab, 0.45).to_color();
        let white = Self::rgb(255, 255, 255);
        let black = Self::rgb(12, 15, 20);
        let preferred_on = if white.contrast_ratio(self) >= black.contrast_ratio(self) {
            white
        } else {
            black
        };
        let on_accent = preferred_on.lift_contrast(self, 4.5);
        SeedPalette {
            base: self,
            hover,
            pressed,
            subtle,
            border,
            on_accent,
        }
    }
}

/// Interactive state palette derived from a single accent seed color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Getter, Setter, AllArgsConstructor)]
pub struct SeedPalette {
    base: Color,
    hover: Color,
    pressed: Color,
    subtle: Color,
    border: Color,
    on_accent: Color,
}

/// Perceptually uniform OKLab color coordinates for smooth theme transitions and contrast lifting.
#[derive(Debug, Clone, Copy, PartialEq, Getter, Setter)]
pub struct OklabColor {
    lightness: f64,
    a: f64,
    b: f64,
}

impl OklabColor {
    /// Creates an OKLab color from `(lightness, a, b)` coordinates.
    #[must_use]
    pub const fn new(lightness: f64, a: f64, b: f64) -> Self {
        Self { lightness, a, b }
    }

    /// Converts an sRGB [`Color`] into OKLab coordinates using Björn Ottosson's reference matrices.
    #[must_use]
    pub fn from_color(color: Color) -> Self {
        let [r, g, b] = color.linear_rgb();
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
        Self {
            lightness: 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
            a: 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
            b: 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
        }
    }

    /// Linearly interpolates between `self` and `other` in OKLab space, clamping `t` to `0.0..=1.0`.
    #[must_use]
    pub fn lerp(self, other: Self, t: f64) -> Self {
        let factor = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            lightness: self.lightness + (other.lightness - self.lightness) * factor,
            a: self.a + (other.a - self.a) * factor,
            b: self.b + (other.b - self.b) * factor,
        }
    }

    /// Converts OKLab coordinates back to clamped sRGB [`Color`].
    #[must_use]
    pub fn to_color(self) -> Color {
        let l_ = self.lightness + 0.396_337_777_4 * self.a + 0.215_803_757_3 * self.b;
        let m_ = self.lightness - 0.105_561_345_8 * self.a - 0.063_854_172_8 * self.b;
        let s_ = self.lightness - 0.089_484_177_5 * self.a - 1.291_485_548_0 * self.b;
        let l = l_ * l_ * l_;
        let m = m_ * m_ * m_;
        let s = s_ * s_ * s_;
        let r = 4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s;
        let g = -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s;
        let b = -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s;
        Color::from_linear_rgb([r, g, b])
    }
}

fn encode_srgb_channel(linear: f64) -> u8 {
    let clamped = linear.clamp(0.0, 1.0);
    let encoded = if clamped <= 0.003_130_8 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

/// A straight-alpha sRGB color.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Getter, Setter, AllArgsConstructor)]
pub struct Rgba {
    color: Color,
    alpha: u8,
}

impl From<Color> for Rgba {
    fn from(color: Color) -> Self {
        Self { color, alpha: 255 }
    }
}

impl Rgba {
    /// Creates a straight-alpha sRGB color from `color` and opacity `alpha`.
    #[must_use]
    pub const fn new(color: Color, alpha: u8) -> Self {
        Self { color, alpha }
    }

    /// Scales alpha by normalized opacity `fraction` (`0.0..=1.0`), matching Tailwind `/50` syntax.
    #[must_use]
    pub fn with_alpha_fraction(self, fraction: f32) -> Self {
        let f = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            1.0
        };
        Self {
            color: self.color,
            alpha: (f32::from(self.alpha) * f).round().clamp(0.0, 255.0) as u8,
        }
    }

    /// Returns encoded sRGB `[r, g, b, a]` with premultiplied alpha for color interpolation.
    #[must_use]
    pub fn srgb_premultiplied(self) -> [f32; 4] {
        let a = f32::from(self.alpha) / 255.0;
        let [r, g, b] =
            [self.color.red, self.color.green, self.color.blue].map(|c| f32::from(c) / 255.0 * a);
        [r, g, b, a]
    }

    /// Returns linear-light `[r, g, b, a]` with premultiplied alpha.
    #[must_use]
    pub fn linear_premultiplied(self) -> [f32; 4] {
        let [r, g, b] = self.color.linear_rgb();
        let a = f32::from(self.alpha) / 255.0;
        [r as f32 * a, g as f32 * a, b as f32 * a, a]
    }
}
