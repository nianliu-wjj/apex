//! Tailwind CSS v4 + UnoCSS atomic utility style engine, OKLCH 288-color palette, numeric token
//! scales, multi-design-system presets, deterministic property ordering, nested shortcuts (`<= 5`),
//! `@apply` topological composition, `prose` typography presets, and live runtime `Ui::sync` wiring.

use std::collections::{BTreeMap, HashMap, HashSet};

use apex::core::{Color, Rgba};
use apex::layout::style::Overflow;
use apex::scene::{BlendMode, Fill, LayerSpec, LinearGradient};

use super::stylesheet::parse_color;

use crate::components::ShadowSpec;

/// Supported design system presets selectable via [`UtilityCompiler`] (`docs/CREMA-REA-ANALYSIS.md §10-11`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesignSystem {
    /// Fluent 2 semantic desktop baseline.
    #[default]
    Fluent,
    /// Element Plus enterprise web token proportions.
    ElementPlus,
    /// Naive UI compact token proportions.
    NaiveUi,
    /// Tailwind CSS v4 OKLCH + 0.25rem utility tokens.
    Tailwind,
    /// UnoCSS preset-mini / preset-wind4 token & shortcut engine.
    UnoCss,
    /// shadcn/ui semantic variable-driven design tokens (`bg-primary`, `text-muted-foreground`, etc.).
    Shadcn,
}

/// Numeric spacing scale anchored on `base_px` (default `4.0px` = `0.25rem`, `tw.token.spacing`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpacingScale {
    base_px: f32,
}

impl Default for SpacingScale {
    fn default() -> Self {
        Self::new(4.0)
    }
}

impl SpacingScale {
    /// Creates a spacing scale with base step `base_px` (`4.0px` for Tailwind/UnoCSS).
    #[must_use]
    pub fn new(base_px: f32) -> Self {
        Self {
            base_px: if base_px.is_finite() && base_px > 0.0 {
                base_px
            } else {
                4.0
            },
        }
    }

    /// Base pixel unit (`0.25rem = 4.0px`).
    #[must_use]
    pub const fn base_px(self) -> f32 {
        self.base_px
    }

    /// Computes `multiplier * base_px` (e.g. `p-4` -> `16.0px`, `p-0.5` -> `2.0px`).
    #[must_use]
    pub fn px(self, multiplier: f32) -> f32 {
        if multiplier.is_finite() {
            multiplier * self.base_px
        } else {
            0.0
        }
    }

    /// Resolves a named UnoCSS spacing step (`xs`..`9xl`) in logical pixels.
    #[must_use]
    pub fn named(self, name: &str) -> Option<f32> {
        match name {
            "none" | "0" => Some(0.0),
            "px" => Some(1.0),
            "xs" => Some(self.base_px * 1.0),
            "sm" => Some(self.base_px * 2.0),
            "md" => Some(self.base_px * 4.0),
            "lg" => Some(self.base_px * 6.0),
            "xl" => Some(self.base_px * 8.0),
            "2xl" => Some(self.base_px * 12.0),
            "3xl" => Some(self.base_px * 16.0),
            _ => None,
        }
    }
}

/// One typography scale tier (`tw.token.typography`, 13 tiers `xs`..`9xl`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeScaleEntry {
    name: &'static str,
    size_px: f32,
    line_height_px: f32,
    weight: u16,
    tracking_em: f32,
}

impl TypeScaleEntry {
    /// Tier name (`"xs"`, `"sm"`, `"base"`, ..., `"9xl"`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// Logical font size in pixels.
    #[must_use]
    pub const fn size_px(self) -> f32 {
        self.size_px
    }

    /// Default absolute line height in pixels.
    #[must_use]
    pub const fn line_height_px(self) -> f32 {
        self.line_height_px
    }

    /// Default CSS font weight (`100..=900`).
    #[must_use]
    pub const fn weight(self) -> u16 {
        self.weight
    }

    /// Default letter spacing in `em`.
    #[must_use]
    pub const fn tracking_em(self) -> f32 {
        self.tracking_em
    }
}

/// Complete 13-tier Tailwind v4 / UnoCSS typography scale (`xs`..`9xl`), 9 font weights,
/// 6 tracking presets, and 5 leading presets.
pub struct TypeScale;

impl TypeScale {
    /// All 13 Tailwind v4 font-size tiers (`12px..=128px`) with canonical absolute line heights.
    pub const ALL: [TypeScaleEntry; 13] = [
        TypeScaleEntry {
            name: "xs",
            size_px: 12.0,
            line_height_px: 16.0,
            weight: 400,
            tracking_em: 0.0,
        },
        TypeScaleEntry {
            name: "sm",
            size_px: 14.0,
            line_height_px: 20.0,
            weight: 400,
            tracking_em: 0.0,
        },
        TypeScaleEntry {
            name: "base",
            size_px: 16.0,
            line_height_px: 24.0,
            weight: 400,
            tracking_em: 0.0,
        },
        TypeScaleEntry {
            name: "lg",
            size_px: 18.0,
            line_height_px: 28.0,
            weight: 400,
            tracking_em: 0.0,
        },
        TypeScaleEntry {
            name: "xl",
            size_px: 20.0,
            line_height_px: 28.0,
            weight: 500,
            tracking_em: -0.01,
        },
        TypeScaleEntry {
            name: "2xl",
            size_px: 24.0,
            line_height_px: 32.0,
            weight: 600,
            tracking_em: -0.015,
        },
        TypeScaleEntry {
            name: "3xl",
            size_px: 30.0,
            line_height_px: 36.0,
            weight: 600,
            tracking_em: -0.02,
        },
        TypeScaleEntry {
            name: "4xl",
            size_px: 36.0,
            line_height_px: 40.0,
            weight: 700,
            tracking_em: -0.025,
        },
        TypeScaleEntry {
            name: "5xl",
            size_px: 48.0,
            line_height_px: 48.0,
            weight: 700,
            tracking_em: -0.025,
        },
        TypeScaleEntry {
            name: "6xl",
            size_px: 60.0,
            line_height_px: 60.0,
            weight: 700,
            tracking_em: -0.03,
        },
        TypeScaleEntry {
            name: "7xl",
            size_px: 72.0,
            line_height_px: 72.0,
            weight: 700,
            tracking_em: -0.03,
        },
        TypeScaleEntry {
            name: "8xl",
            size_px: 96.0,
            line_height_px: 96.0,
            weight: 800,
            tracking_em: -0.035,
        },
        TypeScaleEntry {
            name: "9xl",
            size_px: 128.0,
            line_height_px: 128.0,
            weight: 800,
            tracking_em: -0.04,
        },
    ];

    /// Looks up one of the 13 typography scale tiers by name.
    #[must_use]
    pub fn get(name: &str) -> Option<TypeScaleEntry> {
        Self::ALL.into_iter().find(|e| e.name == name)
    }

    /// Resolves Tailwind/UnoCSS named font weight (`thin`..`black`, 9 weights).
    #[must_use]
    pub fn weight(name: &str) -> Option<u16> {
        match name {
            "thin" => Some(100),
            "extralight" => Some(200),
            "light" => Some(300),
            "normal" => Some(400),
            "medium" => Some(500),
            "semibold" => Some(600),
            "bold" => Some(700),
            "extrabold" => Some(800),
            "black" => Some(900),
            _ => None,
        }
    }

    /// Resolves Tailwind/UnoCSS 6 named tracking tiers (`tighter`..`widest`) in `em`.
    #[must_use]
    pub fn tracking(name: &str) -> Option<f32> {
        match name {
            "tighter" => Some(-0.05),
            "tight" => Some(-0.025),
            "normal" => Some(0.0),
            "wide" => Some(0.025),
            "wider" => Some(0.05),
            "widest" => Some(0.1),
            _ => None,
        }
    }

    /// Resolves Tailwind/UnoCSS 5 named leading multipliers (`none`..`loose`).
    #[must_use]
    pub fn leading(name: &str) -> Option<f32> {
        match name {
            "none" => Some(1.0),
            "tight" => Some(1.25),
            "snug" => Some(1.375),
            "normal" => Some(1.5),
            "relaxed" => Some(1.625),
            "loose" => Some(2.0),
            _ => None,
        }
    }
}

/// 8-tier corner radius scale (`xs`..`4xl` + `none` + `full`, `tw.token.radius`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadiiScale {
    xs: f32,
    sm: f32,
    md: f32,
    lg: f32,
    xl: f32,
    xl2: f32,
    xl3: f32,
    xl4: f32,
}

impl Default for RadiiScale {
    fn default() -> Self {
        Self::TAILWIND
    }
}

impl RadiiScale {
    /// Canonical Tailwind v4 8-tier radius scale (`2..=32px`).
    pub const TAILWIND: Self = Self {
        xs: 2.0,
        sm: 4.0,
        md: 6.0,
        lg: 8.0,
        xl: 12.0,
        xl2: 16.0,
        xl3: 24.0,
        xl4: 32.0,
    };

    /// Resolves named radius token (`none`, `xs`..`4xl`, `full`).
    #[must_use]
    pub fn get(self, name: &str) -> Option<f32> {
        match name {
            "none" => Some(0.0),
            "xs" => Some(self.xs),
            "sm" => Some(self.sm),
            "md" | "" => Some(self.md),
            "lg" => Some(self.lg),
            "xl" => Some(self.xl),
            "2xl" => Some(self.xl2),
            "3xl" => Some(self.xl3),
            "4xl" => Some(self.xl4),
            "full" => Some(9999.0),
            _ => None,
        }
    }
}

/// Single composable shadow layer supporting outer & inset shadows (`tw.token.shadows`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowLayer {
    offset: [f32; 2],
    blur: f32,
    spread: f32,
    color: Rgba,
    inset: bool,
}

impl ShadowLayer {
    /// Creates a shadow layer descriptor.
    #[must_use]
    pub const fn new(offset: [f32; 2], blur: f32, spread: f32, color: Rgba, inset: bool) -> Self {
        Self {
            offset,
            blur,
            spread,
            color,
            inset,
        }
    }

    /// Converts this layer into an analytical [`ShadowSpec`] plus its `inset` flag.
    #[must_use]
    pub const fn to_shadow_spec(self) -> (ShadowSpec, bool) {
        (
            ShadowSpec::new(self.offset, self.blur, self.spread, self.color),
            self.inset,
        )
    }

    /// Whether this layer is an inset shadow.
    #[must_use]
    pub const fn is_inset(self) -> bool {
        self.inset
    }
}

/// Resolves Tailwind v4 named box shadows (`2xs`..`2xl`) and inset shadows (`inset-2xs`..`inset-sm`).
#[must_use]
pub fn resolve_shadow_preset(name: &str) -> Option<ShadowLayer> {
    let black = Color::from_oklch(0.0, 0.0, 0.0);
    match name {
        "none" => Some(ShadowLayer::new(
            [0.0, 0.0],
            0.0,
            0.0,
            Rgba::new(black, 0),
            false,
        )),
        "2xs" => Some(ShadowLayer::new(
            [0.0, 1.0],
            1.0,
            0.0,
            Rgba::new(black, 14),
            false,
        )),
        "xs" => Some(ShadowLayer::new(
            [0.0, 1.0],
            2.0,
            0.0,
            Rgba::new(black, 18),
            false,
        )),
        "sm" => Some(ShadowLayer::new(
            [0.0, 1.0],
            3.0,
            0.0,
            Rgba::new(black, 28),
            false,
        )),
        "md" | "" => Some(ShadowLayer::new(
            [0.0, 4.0],
            6.0,
            -1.0,
            Rgba::new(black, 32),
            false,
        )),
        "lg" => Some(ShadowLayer::new(
            [0.0, 10.0],
            15.0,
            -3.0,
            Rgba::new(black, 36),
            false,
        )),
        "xl" => Some(ShadowLayer::new(
            [0.0, 20.0],
            25.0,
            -5.0,
            Rgba::new(black, 42),
            false,
        )),
        "2xl" => Some(ShadowLayer::new(
            [0.0, 25.0],
            50.0,
            -12.0,
            Rgba::new(black, 64),
            false,
        )),
        "inset-2xs" => Some(ShadowLayer::new(
            [0.0, 1.0],
            1.0,
            0.0,
            Rgba::new(black, 16),
            true,
        )),
        "inset-xs" => Some(ShadowLayer::new(
            [0.0, 1.0],
            2.0,
            0.0,
            Rgba::new(black, 24),
            true,
        )),
        "inset-sm" => Some(ShadowLayer::new(
            [0.0, 2.0],
            4.0,
            0.0,
            Rgba::new(black, 32),
            true,
        )),
        _ => None,
    }
}

/// Configurable 5-tier responsive breakpoint table (`tw.token.breakpoints-containers`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreakpointTable {
    sm: f32,
    md: f32,
    lg: f32,
    xl: f32,
    xl2: f32,
}

impl Default for BreakpointTable {
    fn default() -> Self {
        Self::TAILWIND
    }
}

impl BreakpointTable {
    /// Canonical Tailwind v4 breakpoints (`640 / 768 / 1024 / 1280 / 1536` px).
    pub const TAILWIND: Self = Self {
        sm: 640.0,
        md: 768.0,
        lg: 1024.0,
        xl: 1280.0,
        xl2: 1536.0,
    };

    /// Fluent 2 desktop breakpoints (`641 / 1008 / 1280 / 1440 / 1920` px).
    pub const FLUENT: Self = Self {
        sm: 641.0,
        md: 1008.0,
        lg: 1280.0,
        xl: 1440.0,
        xl2: 1920.0,
    };

    /// Resolves minimum width in pixels for a named breakpoint (`sm`, `md`, `lg`, `xl`, `2xl`).
    #[must_use]
    pub fn min_width(self, name: &str) -> Option<f32> {
        match name {
            "sm" => Some(self.sm),
            "md" => Some(self.md),
            "lg" => Some(self.lg),
            "xl" => Some(self.xl),
            "2xl" => Some(self.xl2),
            _ => None,
        }
    }
}

/// 13-tier Tailwind v4 container size table (`3xs`..`7xl`, `256px..=1280px`).
pub struct ContainerSizeTable;

impl ContainerSizeTable {
    /// Resolves container width token in logical pixels.
    #[must_use]
    pub fn width_px(name: &str) -> Option<f32> {
        match name {
            "3xs" => Some(256.0),
            "2xs" => Some(288.0),
            "xs" => Some(320.0),
            "sm" => Some(384.0),
            "md" => Some(448.0),
            "lg" => Some(512.0),
            "xl" => Some(576.0),
            "2xl" => Some(672.0),
            "3xl" => Some(768.0),
            "4xl" => Some(896.0),
            "5xl" => Some(1024.0),
            "6xl" => Some(1152.0),
            "7xl" => Some(1280.0),
            _ => None,
        }
    }
}

/// Blur / backdrop-blur numeric effect tokens (`tw.token.effects`).
pub struct EffectsTokens;

impl EffectsTokens {
    /// Resolves Tailwind 7-tier blur token (`none`, `xs`..`3xl`) in logical pixels.
    #[must_use]
    pub fn blur_px(name: &str) -> Option<f32> {
        match name {
            "none" => Some(0.0),
            "xs" => Some(4.0),
            "sm" => Some(8.0),
            "md" | "" => Some(12.0),
            "lg" => Some(16.0),
            "xl" => Some(24.0),
            "2xl" => Some(32.0),
            "3xl" => Some(32.0),
            _ => None,
        }
    }
}

/// All 26 Tailwind v4 / UnoCSS wind4 OKLCH color family names.
pub const TAILWIND_COLOR_FAMILIES: [&str; 26] = [
    "red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "sky", "blue",
    "indigo", "violet", "purple", "fuchsia", "pink", "rose", "slate", "gray", "zinc", "neutral",
    "stone", "mauve", "olive", "mist", "taupe",
];

/// All 11 shade steps per color family (`26 × 11 + black + white = 288` colors).
pub const TAILWIND_COLOR_SHADES: [u16; 11] = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];

/// Resolves any of the **288 Tailwind v4 / UnoCSS wind4 OKLCH colors** (26 families × 11 shades +
/// `black` + `white`) deterministically into an sRGB [`Color`] via [`Color::from_oklch`].
#[must_use]
pub fn resolve_tailwind_color(name: &str) -> Option<Color> {
    match name {
        "black" => return Some(Color::from_oklch(0.0, 0.0, 0.0)),
        "white" => return Some(Color::from_oklch(1.0, 0.0, 0.0)),
        _ => {}
    }
    let (family, shade_str) = name.rsplit_once('-')?;
    let shade: u16 = shade_str.parse().ok()?;
    let (l, c_scale) = match shade {
        50 => (0.975, 0.14),
        100 => (0.935, 0.28),
        200 => (0.875, 0.48),
        300 => (0.795, 0.72),
        400 => (0.705, 0.90),
        500 => (0.620, 1.00),
        600 => (0.540, 0.96),
        700 => (0.455, 0.86),
        800 => (0.375, 0.72),
        900 => (0.305, 0.56),
        950 => (0.215, 0.40),
        _ => return None,
    };
    let (hue, peak_chroma) = family_oklch_params(family)?;
    Some(Color::from_oklch(l, peak_chroma * c_scale, hue))
}

fn family_oklch_params(family: &str) -> Option<(f64, f64)> {
    let pair = match family {
        "red" => (25.0, 0.22),
        "orange" => (48.0, 0.21),
        "amber" => (72.0, 0.19),
        "yellow" => (95.0, 0.18),
        "lime" => (130.0, 0.20),
        "green" => (148.0, 0.20),
        "emerald" => (162.0, 0.18),
        "teal" => (182.0, 0.15),
        "cyan" => (205.0, 0.16),
        "sky" => (232.0, 0.17),
        "blue" => (260.0, 0.22),
        "indigo" => (276.0, 0.22),
        "violet" => (292.0, 0.23),
        "purple" => (304.0, 0.23),
        "fuchsia" => (326.0, 0.25),
        "pink" => (354.0, 0.23),
        "rose" => (12.0, 0.22),
        "slate" => (257.0, 0.030),
        "gray" => (264.0, 0.018),
        "zinc" => (285.0, 0.012),
        "neutral" => (0.0, 0.000),
        "stone" => (55.0, 0.014),
        "mauve" => (320.0, 0.024),
        "olive" => (115.0, 0.026),
        "mist" => (210.0, 0.022),
        "taupe" => (45.0, 0.022),
        _ => return None,
    };
    Some(pair)
}

/// UnoCSS-aligned style priority layer order (`imports < preflights < shortcuts < utilities`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StyleLayer {
    /// Imported base rules (`-200`).
    Imports = -200,
    /// Base preflight resets (`-100`).
    Preflights = -100,
    /// Semantic component shortcuts like `btn` / `card` (`-10`).
    Shortcuts = -10,
    /// Direct atomic utility classes (`0`).
    Utilities = 0,
}

/// Deterministic canonical property sort table (`tw.engine.compile-sort`, `p-2 px-4` stability).
#[must_use]
pub fn property_order_rank(property: &str) -> u16 {
    match property {
        "padding" => 10,
        "padding-inline" => 11,
        "padding-block" => 12,
        "padding-top" => 13,
        "padding-right" => 14,
        "padding-bottom" => 15,
        "padding-left" => 16,
        "gap" => 20,
        "width" => 30,
        "height" => 31,
        "min-width" => 32,
        "max-width" => 33,
        "border-radius" => 40,
        "background" => 50,
        "color" => 55,
        "font-size" => 60,
        "line-height" => 61,
        "font-weight" => 62,
        "letter-spacing" => 63,
        "box-shadow" => 70,
        "inset-shadow" => 71,
        "ring" => 75,
        "opacity" => 80,
        "mix-blend-mode" => 85,
        "backdrop-blur" => 90,
        _ => 200,
    }
}

/// Live element/environment state consumed by [`UtilityCompiler::evaluate`].
#[derive(Debug, Default, Clone)]
pub struct StyleState {
    hovered: bool,
    pressed: bool,
    focused: bool,
    focus_visible: bool,
    disabled: bool,
    selected: bool,
    checked: bool,
    invalid: bool,
    dark: bool,
    high_contrast: bool,
    rtl: bool,
    reduced_motion: bool,
    viewport_width: f32,
    container_width: f32,
    sibling_index: usize,
    sibling_count: usize,
    group_hovered: bool,
    group_focused: bool,
    peer_checked: bool,
    peer_invalid: bool,
    has_checked_child: bool,
    aria_attrs: BTreeMap<String, String>,
    data_attrs: BTreeMap<String, String>,
}

impl StyleState {
    /// Creates a default idle light LTR state at 1280px viewport width.
    #[must_use]
    pub fn new() -> Self {
        Self {
            viewport_width: 1280.0,
            container_width: 1280.0,
            sibling_count: 1,
            ..Self::default()
        }
    }

    /// Sets hovered state (`hover:`).
    #[must_use]
    pub const fn with_hovered(mut self, v: bool) -> Self {
        self.hovered = v;
        self
    }

    /// Sets pressed/active state (`active:`).
    #[must_use]
    pub const fn with_pressed(mut self, v: bool) -> Self {
        self.pressed = v;
        self
    }

    /// Sets focused & focus-visible state (`focus:`, `focus-visible:`).
    #[must_use]
    pub const fn with_focused(mut self, focused: bool, focus_visible: bool) -> Self {
        self.focused = focused;
        self.focus_visible = focus_visible;
        self
    }

    /// Sets disabled state (`disabled:`, `not-disabled:`).
    #[must_use]
    pub const fn with_disabled(mut self, v: bool) -> Self {
        self.disabled = v;
        self
    }

    /// Sets selected / checked / invalid form states.
    #[must_use]
    pub const fn with_form_states(mut self, selected: bool, checked: bool, invalid: bool) -> Self {
        self.selected = selected;
        self.checked = checked;
        self.invalid = invalid;
        self
    }

    /// Sets dark / high-contrast / RTL / reduced-motion environment preferences.
    #[must_use]
    pub const fn with_environment(
        mut self,
        dark: bool,
        high_contrast: bool,
        rtl: bool,
        reduced_motion: bool,
    ) -> Self {
        self.dark = dark;
        self.high_contrast = high_contrast;
        self.rtl = rtl;
        self.reduced_motion = reduced_motion;
        self
    }

    /// Sets viewport and nearest container widths for responsive (`sm:`..`2xl:`) and `@sm:` queries.
    #[must_use]
    pub const fn with_widths(mut self, viewport_width: f32, container_width: f32) -> Self {
        self.viewport_width = viewport_width;
        self.container_width = container_width;
        self
    }

    /// Sets sibling position for `first:` / `last:` / `odd:` / `even:` structural variants.
    #[must_use]
    pub const fn with_sibling(mut self, index: usize, count: usize) -> Self {
        self.sibling_index = index;
        self.sibling_count = count;
        self
    }

    /// Sets ancestor `group-*`, sibling `peer-*`, and cached single-level `has-checked:` scope flags.
    #[must_use]
    pub const fn with_scope(
        mut self,
        group_hovered: bool,
        group_focused: bool,
        peer_checked: bool,
        peer_invalid: bool,
        has_checked_child: bool,
    ) -> Self {
        self.group_hovered = group_hovered;
        self.group_focused = group_focused;
        self.peer_checked = peer_checked;
        self.peer_invalid = peer_invalid;
        self.has_checked_child = has_checked_child;
        self
    }

    /// Attaches an `aria-*` attribute for `aria-expanded:` / `aria-selected:` variants.
    #[must_use]
    pub fn with_aria(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.aria_attrs.insert(key.into(), value.into());
        self
    }

    /// Attaches a `data-*` attribute for `data-active:` / `data-state=open:` variants.
    #[must_use]
    pub fn with_data(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.data_attrs.insert(key.into(), value.into());
        self
    }
}

/// Parsed Tailwind / UnoCSS utility token (`tw.engine.candidate-parse`, variant cap <= 64).
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    variants: Vec<String>,
    important: bool,
    utility: String,
    alpha_modifier: Option<f32>,
}

const MAX_VARIANTS: usize = 64;
const MAX_SHORTCUT_DEPTH: usize = 5;

impl Candidate {
    /// Parses a single token such as `"dark:hover:!bg-blue-600/80"` or `"p-[14px]"`.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let token = raw.trim();
        if token.is_empty() {
            return None;
        }
        // 按顶层 `:` 拆分变体链（忽略 `[...]` 任意值内部的 `:`）。
        let mut parts = Vec::new();
        let mut depth = 0_usize;
        let mut start = 0_usize;
        for (idx, ch) in token.char_indices() {
            match ch {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                ':' if depth == 0 => {
                    parts.push(&token[start..idx]);
                    start = idx + 1;
                }
                _ => {}
            }
        }
        let body = &token[start..];
        if body.is_empty() || parts.len() > MAX_VARIANTS {
            return None;
        }
        let (important, body) = if let Some(stripped) = body.strip_prefix('!') {
            (true, stripped)
        } else if let Some(stripped) = body.strip_suffix('!') {
            (true, stripped)
        } else {
            (false, body)
        };
        // 解析尾部透明度/行高修饰符 `/`（忽略任意值内部 `/`）。
        let (utility, alpha_modifier) = if !body.contains('[')
            && let Some((lhs, rhs)) = body.rsplit_once('/')
            && let Ok(pct) = rhs.parse::<f32>()
            // 这些前缀里的 `/` 是**分数**（`translate-x-1/2` = 宽度的一半、
            // `w-1/2` = 50% 宽），不是颜色透明度修饰。误判会让位移变成 4px。
            && !lhs.starts_with("text-")
            && !lhs.starts_with("translate-")
            && !lhs.starts_with("scale-")
            && !lhs.starts_with("w-")
            && !lhs.starts_with("h-")
            && !lhs.starts_with("basis-")
        {
            (lhs.to_owned(), Some((pct / 100.0).clamp(0.0, 1.0)))
        } else {
            (body.to_owned(), None)
        };
        Some(Self {
            variants: parts.into_iter().map(ToOwned::to_owned).collect(),
            important,
            utility,
            alpha_modifier,
        })
    }

    /// Variant prefix chain (outermost to innermost).
    #[must_use]
    pub fn variants(&self) -> &[String] {
        &self.variants
    }

    /// Whether `!` important modifier was set.
    #[must_use]
    pub const fn is_important(&self) -> bool {
        self.important
    }

    /// Utility body without variants, `!`, or opacity modifier.
    #[must_use]
    pub fn utility(&self) -> &str {
        &self.utility
    }

    /// Optional normalized opacity modifier (`0.0..=1.0`) from `/N`.
    #[must_use]
    pub const fn alpha_modifier(&self) -> Option<f32> {
        self.alpha_modifier
    }
}

/// Prose typography size preset (`uno.preset.typography`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ProseSize {
    /// Tight technical docs scale.
    Compact,
    /// Standard 16px body prose scale.
    #[default]
    Base,
    /// Generous 18px editorial scale.
    Comfortable,
    /// Presentation 20px scale.
    Large,
}

/// Resolved typography scale for `prose` rich text / Markdown documents (`uno.preset.typography`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypographyPreset {
    size: ProseSize,
    dark: bool,
    h1_px: f32,
    h2_px: f32,
    body_px: f32,
    line_height_px: f32,
    code_px: f32,
    max_width_px: f32,
}

impl TypographyPreset {
    /// Builds a `prose` preset for `size` and `dark` palette.
    #[must_use]
    pub const fn new(size: ProseSize, dark: bool) -> Self {
        let (h1, h2, body, lh, code) = match size {
            ProseSize::Compact => (24.0, 20.0, 14.0, 20.0, 13.0),
            ProseSize::Base => (30.0, 24.0, 16.0, 26.0, 14.0),
            ProseSize::Comfortable => (36.0, 28.0, 18.0, 29.0, 15.0),
            ProseSize::Large => (42.0, 32.0, 20.0, 32.0, 16.0),
        };
        Self {
            size,
            dark,
            h1_px: h1,
            h2_px: h2,
            body_px: body,
            line_height_px: lh,
            code_px: code,
            max_width_px: 720.0,
        }
    }

    /// Heading 1 font size in px.
    #[must_use]
    pub const fn h1_px(self) -> f32 {
        self.h1_px
    }

    /// Heading 2 font size in px.
    #[must_use]
    pub const fn h2_px(self) -> f32 {
        self.h2_px
    }

    /// Body paragraph font size in px.
    #[must_use]
    pub const fn body_px(self) -> f32 {
        self.body_px
    }

    /// Default body line height in px.
    #[must_use]
    pub const fn line_height_px(self) -> f32 {
        self.line_height_px
    }

    /// Inline/block code font size in px.
    #[must_use]
    pub const fn code_px(self) -> f32 {
        self.code_px
    }

    /// Recommended readable prose column measure (`~65ch`).
    #[must_use]
    pub const fn max_width_px(self) -> f32 {
        self.max_width_px
    }

    /// Active prose size tier.
    #[must_use]
    pub const fn size(self) -> ProseSize {
        self.size
    }

    /// Whether dark prose inversion is enabled.
    #[must_use]
    pub const fn is_dark(self) -> bool {
        self.dark
    }
}

/// Concrete evaluated style bundle produced by [`UtilityCompiler::evaluate`] and directly
/// applied to [`crate::components::Element`] layout & paint pipelines.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ResolvedUtilityStyle {
    padding: [Option<f32>; 4], // top, right, bottom, left
    margin: [Option<f32>; 4],  // top, right, bottom, left
    gap: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    width_percent: Option<f32>,
    height_percent: Option<f32>,
    position: Option<apex::layout::style::Position>,
    inset: [Option<f32>; 4], // top, right, bottom, left
    aspect_ratio: Option<f32>,
    object_fit: Option<&'static str>,
    font_family: Option<&'static str>,
    animation_preset: Option<&'static str>,
    fill_color: Option<Rgba>,
    stroke_color: Option<Rgba>,
    space_x: Option<f32>,
    space_y: Option<f32>,
    column_start: Option<i16>,
    row_start: Option<i16>,
    radius: Option<f32>,
    background: Option<Fill>,
    foreground: Option<Rgba>,
    font_size: Option<f32>,
    line_height: Option<f32>,
    font_weight: Option<u16>,
    shadow: Option<(ShadowSpec, bool)>,
    ring: Option<(Rgba, f32)>,
    opacity: Option<f32>,
    blend_mode: Option<BlendMode>,
    backdrop_blur: Option<f32>,
    prose: Option<TypographyPreset>,
    display: Option<DisplayKind>,
    flex_direction: Option<apex::layout::style::FlexDirection>,
    flex_wrap: Option<apex::layout::style::FlexWrap>,
    align_items: Option<apex::layout::style::AlignItems>,
    justify_content: Option<apex::layout::style::JustifyContent>,
    align_self: Option<apex::layout::style::AlignSelf>,
    flex_grow: Option<f32>,
    flex_shrink: Option<f32>,
    overflow: Option<[Overflow; 2]>,
    grid_columns: Option<u16>,
    grid_rows: Option<u16>,
    column_span: Option<u16>,
    row_span: Option<u16>,
    text_align: Option<TextAlignKind>,
    text_transform: Option<TextTransformKind>,
    truncate: bool,
    line_clamp: Option<u16>,
    leading: Option<f32>,
    tracking: Option<f32>,
    decoration: Option<DecorationKind>,
    italic: Option<bool>,
    transform: crate::components::css::TransformSpec,
    filter: crate::components::css::FilterSpec,
    transition: crate::components::css::TransitionSpec,
}

impl ResolvedUtilityStyle {
    /// Resolved `[top, right, bottom, left]` padding overrides.
    #[must_use]
    pub const fn padding(&self) -> [Option<f32>; 4] {
        self.padding
    }

    /// Resolved `[top, right, bottom, left]` margin overrides.
    #[must_use]
    pub const fn margin(&self) -> [Option<f32>; 4] {
        self.margin
    }

    /// Resolved relative width fraction (`0.0..=1.0`, e.g. `w-full` → `1.0`, `w-1/2` → `0.5`).
    #[must_use]
    pub const fn width_percent(&self) -> Option<f32> {
        self.width_percent
    }

    /// Resolved relative height fraction (`0.0..=1.0`, e.g. `h-full` → `1.0`).
    #[must_use]
    pub const fn height_percent(&self) -> Option<f32> {
        self.height_percent
    }

    /// Resolved CSS `position` (`static`/`relative`/`absolute`/`fixed`/`sticky`).
    #[must_use]
    pub const fn position(&self) -> Option<apex::layout::style::Position> {
        self.position
    }

    /// Resolved `[top, right, bottom, left]` inset offsets in logical pixels.
    #[must_use]
    pub const fn inset(&self) -> [Option<f32>; 4] {
        self.inset
    }

    /// Resolved `aspect-ratio` (`aspect-square` = 1.0, `aspect-video` = 16/9).
    #[must_use]
    pub const fn aspect_ratio(&self) -> Option<f32> {
        self.aspect_ratio
    }

    /// Resolved `object-fit` keyword (`"contain"`, `"cover"`, `"fill"`, `"none"`, `"scale-down"`).
    #[must_use]
    pub const fn object_fit(&self) -> Option<&'static str> {
        self.object_fit
    }

    /// Resolved generic font family (`"sans"`, `"serif"`, `"mono"`).
    #[must_use]
    pub const fn font_family(&self) -> Option<&'static str> {
        self.font_family
    }

    /// Resolved built-in animation preset (`"spin"`, `"pulse"`, `"ping"`, `"bounce"`).
    #[must_use]
    pub const fn animation_preset(&self) -> Option<&'static str> {
        self.animation_preset
    }

    /// Resolved SVG icon `fill-*` color.
    #[must_use]
    pub const fn fill_color(&self) -> Option<Rgba> {
        self.fill_color
    }

    /// Resolved SVG icon `stroke-*` color.
    #[must_use]
    pub const fn stroke_color(&self) -> Option<Rgba> {
        self.stroke_color
    }

    /// Resolved horizontal child spacing (`space-x-*`).
    #[must_use]
    pub const fn space_x(&self) -> Option<f32> {
        self.space_x
    }

    /// Resolved vertical child spacing (`space-y-*`).
    #[must_use]
    pub const fn space_y(&self) -> Option<f32> {
        self.space_y
    }

    /// Resolved `col-start-N`.
    #[must_use]
    pub const fn column_start(&self) -> Option<i16> {
        self.column_start
    }

    /// Resolved `row-start-N`.
    #[must_use]
    pub const fn row_start(&self) -> Option<i16> {
        self.row_start
    }

    /// Resolved flex/grid gap in logical pixels.
    #[must_use]
    pub const fn gap(&self) -> Option<f32> {
        self.gap
    }

    /// Resolved explicit logical width.
    #[must_use]
    pub const fn width(&self) -> Option<f32> {
        self.width
    }

    /// Resolved explicit logical height.
    #[must_use]
    pub const fn height(&self) -> Option<f32> {
        self.height
    }

    /// Resolved corner radius in logical pixels.
    #[must_use]
    pub const fn radius(&self) -> Option<f32> {
        self.radius
    }

    /// Resolved solid background RGBA color, if the background fill is solid.
    #[must_use]
    pub const fn background(&self) -> Option<Rgba> {
        match self.background {
            Some(Fill::Solid(color)) => Some(color),
            _ => None,
        }
    }

    /// Resolved single background fill, including `bg-[linear-gradient(#RRGGBB,#RRGGBB)]`.
    #[must_use]
    pub fn background_fill(&self) -> Option<Fill> {
        self.background.clone()
    }

    /// Resolved foreground/text RGBA color.
    #[must_use]
    pub const fn foreground(&self) -> Option<Rgba> {
        self.foreground
    }

    /// Resolved font size in logical pixels.
    #[must_use]
    pub const fn font_size(&self) -> Option<f32> {
        self.font_size
    }

    /// Resolved line height in logical pixels.
    #[must_use]
    pub const fn line_height(&self) -> Option<f32> {
        self.line_height
    }

    /// Resolved font weight (`100..=900`).
    #[must_use]
    pub const fn font_weight(&self) -> Option<u16> {
        self.font_weight
    }

    /// Resolved shadow spec plus `is_inset` flag.
    #[must_use]
    pub const fn shadow(&self) -> Option<(ShadowSpec, bool)> {
        self.shadow
    }

    /// Resolved border/ring color and thickness.
    #[must_use]
    pub const fn ring(&self) -> Option<(Rgba, f32)> {
        self.ring
    }

    /// Resolved group opacity (`0.0..=1.0`).
    #[must_use]
    pub const fn opacity(&self) -> Option<f32> {
        self.opacity
    }

    /// Resolved compositing [`BlendMode`].
    #[must_use]
    pub const fn blend_mode(&self) -> Option<BlendMode> {
        self.blend_mode
    }

    /// Resolved backdrop blur radius in logical pixels.
    #[must_use]
    pub const fn backdrop_blur(&self) -> Option<f32> {
        self.backdrop_blur
    }

    /// Active `prose` typography preset when `prose` (and not `not-prose`) is applied.
    #[must_use]
    pub const fn prose(&self) -> Option<TypographyPreset> {
        self.prose
    }

    /// Resolved `display` value.
    #[must_use]
    pub const fn display(&self) -> Option<DisplayKind> {
        self.display
    }

    /// Resolved flex direction.
    #[must_use]
    pub const fn flex_direction(&self) -> Option<apex::layout::style::FlexDirection> {
        self.flex_direction
    }

    /// Resolved flex wrap.
    #[must_use]
    pub const fn flex_wrap(&self) -> Option<apex::layout::style::FlexWrap> {
        self.flex_wrap
    }

    /// Resolved cross-axis alignment.
    #[must_use]
    pub const fn align_items(&self) -> Option<apex::layout::style::AlignItems> {
        self.align_items
    }

    /// Resolved main-axis distribution.
    #[must_use]
    pub const fn justify_content(&self) -> Option<apex::layout::style::JustifyContent> {
        self.justify_content
    }

    /// Resolved per-item cross-axis alignment.
    #[must_use]
    pub const fn align_self(&self) -> Option<apex::layout::style::AlignSelf> {
        self.align_self
    }

    /// Resolved flex grow.
    #[must_use]
    pub const fn flex_grow(&self) -> Option<f32> {
        self.flex_grow
    }

    /// Resolved flex shrink.
    #[must_use]
    pub const fn flex_shrink(&self) -> Option<f32> {
        self.flex_shrink
    }

    /// Resolved `[x, y]` overflow.
    #[must_use]
    pub const fn overflow(&self) -> Option<[Overflow; 2]> {
        self.overflow
    }

    /// Resolved `grid-template-columns` track count.
    #[must_use]
    pub const fn grid_columns(&self) -> Option<u16> {
        self.grid_columns
    }

    /// Resolved `grid-template-rows` track count.
    #[must_use]
    pub const fn grid_rows(&self) -> Option<u16> {
        self.grid_rows
    }

    /// Resolved `grid-column` span.
    #[must_use]
    pub const fn column_span(&self) -> Option<u16> {
        self.column_span
    }

    /// Resolved `grid-row` span.
    #[must_use]
    pub const fn row_span(&self) -> Option<u16> {
        self.row_span
    }

    /// Resolved horizontal text alignment.
    #[must_use]
    pub const fn text_align(&self) -> Option<TextAlignKind> {
        self.text_align
    }

    /// Resolved text case transform.
    #[must_use]
    pub const fn text_transform(&self) -> Option<TextTransformKind> {
        self.text_transform
    }

    /// Whether single-line ellipsis is requested.
    #[must_use]
    pub const fn truncate(&self) -> bool {
        self.truncate
    }

    /// Resolved multi-line clamp count.
    #[must_use]
    pub const fn line_clamp(&self) -> Option<u16> {
        self.line_clamp
    }

    /// Resolved line-height multiplier.
    #[must_use]
    pub const fn leading(&self) -> Option<f32> {
        self.leading
    }

    /// Resolved letter spacing in pixels.
    #[must_use]
    pub const fn tracking(&self) -> Option<f32> {
        self.tracking
    }

    /// Resolved text decoration.
    #[must_use]
    pub const fn decoration(&self) -> Option<DecorationKind> {
        self.decoration
    }

    /// 累积的 translate / scale 变换。
    #[must_use]
    pub const fn transform(&self) -> crate::components::css::TransformSpec {
        self.transform
    }

    /// 累积的滤镜链。
    #[must_use]
    pub const fn filter(&self) -> crate::components::css::FilterSpec {
        self.filter
    }

    /// 累积的过渡配置。
    #[must_use]
    pub const fn transition(&self) -> crate::components::css::TransitionSpec {
        self.transition
    }

    /// Resolved italic flag.
    #[must_use]
    pub const fn italic(&self) -> Option<bool> {
        self.italic
    }

    /// Builds an optional [`LayerSpec`] when opacity < 1.0, non-Normal blend, or backdrop blur is active.
    #[must_use]
    pub fn to_layer_spec(&self) -> Option<LayerSpec> {
        let op = self.opacity.unwrap_or(1.0);
        let bl = self.blend_mode.unwrap_or(BlendMode::Normal);
        let blur = self.backdrop_blur.unwrap_or(0.0);
        if op < 1.0 || bl != BlendMode::Normal || blur > 0.0 {
            Some(
                LayerSpec::new()
                    .with_opacity(op)
                    .with_blend(bl)
                    .with_backdrop_blur(blur),
            )
        } else {
            None
        }
    }
}

/// Configurable design preset aggregating token scales, breakpoints, and semantic shortcuts.
#[derive(Debug, Clone)]
pub struct StylePreset {
    design_system: DesignSystem,
    spacing: SpacingScale,
    radii: RadiiScale,
    breakpoints: BreakpointTable,
    shortcuts: HashMap<String, String>,
    /// `@utility` 声明的自定义原子类：类名 → 原始 CSS 声明体。
    custom_utilities: BTreeMap<String, String>,
    /// `@theme` 收集的自定义属性（键含 `--` 前缀）。
    theme_variables: BTreeMap<String, String>,
    /// `@custom-variant` 声明的自定义变体：变体名 → 条件表达式。
    custom_variants: BTreeMap<String, String>,
}

impl Default for StylePreset {
    fn default() -> Self {
        Self::for_system(DesignSystem::Tailwind)
    }
}

impl StylePreset {
    /// Builds a preset for `system` pre-populated with design-system-aware semantic shortcuts
    /// (`btn`, `btn-primary`, `btn-secondary`, `input`, `card`, `badge`).
    #[must_use]
    pub fn for_system(system: DesignSystem) -> Self {
        let breakpoints = match system {
            DesignSystem::Fluent => BreakpointTable::FLUENT,
            _ => BreakpointTable::TAILWIND,
        };
        let mut shortcuts = HashMap::new();
        let (btn_radius, primary_bg, card_radius, badge_style) = match system {
            DesignSystem::Shadcn => (
                "rounded-md",
                "bg-primary text-primary-foreground hover:opacity-90",
                "rounded-lg",
                "bg-secondary text-secondary-foreground",
            ),
            DesignSystem::ElementPlus => (
                "rounded",
                "bg-[#409eff] text-white hover:bg-[#337ecc]",
                "rounded",
                "bg-[#ecf5ff] text-[#409eff]",
            ),
            DesignSystem::NaiveUi => (
                "rounded-sm",
                "bg-[#18a058] text-white hover:bg-[#36ad6a]",
                "rounded-sm",
                "bg-[#edf7f2] text-[#18a058]",
            ),
            DesignSystem::Fluent => (
                "rounded",
                "bg-[#0078d4] text-white hover:bg-[#106ebe]",
                "rounded-lg",
                "bg-blue-100 text-blue-800",
            ),
            _ => (
                "rounded-md",
                "bg-blue-600 text-white hover:bg-blue-700",
                "rounded-lg",
                "bg-blue-100 text-blue-800",
            ),
        };
        shortcuts.insert(
            String::from("btn"),
            format!("px-4 py-2 {btn_radius} text-sm font-medium"),
        );
        shortcuts.insert(
            String::from("btn-primary"),
            format!("btn {primary_bg} disabled:opacity-50"),
        );
        shortcuts.insert(
            String::from("btn-secondary"),
            String::from("btn bg-secondary text-secondary-foreground hover:opacity-90"),
        );
        shortcuts.insert(
            String::from("input"),
            format!("px-3 py-2 {btn_radius} bg-background text-foreground ring-1 ring-input focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"),
        );
        shortcuts.insert(
            String::from("card"),
            format!("p-4 {card_radius} bg-card text-card-foreground shadow-sm ring-1 ring-border"),
        );
        shortcuts.insert(
            String::from("badge"),
            format!("px-2 py-0.5 rounded-full text-xs font-medium {badge_style}"),
        );
        Self {
            design_system: system,
            spacing: SpacingScale::default(),
            radii: RadiiScale::TAILWIND,
            breakpoints,
            shortcuts,
            custom_utilities: BTreeMap::new(),
            theme_variables: BTreeMap::new(),
            custom_variants: BTreeMap::new(),
        }
    }

    /// 导入一份解析好的 Tailwind v4 指令：`@theme` 变量、`@utility` 类与 `@custom-variant` 变体。
    ///
    /// 返回导入的总条目数。
    pub fn import_directives(
        &mut self,
        directives: &super::directives_tw::TailwindDirectives,
    ) -> usize {
        let mut imported = 0usize;
        for (key, value) in directives.theme() {
            self.theme_variables.insert(key.clone(), value.clone());
            imported += 1;
        }
        for (class, body) in directives.utilities() {
            self.custom_utilities.insert(class.clone(), body.clone());
            imported += 1;
        }
        for (name, selector) in directives.variants() {
            self.custom_variants.insert(name.clone(), selector.clone());
            imported += 1;
        }
        imported
    }

    /// 已导入的 `@custom-variant` 自定义变体表。
    #[must_use]
    pub const fn custom_variants(&self) -> &BTreeMap<String, String> {
        &self.custom_variants
    }

    /// 已导入的主题变量（键含 `--` 前缀）。
    #[must_use]
    pub const fn theme_variables(&self) -> &BTreeMap<String, String> {
        &self.theme_variables
    }

    /// 已导入的 `@utility` 自定义类及其原始声明体。
    #[must_use]
    pub const fn custom_utilities(&self) -> &BTreeMap<String, String> {
        &self.custom_utilities
    }

    /// 按命名空间查询主题变量，例如 `namespace("color")` 返回 `--color-*` 去前缀后的映射。
    #[must_use]
    pub fn theme_namespace(&self, namespace: &str) -> BTreeMap<String, String> {
        let prefix = format!("--{namespace}-");
        self.theme_variables
            .iter()
            .filter_map(|(key, value)| {
                key.strip_prefix(&prefix)
                    .map(|short| (short.to_owned(), value.clone()))
            })
            .collect()
    }

    /// Registers a custom semantic shortcut (`uno.engine.shortcuts`).
    pub fn register_shortcut(&mut self, name: impl Into<String>, expansion: impl Into<String>) {
        self.shortcuts.insert(name.into(), expansion.into());
    }

    /// Active [`DesignSystem`].
    #[must_use]
    pub const fn design_system(&self) -> DesignSystem {
        self.design_system
    }

    /// Configured responsive [`BreakpointTable`].
    #[must_use]
    pub const fn breakpoints(&self) -> BreakpointTable {
        self.breakpoints
    }

    /// Configured [`SpacingScale`].
    #[must_use]
    pub const fn spacing(&self) -> SpacingScale {
        self.spacing
    }
}

/// `display` 工具类解析结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayKind {
    /// `display: flex`。
    Flex,
    /// `display: grid`。
    Grid,
    /// `display: block`。
    Block,
    /// `display: inline`。
    Inline,
    /// `display: inline-flex`。
    InlineFlex,
    /// `display: inline-block`。
    InlineBlock,
    /// `display: none`。
    Hidden,
}

/// `text-*` 水平对齐。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlignKind {
    /// 左对齐。
    Left,
    /// 居中。
    Center,
    /// 右对齐。
    Right,
    /// 两端对齐。
    Justify,
}

/// 文字大小写变换。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTransformKind {
    /// 全大写。
    Uppercase,
    /// 全小写。
    Lowercase,
    /// 每词首字母大写。
    Capitalize,
    /// 不变换。
    None,
}

/// 文字装饰线。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationKind {
    /// 下划线。
    Underline,
    /// 删除线。
    LineThrough,
    /// 无装饰。
    NoUnderline,
}

#[derive(Debug, Clone)]
enum CompiledDecl {
    PadAll(f32),
    PadX(f32),
    PadY(f32),
    PadTop(f32),
    PadRight(f32),
    PadBottom(f32),
    PadLeft(f32),
    Gap(f32),
    Width(f32),
    Height(f32),
    Radius(f32),
    Background(Fill),
    Foreground(Rgba),
    FontSize(f32, Option<f32>),
    FontWeight(u16),
    Shadow(ShadowSpec, bool),
    RingWidth(f32),
    RingColor(Rgba),
    Opacity(f32),
    BlendMode(BlendMode),
    BackdropBlur(f32),
    Prose(Option<ProseSize>),
    /// `flex` / `block` / `grid` / `hidden` / `inline-*` 等。
    Display(DisplayKind),
    /// `flex-row` / `flex-col` / `flex-row-reverse` / `flex-col-reverse`。
    FlexDirection(apex::layout::style::FlexDirection),
    /// `flex-wrap` / `flex-nowrap` / `flex-wrap-reverse`。
    FlexWrap(apex::layout::style::FlexWrap),
    /// `items-*`。
    AlignItems(apex::layout::style::AlignItems),
    /// `justify-*`。
    JustifyContent(apex::layout::style::JustifyContent),
    /// `self-*`。
    AlignSelf(apex::layout::style::AlignSelf),
    /// `grow` / `grow-0` / `flex-grow-*`。
    FlexGrow(f32),
    /// `shrink` / `shrink-0`。
    FlexShrink(f32),
    /// `overflow-*`，[x, y]。
    Overflow([Overflow; 2]),
    /// `grid-cols-N`。
    GridColumns(u16),
    /// `grid-rows-N`。
    GridRows(u16),
    /// `col-span-N`。
    ColumnSpan(u16),
    /// `row-span-N`。
    RowSpan(u16),
    /// `text-left` / `center` / `right` / `justify`。
    TextAlign(TextAlignKind),
    /// `uppercase` / `lowercase` / `capitalize` / `normal-case`。
    TextTransform(TextTransformKind),
    /// `truncate`（单行省略）。
    Truncate,
    /// `line-clamp-N`（多行截断）。
    LineClamp(u16),
    /// `leading-*` 行高倍数。
    Leading(f32),
    /// `tracking-*` 字距。
    Tracking(f32),
    /// `underline` / `no-underline` / `line-through`。
    Decoration(DecorationKind),
    /// `italic` / `not-italic`。
    Italic(bool),
    /// `translate-*` / `scale-*` 的一次贡献。
    Transform(crate::components::css::TransformOp),
    /// `grayscale` / `blur-*` 等滤镜的一次贡献。
    Filter(crate::components::css::FilterOp),
    /// `transition[-*]` / `duration-*` / `delay-*` / `ease-*` 的一次贡献。
    Transition(crate::components::css::TransitionOp),
    /// `m-*` / `mx-*` / `my-*` / `mt/mr/mb/ml-*`。
    MarginAll(f32),
    MarginX(f32),
    MarginY(f32),
    MarginTop(f32),
    MarginRight(f32),
    MarginBottom(f32),
    MarginLeft(f32),
    /// `w-full` / `w-1/2` 等百分比宽度（`0.0..=1.0`）。
    WidthPercent(f32),
    /// `h-full` / `h-1/2` 等百分比高度（`0.0..=1.0`）。
    HeightPercent(f32),
    /// `static` / `relative` / `absolute` / `fixed` / `sticky`。
    Position(apex::layout::style::Position),
    /// `top-*` / `right-*` / `bottom-*` / `left-*` / `inset-*`。
    InsetAll(f32),
    InsetTop(f32),
    InsetRight(f32),
    InsetBottom(f32),
    InsetLeft(f32),
    /// `aspect-square` / `aspect-video` / `aspect-[w/h]`。
    AspectRatio(f32),
    /// `object-contain` / `cover` / `fill` / `none` / `scale-down`。
    ObjectFit(&'static str),
    /// `font-sans` / `font-serif` / `font-mono`。
    FontFamily(&'static str),
    /// `animate-spin` / `pulse` / `ping` / `bounce`。
    AnimationPreset(&'static str),
    /// `fill-*` / `stroke-*` 图标颜色。
    FillColor(Rgba),
    StrokeColor(Rgba),
    /// `space-x-*` / `space-y-*`。
    SpaceX(f32),
    SpaceY(f32),
    /// `col-start-N` / `row-start-N`。
    ColumnStart(i16),
    RowStart(i16),
    /// `bg-gradient-to-*` 方向与 `from-*` / `via-*` / `to-*` 色标。
    GradientDir(f32),
    GradientFrom(Rgba),
    GradientVia(Rgba),
    GradientTo(Rgba),
    /// `@utility` 自定义声明体。
    CustomBody(String),
}

impl CompiledDecl {
    fn property_name(&self) -> &'static str {
        match self {
            Self::PadAll(_) => "padding",
            Self::PadX(_) => "padding-inline",
            Self::PadY(_) => "padding-block",
            Self::PadTop(_) => "padding-top",
            Self::PadRight(_) => "padding-right",
            Self::PadBottom(_) => "padding-bottom",
            Self::PadLeft(_) => "padding-left",
            Self::MarginAll(_)
            | Self::MarginX(_)
            | Self::MarginY(_)
            | Self::MarginTop(_)
            | Self::MarginRight(_)
            | Self::MarginBottom(_)
            | Self::MarginLeft(_) => "margin",
            Self::Gap(_) | Self::SpaceX(_) | Self::SpaceY(_) => "gap",
            Self::Width(_) | Self::WidthPercent(_) => "width",
            Self::Height(_) | Self::HeightPercent(_) => "height",
            Self::Position(_) => "position",
            Self::InsetAll(_)
            | Self::InsetTop(_)
            | Self::InsetRight(_)
            | Self::InsetBottom(_)
            | Self::InsetLeft(_) => "inset",
            Self::AspectRatio(_) => "aspect-ratio",
            Self::ObjectFit(_) => "object-fit",
            Self::FontFamily(_) => "font-family",
            Self::AnimationPreset(_) => "animation",
            Self::FillColor(_) => "fill",
            Self::StrokeColor(_) => "stroke",
            Self::ColumnStart(_) => "grid-column",
            Self::RowStart(_) => "grid-row",
            Self::GradientDir(_)
            | Self::GradientFrom(_)
            | Self::GradientVia(_)
            | Self::GradientTo(_) => "background",
            Self::CustomBody(_) => "custom",
            Self::Radius(_) => "border-radius",
            Self::Background(_) => "background",
            Self::Foreground(_) => "color",
            Self::FontSize(_, _) => "font-size",
            Self::FontWeight(_) => "font-weight",
            Self::Shadow(_, false) => "box-shadow",
            Self::Shadow(_, true) => "inset-shadow",
            Self::RingWidth(_) | Self::RingColor(_) => "ring",
            Self::Opacity(_) => "opacity",
            Self::BlendMode(_) => "mix-blend-mode",
            Self::BackdropBlur(_) => "backdrop-blur",
            Self::Prose(_) => "font-size",
            Self::Display(_) => "display",
            Self::FlexDirection(_) => "flex-direction",
            Self::FlexWrap(_) => "flex-wrap",
            Self::AlignItems(_) => "align-items",
            Self::JustifyContent(_) => "justify-content",
            Self::AlignSelf(_) => "align-self",
            Self::FlexGrow(_) => "flex-grow",
            Self::FlexShrink(_) => "flex-shrink",
            Self::Overflow(_) => "overflow",
            Self::GridColumns(_) => "grid-template-columns",
            Self::GridRows(_) => "grid-template-rows",
            Self::ColumnSpan(_) => "grid-column",
            Self::RowSpan(_) => "grid-row",
            Self::TextAlign(_) => "text-align",
            Self::TextTransform(_) => "text-transform",
            Self::Truncate | Self::LineClamp(_) => "text-overflow",
            Self::Leading(_) => "line-height",
            Self::Tracking(_) => "letter-spacing",
            Self::Decoration(_) => "text-decoration",
            Self::Italic(_) => "font-style",
            Self::Transform(_) => "transform",
            Self::Filter(_) => "filter",
            Self::Transition(_) => "transition",
        }
    }
}

/// Pure-Rust Tailwind CSS v4 + UnoCSS utility compiler & runtime evaluator.
#[derive(Debug, Default, Clone)]
pub struct UtilityCompiler {
    preset: StylePreset,
}

impl UtilityCompiler {
    /// Creates a utility compiler backed by `preset`.
    #[must_use]
    pub const fn new(preset: StylePreset) -> Self {
        Self { preset }
    }

    /// Creates a compiler for a specific [`DesignSystem`].
    #[must_use]
    pub fn for_system(system: DesignSystem) -> Self {
        Self::new(StylePreset::for_system(system))
    }

    /// Mutable access to the underlying [`StylePreset`] for registering custom shortcuts.
    pub fn preset_mut(&mut self) -> &mut StylePreset {
        &mut self.preset
    }

    /// Expands `@apply` / shortcut composition graph topologically, rejecting cycles (`tw.engine.apply`).
    ///
    /// # Errors
    /// Returns an error string if a circular shortcut reference is detected.
    pub fn compose_apply(&self, class_list: &str) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        let mut visiting = HashSet::new();
        for tok in class_list.split_whitespace() {
            self.expand_token_checked(tok, 0, &mut visiting, &mut out)?;
        }
        Ok(out)
    }

    fn expand_token_checked(
        &self,
        token: &str,
        depth: usize,
        visiting: &mut HashSet<String>,
        out: &mut Vec<String>,
    ) -> Result<(), String> {
        if let Some(expansion) = self.preset.shortcuts.get(token) {
            if !visiting.insert(token.to_owned()) {
                return Err(format!("circular @apply/shortcut detected on '{token}'"));
            }
            if depth >= MAX_SHORTCUT_DEPTH {
                visiting.remove(token);
                return Err(format!(
                    "shortcut nesting depth exceeded {MAX_SHORTCUT_DEPTH} at '{token}'"
                ));
            }
            for sub in expansion.split_whitespace() {
                self.expand_token_checked(sub, depth + 1, visiting, out)?;
            }
            visiting.remove(token);
        } else {
            out.push(token.to_owned());
        }
        Ok(())
    }

    /// Evaluates a space-separated Tailwind/UnoCSS class list against `state`, resolving nested
    /// shortcuts, variant chains, layer & property ordering, and `!important` priority.
    #[must_use]
    pub fn evaluate(&self, class_list: &str, state: &StyleState) -> ResolvedUtilityStyle {
        let mut expanded: Vec<(StyleLayer, Candidate)> = Vec::new();
        for raw in class_list.split_whitespace() {
            let Some(cand) = Candidate::parse(raw) else {
                continue;
            };
            self.expand_candidate(&cand, 0, StyleLayer::Utilities, &mut expanded);
        }

        /// 收集满足当前变体条件的声明，并按 (important, layer, variant_count, property_order, source_idx) 稳定排序。
        type DeclRank = (bool, i32, usize, u16, usize);
        let mut active: Vec<(DeclRank, CompiledDecl)> = Vec::new();
        for (src_idx, (layer, cand)) in expanded.into_iter().enumerate() {
            if !self.variants_match(cand.variants(), state) {
                continue;
            }
            if let Some(decl) = self.compile_utility(&cand) {
                let rank = (
                    cand.is_important(),
                    layer as i32,
                    cand.variants().len(),
                    property_order_rank(decl.property_name()),
                    src_idx,
                );
                active.push((rank, decl));
            }
        }
        active.sort_by_key(|(rank, _)| *rank);

        let mut resolved = ResolvedUtilityStyle::default();
        let mut ring_width: Option<f32> = None;
        let mut ring_color: Option<Rgba> = None;
        let mut grad_dir: Option<f32> = None;
        let mut grad_from: Option<Rgba> = None;
        let mut grad_via: Option<Rgba> = None;
        let mut grad_to: Option<Rgba> = None;
        for (_, decl) in active {
            match decl {
                CompiledDecl::PadAll(v) => resolved.padding = [Some(v); 4],
                CompiledDecl::PadX(v) => {
                    resolved.padding[1] = Some(v);
                    resolved.padding[3] = Some(v);
                }
                CompiledDecl::PadY(v) => {
                    resolved.padding[0] = Some(v);
                    resolved.padding[2] = Some(v);
                }
                CompiledDecl::PadTop(v) => resolved.padding[0] = Some(v),
                CompiledDecl::PadRight(v) => resolved.padding[1] = Some(v),
                CompiledDecl::PadBottom(v) => resolved.padding[2] = Some(v),
                CompiledDecl::PadLeft(v) => resolved.padding[3] = Some(v),
                CompiledDecl::MarginAll(v) => resolved.margin = [Some(v); 4],
                CompiledDecl::MarginX(v) => {
                    resolved.margin[1] = Some(v);
                    resolved.margin[3] = Some(v);
                }
                CompiledDecl::MarginY(v) => {
                    resolved.margin[0] = Some(v);
                    resolved.margin[2] = Some(v);
                }
                CompiledDecl::MarginTop(v) => resolved.margin[0] = Some(v),
                CompiledDecl::MarginRight(v) => resolved.margin[1] = Some(v),
                CompiledDecl::MarginBottom(v) => resolved.margin[2] = Some(v),
                CompiledDecl::MarginLeft(v) => resolved.margin[3] = Some(v),
                CompiledDecl::Gap(v) => resolved.gap = Some(v),
                CompiledDecl::Width(v) => resolved.width = Some(v),
                CompiledDecl::Height(v) => resolved.height = Some(v),
                CompiledDecl::WidthPercent(p) => resolved.width_percent = Some(p),
                CompiledDecl::HeightPercent(p) => resolved.height_percent = Some(p),
                CompiledDecl::Position(pos) => resolved.position = Some(pos),
                CompiledDecl::InsetAll(v) => resolved.inset = [Some(v); 4],
                CompiledDecl::InsetTop(v) => resolved.inset[0] = Some(v),
                CompiledDecl::InsetRight(v) => resolved.inset[1] = Some(v),
                CompiledDecl::InsetBottom(v) => resolved.inset[2] = Some(v),
                CompiledDecl::InsetLeft(v) => resolved.inset[3] = Some(v),
                CompiledDecl::AspectRatio(r) => resolved.aspect_ratio = Some(r),
                CompiledDecl::ObjectFit(f) => resolved.object_fit = Some(f),
                CompiledDecl::FontFamily(f) => resolved.font_family = Some(f),
                CompiledDecl::AnimationPreset(a) => resolved.animation_preset = Some(a),
                CompiledDecl::FillColor(c) => resolved.fill_color = Some(c),
                CompiledDecl::StrokeColor(c) => resolved.stroke_color = Some(c),
                CompiledDecl::SpaceX(v) => {
                    resolved.space_x = Some(v);
                    if resolved.gap.is_none() {
                        resolved.gap = Some(v);
                    }
                }
                CompiledDecl::SpaceY(v) => {
                    resolved.space_y = Some(v);
                    if resolved.gap.is_none() {
                        resolved.gap = Some(v);
                    }
                }
                CompiledDecl::ColumnStart(c) => resolved.column_start = Some(c),
                CompiledDecl::RowStart(r) => resolved.row_start = Some(r),
                CompiledDecl::GradientDir(deg) => grad_dir = Some(deg),
                CompiledDecl::GradientFrom(c) => grad_from = Some(c),
                CompiledDecl::GradientVia(c) => grad_via = Some(c),
                CompiledDecl::GradientTo(c) => grad_to = Some(c),
                CompiledDecl::CustomBody(body) => {
                    apply_custom_utility_body(&body, &mut resolved, &self.preset.theme_variables)
                }
                CompiledDecl::Radius(v) => resolved.radius = Some(v),
                CompiledDecl::Background(c) => resolved.background = Some(c),
                CompiledDecl::Foreground(c) => resolved.foreground = Some(c),
                CompiledDecl::FontSize(sz, lh) => {
                    resolved.font_size = Some(sz);
                    if let Some(h) = lh {
                        resolved.line_height = Some(h);
                    }
                }
                CompiledDecl::FontWeight(w) => resolved.font_weight = Some(w),
                CompiledDecl::Shadow(spec, inset) => resolved.shadow = Some((spec, inset)),
                CompiledDecl::RingWidth(w) => ring_width = Some(w),
                CompiledDecl::RingColor(c) => ring_color = Some(c),
                CompiledDecl::Opacity(o) => resolved.opacity = Some(o),
                CompiledDecl::BlendMode(m) => resolved.blend_mode = Some(m),
                CompiledDecl::BackdropBlur(b) => resolved.backdrop_blur = Some(b),
                CompiledDecl::Prose(opt) => {
                    resolved.prose = opt.map(|sz| TypographyPreset::new(sz, state.dark));
                }
                CompiledDecl::Display(kind) => resolved.display = Some(kind),
                CompiledDecl::FlexDirection(dir) => resolved.flex_direction = Some(dir),
                CompiledDecl::FlexWrap(wrap) => resolved.flex_wrap = Some(wrap),
                CompiledDecl::AlignItems(align) => resolved.align_items = Some(align),
                CompiledDecl::JustifyContent(justify) => resolved.justify_content = Some(justify),
                CompiledDecl::AlignSelf(align) => resolved.align_self = Some(align),
                CompiledDecl::FlexGrow(grow) => resolved.flex_grow = Some(grow),
                CompiledDecl::FlexShrink(shrink) => resolved.flex_shrink = Some(shrink),
                CompiledDecl::Overflow(overflow) => resolved.overflow = Some(overflow),
                CompiledDecl::GridColumns(n) => resolved.grid_columns = Some(n),
                CompiledDecl::GridRows(n) => resolved.grid_rows = Some(n),
                CompiledDecl::ColumnSpan(n) => resolved.column_span = Some(n),
                CompiledDecl::RowSpan(n) => resolved.row_span = Some(n),
                CompiledDecl::TextAlign(align) => resolved.text_align = Some(align),
                CompiledDecl::TextTransform(transform) => resolved.text_transform = Some(transform),
                CompiledDecl::Truncate => resolved.truncate = true,
                CompiledDecl::LineClamp(n) => resolved.line_clamp = Some(n),
                CompiledDecl::Leading(mult) => resolved.leading = Some(mult),
                CompiledDecl::Tracking(px) => resolved.tracking = Some(px),
                CompiledDecl::Decoration(decoration) => resolved.decoration = Some(decoration),
                CompiledDecl::Italic(italic) => resolved.italic = Some(italic),
                CompiledDecl::Transform(op) => resolved.transform.apply_op(op),
                CompiledDecl::Filter(op) => resolved.filter.apply_op(op),
                CompiledDecl::Transition(op) => resolved.transition.apply_op(op),
            }
        }
        if let Some(w) = ring_width
            && w > 0.0
        {
            let default_ring = resolve_tailwind_color("blue-500")
                .map_or_else(Rgba::default, |c| Rgba::new(c, 160));
            resolved.ring = Some((ring_color.unwrap_or(default_ring), w));
        }
        // `bg-gradient-to-*` + `from-*` / `via-*` / `to-*` 三色标渐变自动合成为 Fill。
        if grad_dir.is_some()
            && let Some(from) = grad_from
        {
            let to = grad_to
                .or(grad_via)
                .unwrap_or_else(|| Rgba::new(*from.color(), 0));
            let angle = grad_dir.unwrap_or(180.0);
            let mut stops = vec![(0.0_f32, from)];
            if let Some(mid) = grad_via {
                stops.push((0.5_f32, mid));
            }
            stops.push((1.0_f32, to));
            if let Some(lg) = LinearGradient::new(angle, stops) {
                resolved.background = Some(Fill::LinearSrgb(lg));
            }
        }
        resolved
    }

    fn expand_candidate(
        &self,
        cand: &Candidate,
        depth: usize,
        layer: StyleLayer,
        out: &mut Vec<(StyleLayer, Candidate)>,
    ) {
        if depth < MAX_SHORTCUT_DEPTH
            && let Some(expansion) = self.preset.shortcuts.get(cand.utility())
        {
            for sub_raw in expansion.split_whitespace() {
                if let Some(mut sub) = Candidate::parse(sub_raw) {
                    // 外层变体包装快捷方式内层变体。
                    let mut combined = cand.variants().to_vec();
                    combined.extend(sub.variants);
                    sub.variants = combined;
                    sub.important |= cand.important;
                    self.expand_candidate(&sub, depth + 1, StyleLayer::Shortcuts, out);
                }
            }
            return;
        }
        out.push((layer, cand.clone()));
    }

    fn variants_match(&self, variants: &[String], state: &StyleState) -> bool {
        variants.iter().all(|v| self.variant_matches(v, state))
    }

    fn variant_matches(&self, variant: &str, s: &StyleState) -> bool {
        if let Some(inner) = variant.strip_prefix("not-") {
            return !self.variant_matches(inner, s);
        }
        if let Some(expr) = self.preset.custom_variants.get(variant) {
            return eval_custom_variant_expr(expr, s);
        }
        if let Some(bp) = self.preset.breakpoints.min_width(variant) {
            return s.viewport_width >= bp;
        }
        if let Some(c_name) = variant.strip_prefix('@')
            && let Some(cw) = ContainerSizeTable::width_px(c_name)
        {
            return s.container_width >= cw;
        }
        if let Some(aria) = variant.strip_prefix("aria-") {
            return match aria.split_once('=') {
                Some((k, v)) => s.aria_attrs.get(k).is_some_and(|val| val == v),
                None => s.aria_attrs.get(aria).is_some_and(|val| val == "true"),
            };
        }
        if let Some(data) = variant.strip_prefix("data-") {
            return match data.split_once('=') {
                Some((k, v)) => s.data_attrs.get(k).is_some_and(|val| val == v),
                None => s.data_attrs.contains_key(data),
            };
        }
        match variant {
            "hover" => s.hovered && !s.disabled,
            "active" => s.pressed && !s.disabled,
            "focus" => s.focused,
            "focus-visible" => s.focus_visible,
            "disabled" => s.disabled,
            "enabled" => !s.disabled,
            "selected" => s.selected,
            "checked" => s.checked,
            "invalid" => s.invalid,
            "valid" => !s.invalid,
            "dark" => s.dark,
            "light" => !s.dark,
            "contrast-more" => s.high_contrast,
            "rtl" => s.rtl,
            "ltr" => !s.rtl,
            "motion-reduce" => s.reduced_motion,
            "motion-safe" => !s.reduced_motion,
            "first" => s.sibling_index == 0,
            "last" => s.sibling_count > 0 && s.sibling_index + 1 == s.sibling_count,
            "odd" => s.sibling_index.is_multiple_of(2),
            "even" => !s.sibling_index.is_multiple_of(2),
            "group-hover" => s.group_hovered,
            "group-focus" => s.group_focused,
            "peer-checked" => s.peer_checked,
            "peer-invalid" => s.peer_invalid,
            "has-checked" => s.has_checked_child,
            _ => false,
        }
    }

    fn compile_utility(&self, cand: &Candidate) -> Option<CompiledDecl> {
        let u = cand.utility();
        // 1. 优先匹配经 `@utility` 导入的自定义工具类。
        if let Some(body) = self.preset.custom_utilities.get(u) {
            return Some(CompiledDecl::CustomBody(body.clone()));
        }
        // 2. `@tailwindcss/forms` 基础表单样式快捷类。
        if matches!(
            u,
            "form-input" | "form-select" | "form-checkbox" | "form-radio" | "form-textarea"
        ) {
            return Some(CompiledDecl::RingWidth(1.0));
        }
        if u == "not-prose" {
            return Some(CompiledDecl::Prose(None));
        }
        if u == "prose" {
            return Some(CompiledDecl::Prose(Some(ProseSize::Base)));
        }
        if let Some(rest) = u.strip_prefix("prose-") {
            let sz = match rest {
                "sm" | "compact" => Some(ProseSize::Compact),
                "base" => Some(ProseSize::Base),
                "lg" => Some(ProseSize::Comfortable),
                "xl" => Some(ProseSize::Large),
                _ => None,
            };
            if sz.is_some() {
                return Some(CompiledDecl::Prose(sz));
            }
        }
        if let Some(v) = u.strip_prefix("p-") {
            return self.parse_spacing_val(v).map(CompiledDecl::PadAll);
        }
        if let Some(v) = u.strip_prefix("px-") {
            return self.parse_spacing_val(v).map(CompiledDecl::PadX);
        }
        if let Some(v) = u.strip_prefix("py-") {
            return self.parse_spacing_val(v).map(CompiledDecl::PadY);
        }
        if let Some(v) = u.strip_prefix("pt-") {
            return self.parse_spacing_val(v).map(CompiledDecl::PadTop);
        }
        if let Some(v) = u.strip_prefix("pr-").or_else(|| u.strip_prefix("pe-")) {
            return self.parse_spacing_val(v).map(CompiledDecl::PadRight);
        }
        if let Some(v) = u.strip_prefix("pb-") {
            return self.parse_spacing_val(v).map(CompiledDecl::PadBottom);
        }
        if let Some(v) = u.strip_prefix("pl-").or_else(|| u.strip_prefix("ps-")) {
            return self.parse_spacing_val(v).map(CompiledDecl::PadLeft);
        }
        if let Some(v) = u.strip_prefix("gap-") {
            return self.parse_spacing_val(v).map(CompiledDecl::Gap);
        }
        if let Some(v) = u.strip_prefix("m-") {
            return self.parse_spacing_val(v).map(CompiledDecl::MarginAll);
        }
        if let Some(v) = u.strip_prefix("mx-") {
            return self.parse_spacing_val(v).map(CompiledDecl::MarginX);
        }
        if let Some(v) = u.strip_prefix("my-") {
            return self.parse_spacing_val(v).map(CompiledDecl::MarginY);
        }
        if let Some(v) = u.strip_prefix("mt-") {
            return self.parse_spacing_val(v).map(CompiledDecl::MarginTop);
        }
        if let Some(v) = u.strip_prefix("mr-").or_else(|| u.strip_prefix("me-")) {
            return self.parse_spacing_val(v).map(CompiledDecl::MarginRight);
        }
        if let Some(v) = u.strip_prefix("mb-") {
            return self.parse_spacing_val(v).map(CompiledDecl::MarginBottom);
        }
        if let Some(v) = u.strip_prefix("ml-").or_else(|| u.strip_prefix("ms-")) {
            return self.parse_spacing_val(v).map(CompiledDecl::MarginLeft);
        }
        if let Some(v) = u.strip_prefix("space-x-") {
            return self.parse_spacing_val(v).map(CompiledDecl::SpaceX);
        }
        if let Some(v) = u.strip_prefix("space-y-") {
            return self.parse_spacing_val(v).map(CompiledDecl::SpaceY);
        }
        if let Some(v) = u.strip_prefix("w-") {
            if let Some(pct) = parse_size_fraction(v) {
                return Some(CompiledDecl::WidthPercent(pct));
            }
            return self.parse_spacing_val(v).map(CompiledDecl::Width);
        }
        if let Some(v) = u.strip_prefix("h-") {
            if let Some(pct) = parse_size_fraction(v) {
                return Some(CompiledDecl::HeightPercent(pct));
            }
            return self.parse_spacing_val(v).map(CompiledDecl::Height);
        }
        if let Some(v) = u.strip_prefix("inset-shadow-") {
            let key = format!("inset-{v}");
            return resolve_shadow_preset(&key)
                .map(|l| CompiledDecl::Shadow(l.to_shadow_spec().0, true));
        }
        if let Some(v) = u.strip_prefix("inset-")
            && let Some(spacing) = self.parse_spacing_val(v)
        {
            return Some(CompiledDecl::InsetAll(spacing));
        }
        if let Some(v) = u.strip_prefix("top-") {
            return self.parse_spacing_val(v).map(CompiledDecl::InsetTop);
        }
        if let Some(v) = u.strip_prefix("right-") {
            return self.parse_spacing_val(v).map(CompiledDecl::InsetRight);
        }
        if let Some(v) = u.strip_prefix("bottom-") {
            return self.parse_spacing_val(v).map(CompiledDecl::InsetBottom);
        }
        if let Some(v) = u.strip_prefix("left-") {
            return self.parse_spacing_val(v).map(CompiledDecl::InsetLeft);
        }
        if let Some(v) = u.strip_prefix("aspect-") {
            return parse_aspect_ratio_val(v).map(CompiledDecl::AspectRatio);
        }
        if let Some(v) = u.strip_prefix("col-start-") {
            return v.parse::<i16>().ok().map(CompiledDecl::ColumnStart);
        }
        if let Some(v) = u.strip_prefix("row-start-") {
            return v.parse::<i16>().ok().map(CompiledDecl::RowStart);
        }
        if u == "flex-1" {
            return Some(CompiledDecl::FlexGrow(1.0));
        }
        match u {
            "static" | "relative" | "sticky" => {
                return Some(CompiledDecl::Position(
                    apex::layout::style::Position::Relative,
                ));
            }
            "absolute" | "fixed" => {
                return Some(CompiledDecl::Position(
                    apex::layout::style::Position::Absolute,
                ));
            }
            "object-contain" => return Some(CompiledDecl::ObjectFit("contain")),
            "object-cover" => return Some(CompiledDecl::ObjectFit("cover")),
            "object-fill" => return Some(CompiledDecl::ObjectFit("fill")),
            "object-none" => return Some(CompiledDecl::ObjectFit("none")),
            "object-scale-down" => return Some(CompiledDecl::ObjectFit("scale-down")),
            "font-sans" => return Some(CompiledDecl::FontFamily("sans")),
            "font-serif" => return Some(CompiledDecl::FontFamily("serif")),
            "font-mono" => return Some(CompiledDecl::FontFamily("mono")),
            "animate-spin" => return Some(CompiledDecl::AnimationPreset("spin")),
            "animate-pulse" => return Some(CompiledDecl::AnimationPreset("pulse")),
            "animate-ping" => return Some(CompiledDecl::AnimationPreset("ping")),
            "animate-bounce" => return Some(CompiledDecl::AnimationPreset("bounce")),
            "bg-gradient-to-b" => return Some(CompiledDecl::GradientDir(180.0)),
            "bg-gradient-to-t" => return Some(CompiledDecl::GradientDir(0.0)),
            "bg-gradient-to-r" => return Some(CompiledDecl::GradientDir(90.0)),
            "bg-gradient-to-l" => return Some(CompiledDecl::GradientDir(270.0)),
            "bg-gradient-to-br" => return Some(CompiledDecl::GradientDir(135.0)),
            "bg-gradient-to-bl" => return Some(CompiledDecl::GradientDir(225.0)),
            "bg-gradient-to-tr" => return Some(CompiledDecl::GradientDir(45.0)),
            "bg-gradient-to-tl" => return Some(CompiledDecl::GradientDir(315.0)),
            _ => {}
        }
        if let Some(decl) = compile_layout_utility(u) {
            return Some(decl);
        }
        // 变换需要间距表（`translate-x-4` 的 4 是 spacing scale 的键），
        // 因此用本编译器的方法而不是 transform 模块的自由函数。
        if let Some(decl) = self.compile_transform_utility(u) {
            return Some(decl);
        }
        if let Some(op) = crate::components::css::parse_filter_utility(u) {
            return Some(CompiledDecl::Filter(op));
        }
        if let Some(op) = crate::components::css::parse_transition_utility(u) {
            return Some(CompiledDecl::Transition(op));
        }
        self.compile_visual_utility(u, cand.alpha_modifier())
    }

    /// 解析 `translate-*` / `scale-*`。
    ///
    /// 与 [`compile_layout_utility`] 的分工：布局类映射到 Taffy，变换类映射到绘制期的
    /// 几何映射（[`crate::components::css::TransformSpec::map_rect`]），不影响布局盒。
    fn compile_transform_utility(&self, u: &str) -> Option<CompiledDecl> {
        use crate::components::css::{AxisShift, TransformOp};
        // translate-x-* / translate-y-*
        if let Some(rest) = u.strip_prefix("translate-x-") {
            let shift = self.parse_translate_shift(rest)?;
            return Some(CompiledDecl::Transform(TransformOp::Translate {
                axis: 0,
                shift,
            }));
        }
        if let Some(rest) = u.strip_prefix("translate-y-") {
            let shift = self.parse_translate_shift(rest)?;
            return Some(CompiledDecl::Transform(TransformOp::Translate {
                axis: 1,
                shift,
            }));
        }
        // scale / scale-x-* / scale-y-*
        if u == "scale" {
            return Some(CompiledDecl::Transform(TransformOp::Scale {
                axis: None,
                factor: 1.0,
            }));
        }
        if let Some(rest) = u.strip_prefix("scale-x-") {
            return parse_scale_factor(rest).map(|factor| {
                CompiledDecl::Transform(TransformOp::Scale {
                    axis: Some(0),
                    factor,
                })
            });
        }
        if let Some(rest) = u.strip_prefix("scale-y-") {
            return parse_scale_factor(rest).map(|factor| {
                CompiledDecl::Transform(TransformOp::Scale {
                    axis: Some(1),
                    factor,
                })
            });
        }
        if let Some(rest) = u.strip_prefix("scale-") {
            return parse_scale_factor(rest)
                .map(|factor| CompiledDecl::Transform(TransformOp::Scale { axis: None, factor }));
        }
        // rotate-* / -rotate-* / rotate-[30deg]
        if let Some(rest) = u.strip_prefix("-rotate-") {
            return parse_rotate_degrees(rest)
                .map(|deg| CompiledDecl::Transform(TransformOp::Rotate { degrees: -deg }));
        }
        if let Some(rest) = u.strip_prefix("rotate-") {
            return parse_rotate_degrees(rest)
                .map(|degrees| CompiledDecl::Transform(TransformOp::Rotate { degrees }));
        }
        let _ = AxisShift::new(0.0, 0.0);
        None
    }

    /// `translate-*` 的位移值：支持间距键、任意像素与分数（`-1/2`）。
    fn parse_translate_shift(&self, raw: &str) -> Option<crate::components::css::AxisShift> {
        // 分数形式：`1/2`、`-1/2`、`2/3`。
        if let Some((numerator, denominator)) = raw.split_once('/') {
            let n: f32 = numerator.parse().ok()?;
            let d: f32 = denominator.parse().ok()?;
            if d == 0.0 {
                return None;
            }
            return Some(crate::components::css::AxisShift::new(0.0, n / d));
        }
        self.parse_spacing_val(raw)
            .map(|px| crate::components::css::AxisShift::new(px, 0.0))
    }

    fn compile_visual_utility(&self, u: &str, alpha: Option<f32>) -> Option<CompiledDecl> {
        if u == "rounded" {
            return self.preset.radii.get("md").map(CompiledDecl::Radius);
        }
        if let Some(v) = u.strip_prefix("rounded-") {
            if let Some(raw_theme) = self.preset.theme_variables.get(&format!("--radius-{v}"))
                && let Some(px) = parse_css_px_value(raw_theme)
            {
                return Some(CompiledDecl::Radius(px));
            }
            return self
                .preset
                .radii
                .get(v)
                .or_else(|| parse_arbitrary_px(v))
                .map(CompiledDecl::Radius);
        }
        if let Some(v) = u.strip_prefix("bg-") {
            return parse_utility_gradient(v)
                .or_else(|| self.resolve_color_with_theme(v, alpha).map(Fill::Solid))
                .map(CompiledDecl::Background);
        }
        if let Some(v) = u.strip_prefix("from-") {
            return self
                .resolve_color_with_theme(v, alpha)
                .map(CompiledDecl::GradientFrom);
        }
        if let Some(v) = u.strip_prefix("via-") {
            return self
                .resolve_color_with_theme(v, alpha)
                .map(CompiledDecl::GradientVia);
        }
        if let Some(v) = u.strip_prefix("to-") {
            return self
                .resolve_color_with_theme(v, alpha)
                .map(CompiledDecl::GradientTo);
        }
        if let Some(v) = u.strip_prefix("fill-") {
            return self
                .resolve_color_with_theme(v, alpha)
                .map(CompiledDecl::FillColor);
        }
        if let Some(v) = u.strip_prefix("stroke-") {
            return self
                .resolve_color_with_theme(v, alpha)
                .map(CompiledDecl::StrokeColor);
        }
        if let Some(v) = u.strip_prefix("text-") {
            return compile_text_utility(v, alpha).or_else(|| {
                self.resolve_color_with_theme(v, alpha)
                    .map(CompiledDecl::Foreground)
            });
        }
        if let Some(v) = u.strip_prefix("font-") {
            return TypeScale::weight(v).map(CompiledDecl::FontWeight);
        }
        if u == "shadow" {
            return resolve_shadow_preset("md")
                .map(|l| CompiledDecl::Shadow(l.to_shadow_spec().0, false));
        }
        if let Some(v) = u.strip_prefix("shadow-") {
            return resolve_shadow_preset(v)
                .map(|l| CompiledDecl::Shadow(l.to_shadow_spec().0, l.is_inset()));
        }
        if let Some(v) = u.strip_prefix("drop-shadow-") {
            return resolve_shadow_preset(v)
                .map(|l| CompiledDecl::Shadow(l.to_shadow_spec().0, false));
        }
        if u == "drop-shadow" {
            return resolve_shadow_preset("sm")
                .map(|l| CompiledDecl::Shadow(l.to_shadow_spec().0, false));
        }
        if u == "border" || u == "divide-x" || u == "divide-y" {
            return Some(CompiledDecl::RingWidth(1.0));
        }
        if let Some(v) = u.strip_prefix("border-") {
            if let Ok(w) = v.parse::<f32>() {
                return Some(CompiledDecl::RingWidth(w.max(0.0)));
            }
            if let Some(px) = parse_arbitrary_px(v) {
                return Some(CompiledDecl::RingWidth(px.max(0.0)));
            }
            return self
                .resolve_color_with_theme(v, alpha)
                .map(CompiledDecl::RingColor);
        }
        if let Some(v) = u.strip_prefix("divide-") {
            if let Ok(w) = v.parse::<f32>() {
                return Some(CompiledDecl::RingWidth(w.max(0.0)));
            }
            return self
                .resolve_color_with_theme(v, alpha)
                .map(CompiledDecl::RingColor);
        }
        if u == "ring" {
            return Some(CompiledDecl::RingWidth(3.0));
        }
        if let Some(v) = u.strip_prefix("ring-") {
            if let Ok(w) = v.parse::<f32>() {
                return Some(CompiledDecl::RingWidth(w.max(0.0)));
            }
            return self
                .resolve_color_with_theme(v, alpha)
                .map(CompiledDecl::RingColor);
        }
        if let Some(v) = u.strip_prefix("opacity-")
            && let Ok(pct) = v.parse::<f32>()
        {
            return Some(CompiledDecl::Opacity((pct / 100.0).clamp(0.0, 1.0)));
        }
        if let Some(v) = u.strip_prefix("backdrop-blur-") {
            return EffectsTokens::blur_px(v).map(CompiledDecl::BackdropBlur);
        }
        if u == "backdrop-blur" {
            return EffectsTokens::blur_px("md").map(CompiledDecl::BackdropBlur);
        }
        if let Some(v) = u.strip_prefix("mix-blend-") {
            return parse_blend_mode(v).map(CompiledDecl::BlendMode);
        }
        None
    }

    fn parse_spacing_val(&self, raw: &str) -> Option<f32> {
        if let Some(theme_val) = self.preset.theme_variables.get(&format!("--spacing-{raw}"))
            && let Some(px) = parse_css_px_value(theme_val)
        {
            return Some(px);
        }
        if let Some(px) = parse_arbitrary_px(raw) {
            return Some(px);
        }
        if let Some(named) = self.preset.spacing.named(raw) {
            return Some(named);
        }
        raw.parse::<f32>().ok().map(|n| self.preset.spacing.px(n))
    }

    /// 优先查询 `@theme --color-<token>`，其次查询 shadcn 语义色表，再回退 Tailwind 288 色盘。
    fn resolve_color_with_theme(&self, token: &str, alpha: Option<f32>) -> Option<Rgba> {
        if let Some(raw) = self.preset.theme_variables.get(&format!("--color-{token}"))
            && let Some(rgba) = parse_color(raw)
        {
            return Some(match alpha {
                Some(a) => rgba.with_alpha_fraction(a),
                None => rgba,
            });
        }
        if let Some(rgba) = resolve_shadcn_semantic_color(token) {
            return Some(match alpha {
                Some(a) => rgba.with_alpha_fraction(a),
                None => rgba,
            });
        }
        parse_utility_color(token, alpha)
    }
}

/// 解析 `rotate-45` / `rotate-[30deg]` 旋转角度值（单位度）。
fn parse_rotate_degrees(raw: &str) -> Option<f32> {
    let trimmed = raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(raw)
        .trim();
    let val = if let Some(rad) = trimmed.strip_suffix("rad") {
        rad.trim().parse::<f32>().ok()?.to_degrees()
    } else if let Some(turn) = trimmed.strip_suffix("turn") {
        turn.trim().parse::<f32>().ok()? * 360.0
    } else {
        trimmed
            .strip_suffix("deg")
            .unwrap_or(trimmed)
            .trim()
            .parse::<f32>()
            .ok()?
    };
    val.is_finite().then_some(val)
}

/// 解析 `w-full` / `w-1/2` / `w-2/3` / `w-screen` 等比例宽度/高度值。
fn parse_size_fraction(raw: &str) -> Option<f32> {
    if raw == "full" || raw == "screen" {
        return Some(1.0);
    }
    if let Some((n, d)) = raw.split_once('/') {
        let num: f32 = n.parse().ok()?;
        let den: f32 = d.parse().ok()?;
        if den > 0.0 && num >= 0.0 {
            return Some((num / den).clamp(0.0, 1.0));
        }
    }
    None
}

/// 解析 `aspect-square` / `aspect-video` / `aspect-[16/9]`。
fn parse_aspect_ratio_val(raw: &str) -> Option<f32> {
    match raw {
        "square" => Some(1.0),
        "video" => Some(16.0 / 9.0),
        other => {
            let inner = other.strip_prefix('[')?.strip_suffix(']')?.trim();
            if let Some((w, h)) = inner.split_once('/') {
                let wf: f32 = w.trim().parse().ok()?;
                let hf: f32 = h.trim().parse().ok()?;
                (wf > 0.0 && hf > 0.0).then_some(wf / hf)
            } else {
                inner
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0)
            }
        }
    }
}

/// 解析 `@theme` 变量里的像素或 rem 长度值（例如 `12px` / `1.5rem`）。
fn parse_css_px_value(raw: &str) -> Option<f32> {
    let trimmed = raw.trim();
    if let Some(px) = trimmed.strip_suffix("px") {
        return px.trim().parse::<f32>().ok().filter(|v| v.is_finite());
    }
    if let Some(rem) = trimmed.strip_suffix("rem") {
        return rem
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|r| r * 16.0);
    }
    trimmed.parse::<f32>().ok().filter(|v| v.is_finite())
}

/// 将全部 32 个 shadcn/ui 语义类名映射到动态 [`crate::components::ColorToken`]（含 `chart-1..5` 与 `sidebar*`）。
#[must_use]
pub fn resolve_shadcn_semantic_token(name: &str) -> Option<crate::components::ColorToken> {
    use crate::components::ColorToken;
    Some(match name {
        "background" => ColorToken::Canvas,
        "foreground" => ColorToken::Text,
        "card" | "sidebar" => ColorToken::Layer,
        "popover" => ColorToken::Overlay,
        "card-foreground" | "popover-foreground" | "sidebar-foreground" => ColorToken::Text,
        "primary" | "sidebar-primary" => ColorToken::Action,
        "primary-foreground" | "sidebar-primary-foreground" | "destructive-foreground" => {
            ColorToken::OnAction
        }
        "secondary" | "muted" | "accent" | "sidebar-accent" => ColorToken::Subtle,
        "secondary-foreground" | "accent-foreground" | "sidebar-accent-foreground" => {
            ColorToken::Text
        }
        "muted-foreground" => ColorToken::TextSecondary,
        "destructive" => ColorToken::Danger,
        "border" | "input" | "sidebar-border" => ColorToken::Stroke,
        "ring" | "sidebar-ring" => ColorToken::Focus,
        "chart-1" => ColorToken::Chart1,
        "chart-2" => ColorToken::Chart2,
        "chart-3" => ColorToken::Chart3,
        "chart-4" => ColorToken::Chart4,
        "chart-5" => ColorToken::Chart5,
        _ => return None,
    })
}

/// 按当前亮/暗主题动态解析 shadcn/ui 语义工具类色彩（如 `bg-primary` / `text-muted-foreground` / `bg-chart-1` / `bg-sidebar`）。
fn resolve_shadcn_semantic_color_themed(name: &str, dark: bool) -> Option<Rgba> {
    let token = resolve_shadcn_semantic_token(name)?;
    let theme = if dark {
        crate::components::Theme::DARK
    } else {
        crate::components::Theme::LIGHT
    };
    Some(theme.color(token).into())
}

/// 解析 shadcn/ui 语义工具类色彩（默认按亮色基线；支持全部 32 个语义类）。
fn resolve_shadcn_semantic_color(name: &str) -> Option<Rgba> {
    resolve_shadcn_semantic_color_themed(name, false)
}

/// 将 `@custom-variant` 选择器条件映射到当前 [`StyleState`] 求值。
fn eval_custom_variant_expr(expr: &str, s: &StyleState) -> bool {
    let lower = expr.to_ascii_lowercase();
    if lower.contains("dark") {
        return s.dark;
    }
    if lower.contains(":hover") {
        return s.hovered && !s.disabled;
    }
    if lower.contains(":focus-visible") {
        return s.focus_visible;
    }
    if lower.contains(":focus") {
        return s.focused;
    }
    if lower.contains(":disabled") {
        return s.disabled;
    }
    if lower.contains(":checked") {
        return s.checked;
    }
    if lower.contains("rtl") {
        return s.rtl;
    }
    if lower.contains("reduced-motion") {
        return s.reduced_motion;
    }
    if let Some(start) = lower.find("[data-") {
        let rest = &lower[start + 6..];
        if let Some(end) = rest.find(']') {
            let attr = &rest[..end];
            return match attr.split_once('=') {
                Some((k, v)) => {
                    let clean_v = v.trim_matches(|c| c == '"' || c == '\'');
                    s.data_attrs.get(k.trim()).is_some_and(|val| val == clean_v)
                }
                None => s.data_attrs.contains_key(attr.trim()),
            };
        }
    }
    false
}

/// 解析 `@utility` 声明体中的常见 CSS 属性并直接写入 [`ResolvedUtilityStyle`]。
fn apply_custom_utility_body(
    body: &str,
    resolved: &mut ResolvedUtilityStyle,
    theme_vars: &BTreeMap<String, String>,
) {
    for decl in body.split(';') {
        let Some((raw_prop, raw_val)) = decl.split_once(':') else {
            continue;
        };
        let prop = raw_prop.trim().to_ascii_lowercase();
        let mut val = raw_val.trim().to_owned();
        if let Some(inner) = val
            .strip_prefix("var(")
            .and_then(|s| s.strip_suffix(')'))
            .map(str::trim)
            && let Some(resolved_var) = theme_vars.get(inner)
        {
            val = resolved_var.clone();
        }
        match prop.as_str() {
            "padding" => {
                if let Some(px) = parse_css_px_value(&val) {
                    resolved.padding = [Some(px); 4];
                }
            }
            "margin" => {
                if let Some(px) = parse_css_px_value(&val) {
                    resolved.margin = [Some(px); 4];
                }
            }
            "gap" => {
                if let Some(px) = parse_css_px_value(&val) {
                    resolved.gap = Some(px);
                }
            }
            "border-radius" => {
                if let Some(px) = parse_css_px_value(&val) {
                    resolved.radius = Some(px);
                }
            }
            "background" | "background-color" => {
                if let Some(c) = parse_color(&val) {
                    resolved.background = Some(Fill::Solid(c));
                }
            }
            "color" => {
                if let Some(c) = parse_color(&val) {
                    resolved.foreground = Some(c);
                }
            }
            "opacity" => {
                if let Ok(o) = val.parse::<f32>()
                    && o.is_finite()
                {
                    resolved.opacity = Some(o.clamp(0.0, 1.0));
                }
            }
            "font-size" => {
                if let Some(px) = parse_css_px_value(&val) {
                    resolved.font_size = Some(px);
                }
            }
            _ => {}
        }
    }
}

/// Tailwind 布局 / 排版工具类解析。
///
/// 覆盖 shadcn、Element Plus、Naive UI 观感所必需的骨架：`display`、flex 方向与对齐、
/// `overflow`、`grid-cols/rows-N`、跨列跨行、文字对齐/大小写/截断/行高/字距/装饰。
/// 与颜色、间距类不同，这些工具类直接映射到 Taffy 的 `Style` 字段，不经过视觉层。
fn compile_layout_utility(u: &str) -> Option<CompiledDecl> {
    use apex::layout::style::{AlignItems, AlignSelf, FlexDirection, FlexWrap, JustifyContent};

    // display
    match u {
        "flex" => return Some(CompiledDecl::Display(DisplayKind::Flex)),
        "grid" => return Some(CompiledDecl::Display(DisplayKind::Grid)),
        "block" => return Some(CompiledDecl::Display(DisplayKind::Block)),
        "inline" => return Some(CompiledDecl::Display(DisplayKind::Inline)),
        "inline-flex" => return Some(CompiledDecl::Display(DisplayKind::InlineFlex)),
        "inline-block" => return Some(CompiledDecl::Display(DisplayKind::InlineBlock)),
        "hidden" => return Some(CompiledDecl::Display(DisplayKind::Hidden)),
        _ => {}
    }

    // flex 方向与换行、grow/shrink 简写
    match u {
        "flex-row" => return Some(CompiledDecl::FlexDirection(FlexDirection::Row)),
        "flex-row-reverse" => {
            return Some(CompiledDecl::FlexDirection(FlexDirection::RowReverse));
        }
        "flex-col" => return Some(CompiledDecl::FlexDirection(FlexDirection::Column)),
        "flex-col-reverse" => {
            return Some(CompiledDecl::FlexDirection(FlexDirection::ColumnReverse));
        }
        "flex-wrap" => return Some(CompiledDecl::FlexWrap(FlexWrap::Wrap)),
        "flex-wrap-reverse" => return Some(CompiledDecl::FlexWrap(FlexWrap::WrapReverse)),
        "flex-nowrap" => return Some(CompiledDecl::FlexWrap(FlexWrap::NoWrap)),
        "grow" | "flex-grow" => return Some(CompiledDecl::FlexGrow(1.0)),
        "grow-0" | "flex-grow-0" => return Some(CompiledDecl::FlexGrow(0.0)),
        "shrink" | "flex-shrink" => return Some(CompiledDecl::FlexShrink(1.0)),
        "shrink-0" | "flex-shrink-0" => return Some(CompiledDecl::FlexShrink(0.0)),
        _ => {}
    }
    if let Some(v) = u.strip_prefix("grow-")
        && let Ok(n) = v.parse::<f32>()
    {
        return Some(CompiledDecl::FlexGrow(n.max(0.0)));
    }
    if let Some(v) = u.strip_prefix("shrink-")
        && let Ok(n) = v.parse::<f32>()
    {
        return Some(CompiledDecl::FlexShrink(n.max(0.0)));
    }

    // items-* / justify-* / self-*
    let items = match u {
        "items-start" => Some(AlignItems::START),
        "items-end" => Some(AlignItems::END),
        "items-center" => Some(AlignItems::CENTER),
        "items-baseline" => Some(AlignItems::BASELINE),
        "items-stretch" => Some(AlignItems::STRETCH),
        _ => None,
    };
    if let Some(align) = items {
        return Some(CompiledDecl::AlignItems(align));
    }
    let justify = match u {
        "justify-start" => Some(JustifyContent::START),
        "justify-end" => Some(JustifyContent::END),
        "justify-center" => Some(JustifyContent::CENTER),
        "justify-between" => Some(JustifyContent::SPACE_BETWEEN),
        "justify-around" => Some(JustifyContent::SPACE_AROUND),
        "justify-evenly" => Some(JustifyContent::SPACE_EVENLY),
        _ => None,
    };
    if let Some(justify) = justify {
        return Some(CompiledDecl::JustifyContent(justify));
    }
    let self_align = match u {
        "self-start" => Some(AlignSelf::START),
        "self-end" => Some(AlignSelf::END),
        "self-center" => Some(AlignSelf::CENTER),
        "self-baseline" => Some(AlignSelf::BASELINE),
        "self-stretch" => Some(AlignSelf::STRETCH),
        "self-auto" => Some(AlignSelf::NORMAL),
        _ => None,
    };
    if let Some(align) = self_align {
        return Some(CompiledDecl::AlignSelf(align));
    }

    // overflow
    let overflow = match u {
        "overflow-auto" => Some([Overflow::Scroll, Overflow::Scroll]),
        "overflow-hidden" => Some([Overflow::Hidden, Overflow::Hidden]),
        "overflow-clip" => Some([Overflow::Clip, Overflow::Clip]),
        "overflow-visible" => Some([Overflow::Visible, Overflow::Visible]),
        "overflow-x-auto" => Some([Overflow::Scroll, Overflow::Visible]),
        "overflow-x-hidden" => Some([Overflow::Hidden, Overflow::Visible]),
        "overflow-x-clip" => Some([Overflow::Clip, Overflow::Visible]),
        "overflow-y-auto" => Some([Overflow::Visible, Overflow::Scroll]),
        "overflow-y-hidden" => Some([Overflow::Hidden, Overflow::Hidden]),
        "overflow-y-clip" => Some([Overflow::Visible, Overflow::Clip]),
        _ => None,
    };
    if let Some(overflow) = overflow {
        return Some(CompiledDecl::Overflow(overflow));
    }

    // grid-cols-N / grid-rows-N / col-span-N / row-span-N
    if let Some(v) = u.strip_prefix("grid-cols-") {
        if let Ok(n) = v.parse::<u16>()
            && (1..=12).contains(&n)
        {
            return Some(CompiledDecl::GridColumns(n));
        }
        return None;
    }
    if let Some(v) = u.strip_prefix("grid-rows-") {
        if let Ok(n) = v.parse::<u16>()
            && (1..=12).contains(&n)
        {
            return Some(CompiledDecl::GridRows(n));
        }
        return None;
    }
    if let Some(v) = u.strip_prefix("col-span-") {
        return v.parse::<u16>().ok().map(CompiledDecl::ColumnSpan);
    }
    if let Some(v) = u.strip_prefix("row-span-") {
        return v.parse::<u16>().ok().map(CompiledDecl::RowSpan);
    }

    // 文本对齐
    let text_align = match u {
        "text-left" => Some(TextAlignKind::Left),
        "text-center" => Some(TextAlignKind::Center),
        "text-right" => Some(TextAlignKind::Right),
        "text-justify" => Some(TextAlignKind::Justify),
        _ => None,
    };
    if let Some(align) = text_align {
        return Some(CompiledDecl::TextAlign(align));
    }

    // 大小写
    let transform = match u {
        "uppercase" => Some(TextTransformKind::Uppercase),
        "lowercase" => Some(TextTransformKind::Lowercase),
        "capitalize" => Some(TextTransformKind::Capitalize),
        "normal-case" => Some(TextTransformKind::None),
        _ => None,
    };
    if let Some(transform) = transform {
        return Some(CompiledDecl::TextTransform(transform));
    }

    // 截断与行高/字距
    if u == "truncate" {
        return Some(CompiledDecl::Truncate);
    }
    if let Some(v) = u.strip_prefix("line-clamp-") {
        if v == "none" {
            return Some(CompiledDecl::LineClamp(0));
        }
        return v.parse::<u16>().ok().map(CompiledDecl::LineClamp);
    }
    if let Some(v) = u.strip_prefix("leading-") {
        return resolve_leading(v).map(CompiledDecl::Leading);
    }
    if let Some(v) = u.strip_prefix("tracking-") {
        return resolve_tracking(v).map(CompiledDecl::Tracking);
    }

    // 装饰与斜体
    let decoration = match u {
        "underline" => Some(DecorationKind::Underline),
        "line-through" => Some(DecorationKind::LineThrough),
        "no-underline" => Some(DecorationKind::NoUnderline),
        _ => None,
    };
    if let Some(decoration) = decoration {
        return Some(CompiledDecl::Decoration(decoration));
    }
    match u {
        "italic" => Some(CompiledDecl::Italic(true)),
        "not-italic" => Some(CompiledDecl::Italic(false)),
        _ => None,
    }
}

/// `scale-*` 的倍数：`0`、`50`、`75`、`90`、`95`、`100`、`105`、`110`、`125`、`150`
/// 或任意小数（`1.5`）。
fn parse_scale_factor(raw: &str) -> Option<f32> {
    if raw.is_empty() {
        return None;
    }
    let value: f32 = raw.parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    // Tailwind 用百分数书写（scale-125 = 1.25）；小于 10 的值视为已是倍数。
    Some(if value >= 10.0 { value / 100.0 } else { value })
}

/// `leading-*`：支持倍数（`tight`/`normal`/`relaxed` 等）与任意数值。
fn resolve_leading(v: &str) -> Option<f32> {
    match v {
        "none" => Some(1.0),
        "tight" => Some(1.25),
        "snug" => Some(1.375),
        "normal" | "" => Some(1.5),
        "relaxed" => Some(1.625),
        "loose" => Some(2.0),
        other => other.parse::<f32>().ok().filter(|n| *n > 0.0),
    }
}

/// `tracking-*`：Tailwind 的 em 单位换算为像素（按 16px 基准）。
fn resolve_tracking(v: &str) -> Option<f32> {
    match v {
        "tighter" => Some(-0.8),
        "tight" => Some(-0.4),
        "normal" | "" => Some(0.0),
        "wide" => Some(0.4),
        "wider" => Some(0.8),
        "widest" => Some(1.6),
        other => other.strip_suffix("px").and_then(|n| n.parse::<f32>().ok()),
    }
}

fn compile_text_utility(v: &str, alpha: Option<f32>) -> Option<CompiledDecl> {
    // 支持 `text-base/6`、`text-sm/none` 字号+行高组合（tw.token.typography）。
    if let Some((size_part, lh_part)) = v.split_once('/')
        && let Some(entry) = TypeScale::get(size_part)
    {
        let lh = TypeScale::leading(lh_part)
            .map(|mult| entry.size_px * mult)
            .or_else(|| lh_part.parse::<f32>().ok().map(|n| n * 4.0));
        return Some(CompiledDecl::FontSize(entry.size_px, lh));
    }
    if let Some(entry) = TypeScale::get(v) {
        return Some(CompiledDecl::FontSize(
            entry.size_px,
            Some(entry.line_height_px),
        ));
    }
    if let Some(px) = parse_arbitrary_px(v) {
        return Some(CompiledDecl::FontSize(px, None));
    }
    parse_utility_color(v, alpha).map(CompiledDecl::Foreground)
}

fn parse_arbitrary_px(raw: &str) -> Option<f32> {
    let inner = raw.strip_prefix('[')?.strip_suffix(']')?;
    let num = inner.strip_suffix("px").unwrap_or(inner);
    num.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn parse_utility_gradient(raw: &str) -> Option<Fill> {
    // shortcut: one legacy sRGB gradient, with optional angle and one percentage per stop;
    // add corner directions, layout lengths, hints and other color spaces with their first samples.
    let value = raw
        .strip_prefix("[linear-gradient(")?
        .strip_suffix(")]")?
        .replace('_', " ");
    let mut start = 0;
    let mut depth = 0_u32;
    let mut args = Vec::new();
    for (index, ch) in value.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                args.push(value[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    args.push(value[start..].trim());
    let angle = args.first().and_then(|angle| gradient_angle(angle));
    let mut stops = args[usize::from(angle.is_some())..]
        .iter()
        .map(|arg| {
            if let Some(color) = parse_color(arg) {
                return Some((None, color));
            }
            let (color, percent) = arg.rsplit_once(char::is_whitespace)?;
            let offset = percent.strip_suffix('%')?.parse::<f32>().ok()? / 100.0;
            offset
                .is_finite()
                .then_some((Some(offset), parse_color(color.trim_end())?))
        })
        .collect::<Option<Vec<_>>>()?;
    if stops.len() < 2 {
        return None;
    }
    let angle = angle.unwrap_or(180.0);
    let last = stops.len() - 1;
    let mut from = stops[0].0.unwrap_or(0.0);
    stops[0].0 = Some(from);
    stops[last].0.get_or_insert(1.0);
    let mut anchor = 0;
    for index in 1..=last {
        if let Some(to) = stops[index].0 {
            let to = to.max(from);
            let span = (index - anchor) as f32;
            for (step, stop) in stops[anchor + 1..index].iter_mut().enumerate() {
                let t = (step + 1) as f32 / span;
                stop.0 = Some(from + (to - from) * t);
            }
            stops[index].0 = Some(to);
            (anchor, from) = (index, to);
        }
    }
    if let [(Some(0.0), top), (Some(1.0), bottom)] = stops.as_slice()
        && (angle.abs() % 360.0) == 180.0
    {
        return Some(Fill::VerticalSrgb {
            top: *top,
            bottom: *bottom,
        });
    }
    LinearGradient::new(
        angle,
        stops
            .into_iter()
            .filter_map(|(offset, color)| Some((offset?, color))),
    )
    .map(Fill::LinearSrgb)
}

fn gradient_angle(raw: &str) -> Option<f32> {
    match raw {
        "to top" => return Some(0.0),
        "to right" => return Some(90.0),
        "to bottom" => return Some(180.0),
        "to left" => return Some(270.0),
        _ => {}
    }
    for (unit, factor) in [
        ("deg", 1.0),
        ("turn", 360.0),
        ("grad", 0.9),
        ("rad", 180.0 / std::f32::consts::PI),
    ] {
        if let Some(angle) = raw.strip_suffix(unit) {
            return Some(angle.parse::<f32>().ok()? * factor).filter(|a| a.is_finite());
        }
    }
    None
}

fn parse_hex_color(hex: &str) -> Option<Color> {
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    Some(Color::with_all(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}

fn parse_utility_color(raw: &str, alpha: Option<f32>) -> Option<Rgba> {
    if raw == "transparent" {
        return Some(Rgba::new(Color::from_oklch(0.0, 0.0, 0.0), 0));
    }
    let color = if let Some(hex) = raw.strip_prefix("[#").and_then(|s| s.strip_suffix(']')) {
        parse_hex_color(hex)?
    } else {
        resolve_tailwind_color(raw)?
    };
    let base = Rgba::from(color);
    Some(match alpha {
        Some(a) => base.with_alpha_fraction(a),
        None => base,
    })
}

fn parse_blend_mode(name: &str) -> Option<BlendMode> {
    match name {
        "normal" => Some(BlendMode::Normal),
        "multiply" => Some(BlendMode::Multiply),
        "screen" => Some(BlendMode::Screen),
        "overlay" => Some(BlendMode::Overlay),
        "darken" => Some(BlendMode::Darken),
        "lighten" => Some(BlendMode::Lighten),
        "color-dodge" => Some(BlendMode::ColorDodge),
        "color-burn" => Some(BlendMode::ColorBurn),
        "hard-light" => Some(BlendMode::HardLight),
        "soft-light" => Some(BlendMode::SoftLight),
        "difference" => Some(BlendMode::Difference),
        "exclusion" => Some(BlendMode::Exclusion),
        "hue" => Some(BlendMode::Hue),
        "saturation" => Some(BlendMode::Saturation),
        "color" => Some(BlendMode::Color),
        "luminosity" => Some(BlendMode::Luminosity),
        _ => None,
    }
}
