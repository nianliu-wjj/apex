//! CSS `filter` utilities: Tailwind blur/brightness/contrast/grayscale/
//! hue-rotate/invert/saturate/sepia chain applied to an element's own paint.
//!
//! 限制：颜色滤波直接烘焙到该节点自身的背景/前景/边框颜色；不包含子节点，
//! blur 以 SDF 边缘衰减近似，不是离屏高斯模糊（见 `blur()` 文档）。

use apex::core::{Color, Rgba};

use super::utility_engine::EffectsTokens;

/// One parsed filter utility contribution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterOp {
    /// `filter-none`: resets the whole chain.
    None,
    /// `grayscale` / `grayscale-0`, amount in `0..=1`.
    Grayscale(f32),
    /// `invert` / `invert-0`, amount in `0..=1`.
    Invert(f32),
    /// `sepia` / `sepia-0`, amount in `0..=1`.
    Sepia(f32),
    /// `brightness-*`, multiplier (`1.0` neutral).
    Brightness(f32),
    /// `contrast-*`, multiplier (`1.0` neutral).
    Contrast(f32),
    /// `saturate-*`, multiplier (`1.0` neutral).
    Saturate(f32),
    /// `hue-rotate-*`, degrees (`0.0` neutral).
    HueRotate(f32),
    /// `blur-*`, logical pixels.
    Blur(f32),
}

/// Accumulated CSS filter chain for one element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterSpec {
    blur: f32,
    brightness: f32,
    contrast: f32,
    grayscale: f32,
    hue_rotate: f32,
    invert: f32,
    saturate: f32,
    sepia: f32,
}

impl Default for FilterSpec {
    fn default() -> Self {
        Self {
            blur: 0.0,
            brightness: 1.0,
            contrast: 1.0,
            grayscale: 0.0,
            hue_rotate: 0.0,
            invert: 0.0,
            saturate: 1.0,
            sepia: 0.0,
        }
    }
}

impl FilterSpec {
    /// Blur radius in logical pixels.
    ///
    /// 以背景四边形的 SDF 边缘衰减近似模糊，不处理子节点与纹理内容。
    #[must_use]
    pub const fn blur(&self) -> f32 {
        self.blur
    }

    /// Whether the chain is a no-op.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// Merges one utility contribution into the chain.
    pub fn apply_op(&mut self, op: FilterOp) {
        match op {
            FilterOp::None => *self = Self::default(),
            FilterOp::Grayscale(amount) => self.grayscale = amount,
            FilterOp::Invert(amount) => self.invert = amount,
            FilterOp::Sepia(amount) => self.sepia = amount,
            FilterOp::Brightness(amount) => self.brightness = amount,
            FilterOp::Contrast(amount) => self.contrast = amount,
            FilterOp::Saturate(amount) => self.saturate = amount,
            FilterOp::HueRotate(degrees) => self.hue_rotate = degrees,
            FilterOp::Blur(px) => self.blur = px,
        }
    }

    /// Applies the color chain in Tailwind order (brightness contrast grayscale
    /// hue-rotate invert saturate sepia) to an sRGB color; alpha is preserved.
    /// 灰度强度（`0.0..=1.0`）。
    #[must_use]
    pub const fn grayscale(self) -> f32 {
        self.grayscale
    }

    /// 对 `color` 应用整条滤镜链。
    pub fn apply(&self, color: Rgba) -> Rgba {
        if self.is_identity() {
            return color;
        }
        let c = color.color();
        let mut rgb = [
            f32::from(*c.red()) / 255.0,
            f32::from(*c.green()) / 255.0,
            f32::from(*c.blue()) / 255.0,
        ];
        if self.brightness != 1.0 {
            for channel in &mut rgb {
                *channel *= self.brightness;
            }
        }
        if self.contrast != 1.0 {
            for channel in &mut rgb {
                *channel = (*channel - 0.5) * self.contrast + 0.5;
            }
        }
        if self.grayscale > 0.0 {
            let luma = luma(rgb);
            for channel in &mut rgb {
                *channel += (luma - *channel) * self.grayscale;
            }
        }
        if self.hue_rotate != 0.0 {
            rgb = hue_rotate_matrix(rgb, self.hue_rotate);
        }
        if self.invert > 0.0 {
            for channel in &mut rgb {
                *channel += (1.0 - *channel - *channel) * self.invert;
            }
        }
        if self.saturate != 1.0 {
            let luma = luma(rgb);
            for channel in &mut rgb {
                *channel = luma + (*channel - luma) * self.saturate;
            }
        }
        if self.sepia > 0.0 {
            rgb = sepia_matrix(rgb, self.sepia);
        }
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        Rgba::new(
            Color::rgb(channel(rgb[0]), channel(rgb[1]), channel(rgb[2])),
            *color.alpha(),
        )
    }
}

fn luma([r, g, b]: [f32; 3]) -> f32 {
    r * 0.2126 + g * 0.7152 + b * 0.0722
}

fn hue_rotate_matrix(rgb: [f32; 3], degrees: f32) -> [f32; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let matrix = [
        [
            0.213 + cos * 0.787 - sin * 0.213,
            0.715 - cos * 0.715 - sin * 0.715,
            0.072 - cos * 0.072 + sin * 0.928,
        ],
        [
            0.213 - cos * 0.213 + sin * 0.143,
            0.715 + cos * 0.285 + sin * 0.140,
            0.072 - cos * 0.072 - sin * 0.283,
        ],
        [
            0.213 - cos * 0.213 - sin * 0.787,
            0.715 - cos * 0.715 + sin * 0.715,
            0.072 + cos * 0.928 + sin * 0.072,
        ],
    ];
    multiply(matrix, rgb)
}

fn sepia_matrix(rgb: [f32; 3], amount: f32) -> [f32; 3] {
    let inverse = 1.0 - amount;
    let matrix = [
        [
            0.393 + 0.607 * inverse,
            0.769 - 0.769 * inverse,
            0.189 - 0.189 * inverse,
        ],
        [
            0.349 - 0.349 * inverse,
            0.686 + 0.314 * inverse,
            0.168 - 0.168 * inverse,
        ],
        [
            0.272 - 0.272 * inverse,
            0.534 - 0.534 * inverse,
            0.131 + 0.869 * inverse,
        ],
    ];
    multiply(matrix, rgb)
}

fn multiply(matrix: [[f32; 3]; 3], [r, g, b]: [f32; 3]) -> [f32; 3] {
    matrix.map(|row| (row[0] * r + row[1] * g + row[2] * b).clamp(0.0, 1.0))
}

/// Parses one Tailwind/UnoCSS filter utility, returning `None` for non-filter classes.
#[must_use]
pub fn parse_filter_utility(raw: &str) -> Option<FilterOp> {
    if raw == "filter-none" {
        return Some(FilterOp::None);
    }
    // 基础 `filter` 开关在 v3 无参数，v4 已默认启用；接受为无语义重置。
    if raw == "filter" {
        return Some(FilterOp::None);
    }
    if raw == "backdrop-filter-none" {
        return None;
    }
    match raw {
        "grayscale" => return Some(FilterOp::Grayscale(1.0)),
        "grayscale-0" => return Some(FilterOp::Grayscale(0.0)),
        "invert" => return Some(FilterOp::Invert(1.0)),
        "invert-0" => return Some(FilterOp::Invert(0.0)),
        "sepia" => return Some(FilterOp::Sepia(1.0)),
        "sepia-0" => return Some(FilterOp::Sepia(0.0)),
        _ => {}
    }
    if let Some(v) = raw.strip_prefix("hue-rotate-") {
        return hue_degrees(v).map(FilterOp::HueRotate);
    }
    if let Some(v) = raw.strip_prefix("-hue-rotate-") {
        return hue_degrees(v).map(|degrees| FilterOp::HueRotate(-degrees));
    }
    if let Some(v) = raw.strip_prefix("brightness-") {
        return percentage_values(v).map(FilterOp::Brightness);
    }
    if let Some(v) = raw.strip_prefix("contrast-") {
        return percentage_values(v).map(FilterOp::Contrast);
    }
    if let Some(v) = raw.strip_prefix("saturate-") {
        return percentage_values(v).map(FilterOp::Saturate);
    }
    if raw == "blur" {
        return EffectsTokens::blur_px("md").map(FilterOp::Blur);
    }
    if let Some(v) = raw.strip_prefix("blur-") {
        return v
            .parse::<f32>()
            .ok()
            .map(FilterOp::Blur)
            .or_else(|| parse_arbitrary_px(v).map(FilterOp::Blur))
            .or_else(|| EffectsTokens::blur_px(v).map(FilterOp::Blur));
    }
    None
}

/// Named percentages used by brightness/contrast/saturate plus arbitrary values.
fn percentage_values(value: &str) -> Option<f32> {
    let neutral = match value {
        "0" => 0.0,
        "50" => 0.5,
        "75" => 0.75,
        "90" => 0.9,
        "95" => 0.95,
        "100" => 1.0,
        "105" => 1.05,
        "110" => 1.1,
        "125" => 1.25,
        "150" => 1.5,
        "200" => 2.0,
        _ => {
            let inner = value.strip_prefix('[')?.strip_suffix(']')?;
            if let Some(percent) = inner.strip_suffix('%') {
                percent.parse::<f32>().ok()? / 100.0
            } else {
                inner.parse::<f32>().ok()?
            }
        }
    };
    Some(neutral.max(0.0))
}

fn hue_degrees(value: &str) -> Option<f32> {
    let degrees = match value {
        "0" => 0.0,
        "15" => 15.0,
        "30" => 30.0,
        "60" => 60.0,
        "90" => 90.0,
        "180" => 180.0,
        _ => {
            let inner = value.strip_prefix('[')?.strip_suffix(']')?;
            let inner = inner.strip_suffix("deg").unwrap_or(inner);
            inner.parse::<f32>().ok()?
        }
    };
    Some(degrees)
}

fn parse_arbitrary_px(value: &str) -> Option<f32> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    inner.strip_suffix("px")?.parse::<f32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utilities_parse_and_merge_in_tailwind_order() {
        assert_eq!(
            parse_filter_utility("grayscale"),
            Some(FilterOp::Grayscale(1.0))
        );
        assert_eq!(
            parse_filter_utility("brightness-[1.25]"),
            Some(FilterOp::Brightness(1.25))
        );
        assert_eq!(
            parse_filter_utility("hue-rotate-[45deg]"),
            Some(FilterOp::HueRotate(45.0))
        );
        assert_eq!(
            parse_filter_utility("-hue-rotate-30"),
            Some(FilterOp::HueRotate(-30.0))
        );
        assert_eq!(parse_filter_utility("blur-lg"), Some(FilterOp::Blur(16.0)));
        assert_eq!(
            parse_filter_utility("blur-[3px]"),
            Some(FilterOp::Blur(3.0))
        );
        assert_eq!(parse_filter_utility("filter"), Some(FilterOp::None));
        assert_eq!(parse_filter_utility("bg-blur"), None);

        let mut spec = FilterSpec::default();
        spec.apply_op(FilterOp::Grayscale(1.0));
        spec.apply_op(FilterOp::Blur(8.0));
        assert!(!spec.is_identity());
        assert_eq!(spec.blur(), 8.0);
        spec.apply_op(FilterOp::None);
        assert!(spec.is_identity());
    }

    #[test]
    fn color_chain_matches_css_reference_points() {
        let grey: Rgba = Color::rgb(200, 40, 40).into();
        let mut spec = FilterSpec::default();
        spec.apply_op(FilterOp::Grayscale(1.0));
        let greyed = spec.apply(grey);
        assert_eq!(*greyed.alpha(), 255);
        // 200*0.2126 + 40*0.7152 + 40*0.0722 ≈ 74。
        assert_eq!(greyed.color().rgb32() & 0xFF, 74);

        let mut spec = FilterSpec::default();
        spec.apply_op(FilterOp::Invert(1.0));
        let inverted = spec.apply(Color::rgb(0, 51, 102).into());
        assert_eq!(inverted.color().rgb32(), 0xFF_CC99);

        let mut spec = FilterSpec::default();
        spec.apply_op(FilterOp::Brightness(0.5));
        let dimmed = spec.apply(Color::rgb(200, 100, 50).into());
        assert_eq!(dimmed.color().rgb32(), 0x64_3219);

        let mut spec = FilterSpec::default();
        spec.apply_op(FilterOp::Sepia(1.0));
        let sepia = spec.apply(Color::rgb(0, 0, 0).into());
        assert_eq!(sepia.color().rgb32(), 0);

        let color = Rgba::new(Color::rgb(10, 20, 30), 77);
        let mut spec = FilterSpec::default();
        spec.apply_op(FilterOp::Blur(4.0));
        assert_eq!(spec.apply(color), color);
    }
}
