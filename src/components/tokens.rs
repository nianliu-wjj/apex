//! Token V3 three-tier design token system: 5-level `Elevation` shadows, `MotionTokens` with
//! cubic-Bezier curves, `ControlMetrics` (24/32/40px heights & 16/20/24px icons), 9-tier fixed
//! `TypeRole` typography (12–68px with absolute line heights), and single-source CSS export.

use std::fmt::Write as _;
use std::time::Duration;

use apex::core::{Color, Rgba};

use crate::components::{ColorToken, Theme};

/// Fixed text color from Naive UI 2.45.3's Watermark contract.
pub(crate) const WATERMARK_TEXT_COLOR: Color = Color::rgb(128, 128, 128);

/// CSS `green` used by Naive UI 2.45.3's text-only Watermark debug outline.
pub(crate) const WATERMARK_DEBUG_COLOR: Color = Color::rgb(0, 128, 0);

/// Parametric shadow token defining one elevation tier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSpec {
    offset: [f32; 2],
    blur: f32,
    spread: f32,
    color: Rgba,
}

impl ShadowSpec {
    /// Creates an elevation shadow specification.
    #[must_use]
    pub const fn new(offset: [f32; 2], blur: f32, spread: f32, color: Rgba) -> Self {
        Self {
            offset,
            blur,
            spread,
            color,
        }
    }

    /// Shadow `[dx, dy]` offset.
    #[must_use]
    pub const fn offset(self) -> [f32; 2] {
        self.offset
    }

    /// Gaussian-like blur radius in logical pixels.
    #[must_use]
    pub const fn blur(self) -> f32 {
        self.blur
    }

    /// Spread radius in logical pixels.
    #[must_use]
    pub const fn spread(self) -> f32 {
        self.spread
    }

    /// Shadow color and opacity.
    #[must_use]
    pub const fn color(self) -> Rgba {
        self.color
    }
}

/// One entry of a front-to-back box-shadow stack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoxShadow {
    /// Drawn behind the box fill.
    Outset(ShadowSpec),
    /// Drawn above the fill, inside the border's inner edge.
    Inset(ShadowSpec),
}

/// Five-tier elevation scale (`0 = flat`, `1..=4 = raised surfaces / dialogs / menus`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elevation {
    levels: [ShadowSpec; 5],
}

impl Elevation {
    /// Default light-theme 5-level elevation palette.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            levels: [
                ShadowSpec::new([0.0, 0.0], 0.0, 0.0, Rgba::new(Color::rgb(0, 0, 0), 0)),
                ShadowSpec::new([0.0, 1.0], 3.0, 0.0, Rgba::new(Color::rgb(15, 23, 42), 24)),
                ShadowSpec::new([0.0, 4.0], 8.0, 0.0, Rgba::new(Color::rgb(15, 23, 42), 34)),
                ShadowSpec::new(
                    [0.0, 10.0],
                    20.0,
                    -2.0,
                    Rgba::new(Color::rgb(15, 23, 42), 46),
                ),
                ShadowSpec::new(
                    [0.0, 20.0],
                    36.0,
                    -4.0,
                    Rgba::new(Color::rgb(15, 23, 42), 62),
                ),
            ],
        }
    }

    /// Default dark-theme 5-level elevation palette with higher shadow density.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            levels: [
                ShadowSpec::new([0.0, 0.0], 0.0, 0.0, Rgba::new(Color::rgb(0, 0, 0), 0)),
                ShadowSpec::new([0.0, 1.0], 4.0, 0.0, Rgba::new(Color::rgb(0, 0, 0), 72)),
                ShadowSpec::new([0.0, 4.0], 10.0, 0.0, Rgba::new(Color::rgb(0, 0, 0), 96)),
                ShadowSpec::new([0.0, 12.0], 24.0, -2.0, Rgba::new(Color::rgb(0, 0, 0), 124)),
                ShadowSpec::new([0.0, 24.0], 42.0, -4.0, Rgba::new(Color::rgb(0, 0, 0), 160)),
            ],
        }
    }

    /// All 5 elevation levels (`0..=4`).
    #[must_use]
    pub const fn levels(&self) -> &[ShadowSpec; 5] {
        &self.levels
    }

    /// Retrieves level `idx` clamped into `0..=4`.
    #[must_use]
    pub const fn level(&self, idx: usize) -> ShadowSpec {
        let clamped = if idx > 4 { 4 } else { idx };
        self.levels[clamped]
    }
}

/// Parametric cubic-Bezier timing curve `(x1, y1, x2, y2)` with unit endpoints `(0,0) -> (1,1)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

impl CubicBezier {
    /// Creates a cubic-Bezier timing curve.
    #[must_use]
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// Evaluates eased progress for normalized time `t` in `0.0..=1.0` via Newton-Raphson inversion.
    #[must_use]
    pub fn sample(self, t: f64) -> f64 {
        let x = t.clamp(0.0, 1.0);
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let mut u = x;
        for _ in 0..6 {
            let cx = cubic_eval(u, self.x1, self.x2) - x;
            let dx = cubic_deriv(u, self.x1, self.x2);
            if dx.abs() < 1e-6 {
                break;
            }
            u = (u - cx / dx).clamp(0.0, 1.0);
        }
        cubic_eval(u, self.y1, self.y2)
    }
}

fn cubic_eval(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn cubic_deriv(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

/// Semantic animation timing tokens unifying duration, curve, and delay across all widgets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionTokens {
    fast: Duration,
    normal: Duration,
    slow: Duration,
    deliberate: Duration,
    standard: CubicBezier,
    emphasized: CubicBezier,
    delay_short: Duration,
    delay_long: Duration,
}

impl MotionTokens {
    /// Default Fluent-aligned motion tokens (`150 / 250 / 400 / 700 ms`).
    #[must_use]
    pub const fn defaults() -> Self {
        Self {
            fast: Duration::from_millis(150),
            normal: Duration::from_millis(250),
            slow: Duration::from_millis(400),
            deliberate: Duration::from_millis(700),
            standard: CubicBezier::new(0.2, 0.0, 0.0, 1.0),
            emphasized: CubicBezier::new(0.05, 0.7, 0.1, 1.0),
            delay_short: Duration::from_millis(40),
            delay_long: Duration::from_millis(120),
        }
    }

    /// Fast micro-interaction duration (`150ms`).
    #[must_use]
    pub const fn fast(&self) -> Duration {
        self.fast
    }

    /// Standard control transition duration (`250ms`).
    #[must_use]
    pub const fn normal(&self) -> Duration {
        self.normal
    }

    /// Panel/drawer/modal transition duration (`400ms`).
    #[must_use]
    pub const fn slow(&self) -> Duration {
        self.slow
    }

    /// Deliberate hero/page transition duration (`700ms`).
    #[must_use]
    pub const fn deliberate(&self) -> Duration {
        self.deliberate
    }

    /// Standard easing curve.
    #[must_use]
    pub const fn standard(&self) -> CubicBezier {
        self.standard
    }

    /// Emphasized decelerate curve.
    #[must_use]
    pub const fn emphasized(&self) -> CubicBezier {
        self.emphasized
    }

    /// Short stagger/tooltip delay.
    #[must_use]
    pub const fn delay_short(&self) -> Duration {
        self.delay_short
    }

    /// Long hover/reveal delay.
    #[must_use]
    pub const fn delay_long(&self) -> Duration {
        self.delay_long
    }
}

/// Standard desktop control sizing, table row height, icon scale, font weights, and tracking tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlMetrics {
    control_sm: f32,
    control_md: f32,
    control_lg: f32,
    row_height: f32,
    icon_sm: f32,
    icon_md: f32,
    icon_lg: f32,
    font_weight_regular: u16,
    font_weight_medium: u16,
    letter_spacing: f32,
}

impl ControlMetrics {
    /// Default desktop control dimensions (`24 / 32 / 40 px`, icons `16 / 20 / 24 px`).
    #[must_use]
    pub const fn defaults() -> Self {
        Self {
            control_sm: 24.0,
            control_md: 32.0,
            control_lg: 40.0,
            row_height: 32.0,
            icon_sm: 16.0,
            icon_md: 20.0,
            icon_lg: 24.0,
            font_weight_regular: 400,
            font_weight_medium: 500,
            letter_spacing: 0.0,
        }
    }

    /// Small control height (`24px`).
    #[must_use]
    pub const fn control_sm(&self) -> f32 {
        self.control_sm
    }

    /// Medium control height (`32px`).
    #[must_use]
    pub const fn control_md(&self) -> f32 {
        self.control_md
    }

    /// Large control height (`40px`).
    #[must_use]
    pub const fn control_lg(&self) -> f32 {
        self.control_lg
    }

    /// Default data-table row height (`32px`).
    #[must_use]
    pub const fn row_height(&self) -> f32 {
        self.row_height
    }

    /// Small icon extent (`16px`).
    #[must_use]
    pub const fn icon_sm(&self) -> f32 {
        self.icon_sm
    }

    /// Medium icon extent (`20px`).
    #[must_use]
    pub const fn icon_md(&self) -> f32 {
        self.icon_md
    }

    /// Large icon extent (`24px`).
    #[must_use]
    pub const fn icon_lg(&self) -> f32 {
        self.icon_lg
    }

    /// Regular text weight (`400`).
    #[must_use]
    pub const fn font_weight_regular(&self) -> u16 {
        self.font_weight_regular
    }

    /// Medium/label weight (`500`).
    #[must_use]
    pub const fn font_weight_medium(&self) -> u16 {
        self.font_weight_medium
    }

    /// Base letter spacing in logical pixels.
    #[must_use]
    pub const fn letter_spacing(&self) -> f32 {
        self.letter_spacing
    }
}

/// Nine fixed typographic roles spanning 12px..=68px with explicit absolute line heights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeRole {
    /// 12px caption text.
    Caption = 0,
    /// 14px secondary body text.
    BodySm = 1,
    /// 16px default body text.
    Body = 2,
    /// 18px emphasized body text.
    BodyLg = 3,
    /// 20px section subtitle.
    Subtitle = 4,
    /// 24px dialog/card title.
    Title = 5,
    /// 32px page title.
    TitleLg = 6,
    /// 48px display heading.
    Display = 7,
    /// 68px hero display heading.
    DisplayLg = 8,
}

impl TypeRole {
    /// Complete ordered list of all 9 typographic roles.
    pub const ALL: [Self; 9] = [
        Self::Caption,
        Self::BodySm,
        Self::Body,
        Self::BodyLg,
        Self::Subtitle,
        Self::Title,
        Self::TitleLg,
        Self::Display,
        Self::DisplayLg,
    ];
}

/// Resolved typography metrics for one [`TypeRole`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeSpec {
    size: f32,
    line_height: f32,
    weight: u16,
    tracking: f32,
}

impl TypeSpec {
    /// Creates a typography role specification with explicit absolute `line_height`.
    #[must_use]
    pub const fn new(size: f32, line_height: f32, weight: u16, tracking: f32) -> Self {
        Self {
            size,
            line_height,
            weight,
            tracking,
        }
    }

    /// Font size in logical pixels.
    #[must_use]
    pub const fn size(self) -> f32 {
        self.size
    }

    /// Absolute line height in logical pixels (never ratio-ambiguous).
    #[must_use]
    pub const fn line_height(self) -> f32 {
        self.line_height
    }

    /// CSS/OpenType numeric weight (`100..=900`).
    #[must_use]
    pub const fn weight(self) -> u16 {
        self.weight
    }

    /// Tracking/letter spacing in logical pixels.
    #[must_use]
    pub const fn tracking(self) -> f32 {
        self.tracking
    }
}

/// Complete Token V3 bundle uniting elevation, motion, control metrics, and 9-tier typography.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenSet {
    elevation: Elevation,
    motion: MotionTokens,
    metrics: ControlMetrics,
    typography: [TypeSpec; 9],
}

impl TokenSet {
    /// Default light Token V3 bundle.
    #[must_use]
    pub const fn default_light() -> Self {
        Self::with_elevation(Elevation::light())
    }

    /// Default dark Token V3 bundle.
    #[must_use]
    pub const fn default_dark() -> Self {
        Self::with_elevation(Elevation::dark())
    }

    const fn with_elevation(elevation: Elevation) -> Self {
        Self {
            elevation,
            motion: MotionTokens::defaults(),
            metrics: ControlMetrics::defaults(),
            typography: [
                TypeSpec::new(12.0, 16.0, 400, 0.0),
                TypeSpec::new(14.0, 20.0, 400, 0.0),
                TypeSpec::new(16.0, 22.0, 400, 0.0),
                TypeSpec::new(18.0, 26.0, 500, 0.0),
                TypeSpec::new(20.0, 28.0, 600, -0.1),
                TypeSpec::new(24.0, 32.0, 600, -0.2),
                TypeSpec::new(32.0, 40.0, 600, -0.3),
                TypeSpec::new(48.0, 56.0, 700, -0.5),
                TypeSpec::new(68.0, 80.0, 700, -0.8),
            ],
        }
    }

    /// Elevation shadow scale.
    #[must_use]
    pub const fn elevation(&self) -> &Elevation {
        &self.elevation
    }

    /// Motion timing tokens.
    #[must_use]
    pub const fn motion(&self) -> &MotionTokens {
        &self.motion
    }

    /// Control dimensions and icon scale tokens.
    #[must_use]
    pub const fn metrics(&self) -> &ControlMetrics {
        &self.metrics
    }

    /// Returns the fixed [`TypeSpec`] for `role`.
    #[must_use]
    pub const fn type_spec(&self, role: TypeRole) -> TypeSpec {
        self.typography[role as usize]
    }

    /// Exports both semantic color tokens from `theme` and Token V3 metrics as CSS custom properties.
    #[must_use]
    pub fn to_css_vars(&self, theme: &Theme) -> String {
        let mut out = String::from(":root {\n");
        for token in ColorToken::ALL {
            let name = token
                .css_name_override()
                .map_or_else(|| format!("{token:?}").to_ascii_lowercase(), str::to_owned);
            let _ = writeln!(
                out,
                "  --apex-color-{name}: #{:06x};",
                theme.color(token).rgb32()
            );
        }
        let _ = writeln!(
            out,
            "  --apex-motion-fast: {}ms;",
            self.motion.fast.as_millis()
        );
        let _ = writeln!(
            out,
            "  --apex-motion-normal: {}ms;",
            self.motion.normal.as_millis()
        );
        let _ = writeln!(
            out,
            "  --apex-motion-slow: {}ms;",
            self.motion.slow.as_millis()
        );
        let _ = writeln!(
            out,
            "  --apex-control-sm: {:.0}px;",
            self.metrics.control_sm
        );
        let _ = writeln!(
            out,
            "  --apex-control-md: {:.0}px;",
            self.metrics.control_md
        );
        let _ = writeln!(
            out,
            "  --apex-control-lg: {:.0}px;",
            self.metrics.control_lg
        );
        out.push_str("}\n");
        out
    }
}
