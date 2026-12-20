use std::collections::HashMap;

use apex::core::{Color, CursorStyle, NodeId, OklabColor, Point, Rgba};

use crate::components::{Role, Ui};

/// Backdrop intent, independent of the window system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    /// An opaque surface.
    Solid,
    /// A soft, opaque base layer.
    Mica,
    /// A tinted, translucent surface; the painted fallback does not blur.
    Acrylic,
    /// A dark scrim for modal content.
    Smoke,
}

/// How a backdrop is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialBackend {
    /// Standard scene quad, shared by both renderers.
    Scene,
}

/// Fidelity of the selected backdrop implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialFidelity {
    /// Only an opaque fill is applied.
    Solid,
    /// Scene-based approximation without compositor effects.
    PaintedMaterial,
}

/// Observable resolution of a backdrop request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, apex_macros::Getter)]
pub struct MaterialTreatment {
    requested: Material,
    effective: Material,
    backend: MaterialBackend,
    fidelity: MaterialFidelity,
}

impl Material {
    /// Resolves the treatment using the current renderer and accessibility policy.
    #[must_use]
    pub const fn resolve(self, reduced_transparency: bool) -> MaterialTreatment {
        let effective = if reduced_transparency {
            Self::Solid
        } else {
            self
        };
        MaterialTreatment {
            requested: self,
            effective,
            backend: MaterialBackend::Scene,
            fidelity: match effective {
                Self::Solid => MaterialFidelity::Solid,
                _ => MaterialFidelity::PaintedMaterial,
            },
        }
    }
}

impl MaterialTreatment {
    pub(crate) fn fill(self, theme: Theme) -> apex::scene::Fill {
        use apex::scene::Fill;
        let color = |token| theme.color(token).into();
        let translucent = |token, alpha| Rgba::new(theme.color(token), alpha);
        match self.effective {
            Material::Solid => Fill::Solid(color(ColorToken::Surface)),
            Material::Mica => Fill::Vertical {
                top: color(ColorToken::Mica),
                bottom: color(ColorToken::Canvas),
            },
            Material::Acrylic => Fill::Vertical {
                top: translucent(ColorToken::Acrylic, 245),
                bottom: translucent(ColorToken::Surface, 228),
            },
            Material::Smoke => Fill::Solid(Rgba::new(Color::rgb(0, 0, 0), 156)),
        }
    }
}

/// Semantic colors resolved against the nearest theme in the mounted tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum ColorToken {
    /// Window or grouping background.
    Canvas,
    /// Input surface.
    Surface,
    /// Ordinary text and input foreground.
    Text,
    /// Enabled action surface.
    Action,
    /// Action surface under the pointer.
    Hover,
    /// Action surface during a pointer press.
    Pressed,
    /// Foreground on an action surface.
    OnAction,
    /// Disabled control surface.
    Disabled,
    /// Disabled control foreground.
    OnDisabled,
    /// Focus and input-method decoration.
    Focus,
    /// Text selection background.
    Selection,
    /// Raised layer or card fill.
    Layer,
    /// Floating menu or dialog fill.
    Overlay,
    /// Subtle unselected control fill.
    Subtle,
    /// Hovered subtle control fill.
    SubtleHover,
    /// Pressed subtle control fill.
    SubtlePressed,
    /// Selected quiet control fill.
    Selected,
    /// Control and card border.
    Stroke,
    /// Separator between groups.
    Divider,
    /// Inner focus ring contrasting with the accent.
    FocusInner,
    /// Supporting text.
    TextSecondary,
    /// Low-emphasis readable text.
    TextTertiary,
    /// Error foreground.
    Danger,
    /// Warning foreground.
    Warning,
    /// Success foreground.
    Success,
    /// Informational foreground.
    Info,
    /// Foreground on quiet selected surfaces.
    OnSelected,
    /// Opaque backdrop tint.
    Mica,
    /// Popup backdrop tint.
    Acrylic,
    /// Neutral grey level 10.
    Grey10,
    /// Neutral grey level 20.
    Grey20,
    /// Neutral grey level 30.
    Grey30,
    /// Neutral grey level 40.
    Grey40,
    /// Neutral grey level 50.
    Grey50,
    /// Neutral grey level 60.
    Grey60,
    /// Neutral grey level 70.
    Grey70,
    /// Neutral grey level 80.
    Grey80,
    /// Neutral grey level 90.
    Grey90,
    /// Neutral grey level 100.
    Grey100,
    /// Neutral grey level 110.
    Grey110,
    /// Neutral grey level 120.
    Grey120,
    /// Neutral grey level 130.
    Grey130,
    /// Neutral grey level 140.
    Grey140,
    /// Neutral grey level 150.
    Grey150,
    /// Neutral grey level 160.
    Grey160,
    /// Neutral grey level 170.
    Grey170,
    /// Neutral grey level 180.
    Grey180,
    /// Neutral grey level 190.
    Grey190,
    /// Neutral grey level 200.
    Grey200,
    /// Primary data series ink for charts.
    Chart1,
    /// Secondary data series ink for charts.
    Chart2,
    /// Tertiary data series ink for charts.
    Chart3,
    /// Fourth data series ink for charts.
    Chart4,
    /// Fifth data series ink for charts.
    Chart5,
    /// Side navigation rail and inactive item surface.
    Sidebar,
    /// Text on inactive side navigation items.
    SidebarForeground,
    /// Background of the selected side navigation item.
    SidebarPrimary,
    /// Text on the selected side navigation item.
    SidebarPrimaryForeground,
    /// Hover surface of a side navigation item.
    SidebarAccent,
    /// Text on a hovered side navigation item.
    SidebarAccentForeground,
    /// Outline separating the side navigation rail from the content.
    SidebarBorder,
    /// Outer focus indicator for a side navigation item.
    SidebarRing,
    /// Default title ink paired with the card layer.
    CardForeground,
    /// Default title ink paired with the floating popover surface.
    PopoverForeground,
    /// Default ink for secondary controls.
    SecondaryForeground,
    /// Default ink over the Danger fill.
    DestructiveForeground,
}

impl ColorToken {
    pub(crate) const fn css_name_override(self) -> Option<&'static str> {
        match self {
            Self::Chart1 => Some("chart-1"),
            Self::Chart2 => Some("chart-2"),
            Self::Chart3 => Some("chart-3"),
            Self::Chart4 => Some("chart-4"),
            Self::Chart5 => Some("chart-5"),
            Self::SidebarForeground => Some("sidebar-foreground"),
            Self::SidebarPrimary => Some("sidebar-primary"),
            Self::SidebarPrimaryForeground => Some("sidebar-primary-foreground"),
            Self::SidebarAccent => Some("sidebar-accent"),
            Self::SidebarAccentForeground => Some("sidebar-accent-foreground"),
            Self::SidebarBorder => Some("sidebar-border"),
            Self::SidebarRing => Some("sidebar-ring"),
            Self::CardForeground => Some("card-foreground"),
            Self::PopoverForeground => Some("popover-foreground"),
            Self::SecondaryForeground => Some("secondary-foreground"),
            Self::DestructiveForeground => Some("destructive-foreground"),
            _ => None,
        }
    }

    /// All semantic tokens, in palette order, for inspection and snapshots.
    pub const ALL: [Self; Self::DestructiveForeground as usize + 1] = [
        Self::Canvas,
        Self::Surface,
        Self::Text,
        Self::Action,
        Self::Hover,
        Self::Pressed,
        Self::OnAction,
        Self::Disabled,
        Self::OnDisabled,
        Self::Focus,
        Self::Selection,
        Self::Layer,
        Self::Overlay,
        Self::Subtle,
        Self::SubtleHover,
        Self::SubtlePressed,
        Self::Selected,
        Self::Stroke,
        Self::Divider,
        Self::FocusInner,
        Self::TextSecondary,
        Self::TextTertiary,
        Self::Danger,
        Self::Warning,
        Self::Success,
        Self::Info,
        Self::OnSelected,
        Self::Mica,
        Self::Acrylic,
        Self::Grey10,
        Self::Grey20,
        Self::Grey30,
        Self::Grey40,
        Self::Grey50,
        Self::Grey60,
        Self::Grey70,
        Self::Grey80,
        Self::Grey90,
        Self::Grey100,
        Self::Grey110,
        Self::Grey120,
        Self::Grey130,
        Self::Grey140,
        Self::Grey150,
        Self::Grey160,
        Self::Grey170,
        Self::Grey180,
        Self::Grey190,
        Self::Grey200,
        Self::Chart1,
        Self::Chart2,
        Self::Chart3,
        Self::Chart4,
        Self::Chart5,
        Self::Sidebar,
        Self::SidebarForeground,
        Self::SidebarPrimary,
        Self::SidebarPrimaryForeground,
        Self::SidebarAccent,
        Self::SidebarAccentForeground,
        Self::SidebarBorder,
        Self::SidebarRing,
        Self::CardForeground,
        Self::PopoverForeground,
        Self::SecondaryForeground,
        Self::DestructiveForeground,
    ];
}

/// Typography, spacing, and corner-radius metrics carried alongside a [`Theme`] palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeMetrics {
    font_size_sm: f32,
    font_size_md: f32,
    font_size_lg: f32,
    spacing_sm: f32,
    spacing_md: f32,
    spacing_lg: f32,
    radius_sm: f32,
    radius_md: f32,
    radius_lg: f32,
    line_height: f32,
}

impl ThemeMetrics {
    /// Default desktop typography, spacing, and corner-radius metrics.
    pub const DEFAULT: Self = Self {
        font_size_sm: 13.0,
        font_size_md: 15.0,
        font_size_lg: 18.0,
        spacing_sm: 4.0,
        spacing_md: 8.0,
        spacing_lg: 16.0,
        radius_sm: 4.0,
        radius_md: 6.0,
        radius_lg: 10.0,
        line_height: 1.4,
    };

    /// Small text size in logical pixels.
    #[must_use]
    pub const fn font_size_sm(self) -> f32 {
        self.font_size_sm
    }

    /// Standard body text size in logical pixels.
    #[must_use]
    pub const fn font_size_md(self) -> f32 {
        self.font_size_md
    }

    /// Heading text size in logical pixels.
    #[must_use]
    pub const fn font_size_lg(self) -> f32 {
        self.font_size_lg
    }

    /// Small spacing unit in logical pixels.
    #[must_use]
    pub const fn spacing_sm(self) -> f32 {
        self.spacing_sm
    }

    /// Medium spacing unit in logical pixels.
    #[must_use]
    pub const fn spacing_md(self) -> f32 {
        self.spacing_md
    }

    /// Large spacing unit in logical pixels.
    #[must_use]
    pub const fn spacing_lg(self) -> f32 {
        self.spacing_lg
    }

    /// Small corner radius in logical pixels.
    #[must_use]
    pub const fn radius_sm(self) -> f32 {
        self.radius_sm
    }

    /// Medium corner radius in logical pixels.
    #[must_use]
    pub const fn radius_md(self) -> f32 {
        self.radius_md
    }

    /// Large corner radius in logical pixels.
    #[must_use]
    pub const fn radius_lg(self) -> f32 {
        self.radius_lg
    }

    /// Default relative line-height multiplier.
    #[must_use]
    pub const fn line_height(self) -> f32 {
        self.line_height
    }

    /// Returns a copy with an updated medium body font size.
    #[must_use]
    pub const fn with_font_size_md(mut self, size: f32) -> Self {
        self.font_size_md = size;
        self
    }

    /// Returns a copy with an updated medium corner radius.
    #[must_use]
    pub const fn with_radius_md(mut self, radius: f32) -> Self {
        self.radius_md = radius;
        self
    }

    /// Returns a copy with an updated medium spacing unit.
    #[must_use]
    pub const fn with_spacing_md(mut self, spacing: f32) -> Self {
        self.spacing_md = spacing;
        self
    }
}

impl Default for ThemeMetrics {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Eq for ThemeMetrics {}

/// Host operating-system appearance and accessibility preferences subscribed by [`Ui`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemPreferences {
    theme: Theme,
    reduced_motion: bool,
    reduced_transparency: bool,
}

impl SystemPreferences {
    /// Creates a system preferences snapshot.
    #[must_use]
    pub const fn new(theme: Theme, reduced_motion: bool, reduced_transparency: bool) -> Self {
        Self {
            theme,
            reduced_motion,
            reduced_transparency,
        }
    }

    /// Preferred OS theme (light/dark/custom).
    pub const fn theme(self) -> Theme {
        self.theme
    }

    /// Whether the OS requests reduced motion animations.
    #[must_use]
    pub const fn reduced_motion(self) -> bool {
        self.reduced_motion
    }

    /// Whether the OS requests reduced translucency/vibrancy effects.
    #[must_use]
    pub const fn reduced_transparency(self) -> bool {
        self.reduced_transparency
    }
}

impl Default for SystemPreferences {
    fn default() -> Self {
        Self::new(Theme::LIGHT, false, false)
    }
}

/// Inheritable color palette and typography/spacing metrics.
/// Changing it invalidates paint, not layout or component state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct Theme {
    colors: [Color; ColorToken::ALL.len()],
    metrics: ThemeMetrics,
}

impl Theme {
    /// Default light palette.
    pub const LIGHT: Self = Self {
        colors: [
            Color::rgb(235, 241, 248),
            Color::rgb(255, 255, 255),
            Color::rgb(28, 35, 47),
            Color::rgb(35, 88, 178),
            Color::rgb(28, 73, 155),
            Color::rgb(19, 52, 120),
            Color::rgb(255, 255, 255),
            Color::rgb(218, 225, 234),
            Color::rgb(75, 85, 100),
            Color::rgb(38, 104, 207),
            Color::rgb(176, 210, 247),
            Color::rgb(247, 248, 251),
            Color::rgb(255, 255, 255),
            Color::rgb(240, 243, 248),
            Color::rgb(226, 233, 243),
            Color::rgb(208, 218, 233),
            Color::rgb(214, 230, 254),
            Color::rgb(119, 134, 155),
            Color::rgb(204, 213, 225),
            Color::rgb(255, 255, 255),
            Color::rgb(71, 85, 105),
            Color::rgb(82, 97, 118),
            Color::rgb(170, 37, 26),
            Color::rgb(119, 84, 0),
            Color::rgb(23, 97, 60),
            Color::rgb(29, 80, 152),
            Color::rgb(28, 35, 47),
            Color::rgb(243, 242, 241),
            Color::rgb(252, 252, 252),
            Color::rgb(243, 243, 243),
            Color::rgb(231, 231, 231),
            Color::rgb(219, 219, 219),
            Color::rgb(207, 207, 207),
            Color::rgb(195, 195, 195),
            Color::rgb(183, 183, 183),
            Color::rgb(171, 171, 171),
            Color::rgb(159, 159, 159),
            Color::rgb(147, 147, 147),
            Color::rgb(135, 135, 135),
            Color::rgb(123, 123, 123),
            Color::rgb(111, 111, 111),
            Color::rgb(99, 99, 99),
            Color::rgb(87, 87, 87),
            Color::rgb(75, 75, 75),
            Color::rgb(63, 63, 63),
            Color::rgb(51, 51, 51),
            Color::rgb(39, 39, 39),
            Color::rgb(27, 27, 27),
            Color::rgb(15, 15, 15),
            Color::rgb(0, 103, 76),    // Chart1
            Color::rgb(49, 90, 188),   // Chart2
            Color::rgb(99, 51, 161),   // Chart3
            Color::rgb(154, 73, 0),    // Chart4
            Color::rgb(157, 44, 83),   // Chart5
            Color::rgb(241, 244, 249), // Sidebar
            Color::rgb(36, 47, 65),    // SidebarForeground
            Color::rgb(159, 191, 236), // SidebarPrimary
            Color::rgb(22, 34, 58),    // SidebarPrimaryForeground
            Color::rgb(212, 227, 247), // SidebarAccent
            Color::rgb(27, 51, 90),    // SidebarAccentForeground
            Color::rgb(84, 103, 131),  // SidebarBorder
            Color::rgb(35, 54, 102),   // SidebarRing
            Color::rgb(28, 35, 47),    // CardForeground
            Color::rgb(28, 35, 47),    // PopoverForeground
            Color::rgb(28, 35, 47),    // SecondaryForeground
            Color::rgb(255, 255, 255), // DestructiveForeground
        ],
        metrics: ThemeMetrics::DEFAULT,
    };

    /// Dark palette with paired text and surface colors.
    pub const DARK: Self = Self {
        colors: [
            Color::rgb(22, 26, 34),
            Color::rgb(34, 40, 51),
            Color::rgb(233, 238, 247),
            Color::rgb(130, 180, 252),
            Color::rgb(160, 199, 253),
            Color::rgb(107, 158, 232),
            Color::rgb(16, 25, 43),
            Color::rgb(55, 63, 77),
            Color::rgb(168, 179, 194),
            Color::rgb(177, 212, 255),
            Color::rgb(53, 86, 140),
            Color::rgb(47, 55, 69),
            Color::rgb(41, 50, 65),
            Color::rgb(37, 44, 56),
            Color::rgb(55, 66, 81),
            Color::rgb(67, 81, 101),
            Color::rgb(50, 76, 113),
            Color::rgb(117, 130, 154),
            Color::rgb(69, 83, 103),
            Color::rgb(16, 25, 43),
            Color::rgb(185, 198, 216),
            Color::rgb(164, 178, 198),
            Color::rgb(255, 170, 162),
            Color::rgb(255, 211, 114),
            Color::rgb(139, 227, 174),
            Color::rgb(147, 197, 253),
            Color::rgb(237, 243, 252),
            Color::rgb(32, 32, 32),
            Color::rgb(44, 44, 44),
            Color::rgb(243, 243, 243),
            Color::rgb(231, 231, 231),
            Color::rgb(219, 219, 219),
            Color::rgb(207, 207, 207),
            Color::rgb(195, 195, 195),
            Color::rgb(183, 183, 183),
            Color::rgb(171, 171, 171),
            Color::rgb(159, 159, 159),
            Color::rgb(147, 147, 147),
            Color::rgb(135, 135, 135),
            Color::rgb(123, 123, 123),
            Color::rgb(111, 111, 111),
            Color::rgb(99, 99, 99),
            Color::rgb(87, 87, 87),
            Color::rgb(75, 75, 75),
            Color::rgb(63, 63, 63),
            Color::rgb(51, 51, 51),
            Color::rgb(39, 39, 39),
            Color::rgb(27, 27, 27),
            Color::rgb(15, 15, 15),
            Color::rgb(135, 225, 172), // Chart1
            Color::rgb(152, 182, 255), // Chart2
            Color::rgb(209, 164, 232), // Chart3
            Color::rgb(245, 184, 121), // Chart4
            Color::rgb(255, 158, 185), // Chart5
            Color::rgb(24, 27, 36),    // Sidebar
            Color::rgb(224, 232, 246), // SidebarForeground
            Color::rgb(54, 87, 130),   // SidebarPrimary
            Color::rgb(243, 248, 255), // SidebarPrimaryForeground
            Color::rgb(41, 63, 96),    // SidebarAccent
            Color::rgb(241, 246, 255), // SidebarAccentForeground
            Color::rgb(165, 187, 215), // SidebarBorder
            Color::rgb(253, 221, 157), // SidebarRing
            Color::rgb(233, 238, 247), // CardForeground
            Color::rgb(233, 238, 247), // PopoverForeground
            Color::rgb(233, 238, 247), // SecondaryForeground
            Color::rgb(16, 25, 43),    // DestructiveForeground
        ],
        metrics: ThemeMetrics::DEFAULT,
    };

    /// Deterministic high-contrast accessibility palette meeting WCAG AA/AAA across every surface
    /// and ink token without reading host OS theme colors.
    pub const CONTRAST: Self = Self {
        colors: [
            Color::rgb(0, 0, 0),       // Canvas
            Color::rgb(10, 10, 14),    // Surface
            Color::rgb(255, 255, 255), // Text
            Color::rgb(26, 235, 255),  // Action (#1AEBFF)
            Color::rgb(102, 244, 255), // Hover
            Color::rgb(0, 198, 224),   // Pressed
            Color::rgb(0, 0, 0),       // OnAction
            Color::rgb(40, 40, 46),    // Disabled
            Color::rgb(210, 210, 218), // OnDisabled
            Color::rgb(255, 255, 0),   // Focus
            Color::rgb(26, 120, 160),  // Selection
            Color::rgb(16, 16, 22),    // Layer
            Color::rgb(22, 22, 30),    // Overlay
            Color::rgb(28, 28, 36),    // Subtle
            Color::rgb(46, 46, 58),    // SubtleHover
            Color::rgb(64, 64, 78),    // SubtlePressed
            Color::rgb(0, 95, 130),    // Selected
            Color::rgb(255, 255, 255), // Stroke
            Color::rgb(190, 190, 200), // Divider
            Color::rgb(0, 0, 0),       // FocusInner
            Color::rgb(235, 240, 250), // TextSecondary
            Color::rgb(212, 220, 234), // TextTertiary
            Color::rgb(255, 118, 118), // Danger
            Color::rgb(255, 226, 82),  // Warning
            Color::rgb(96, 255, 156),  // Success
            Color::rgb(122, 224, 255), // Info
            Color::rgb(255, 255, 255), // OnSelected
            Color::rgb(0, 0, 0),       // Mica
            Color::rgb(12, 12, 16),    // Acrylic
            Color::rgb(243, 243, 243),
            Color::rgb(231, 231, 231),
            Color::rgb(219, 219, 219),
            Color::rgb(207, 207, 207),
            Color::rgb(195, 195, 195),
            Color::rgb(183, 183, 183),
            Color::rgb(171, 171, 171),
            Color::rgb(159, 159, 159),
            Color::rgb(147, 147, 147),
            Color::rgb(135, 135, 135),
            Color::rgb(123, 123, 123),
            Color::rgb(111, 111, 111),
            Color::rgb(99, 99, 99),
            Color::rgb(87, 87, 87),
            Color::rgb(75, 75, 75),
            Color::rgb(63, 63, 63),
            Color::rgb(51, 51, 51),
            Color::rgb(39, 39, 39),
            Color::rgb(27, 27, 27),
            Color::rgb(15, 15, 15),
            Color::rgb(128, 255, 189), // Chart1
            Color::rgb(168, 197, 255), // Chart2
            Color::rgb(224, 184, 255), // Chart3
            Color::rgb(255, 209, 141), // Chart4
            Color::rgb(255, 187, 210), // Chart5
            Color::rgb(8, 9, 13),      // Sidebar
            Color::rgb(255, 252, 226), // SidebarForeground
            Color::rgb(0, 62, 94),     // SidebarPrimary
            Color::rgb(246, 254, 255), // SidebarPrimaryForeground
            Color::rgb(25, 54, 79),    // SidebarAccent
            Color::rgb(236, 255, 218), // SidebarAccentForeground
            Color::rgb(255, 244, 138), // SidebarBorder
            Color::rgb(196, 255, 128), // SidebarRing
            Color::rgb(255, 255, 255), // CardForeground
            Color::rgb(255, 255, 255), // PopoverForeground
            Color::rgb(255, 255, 255), // SecondaryForeground
            Color::rgb(0, 0, 0),       // DestructiveForeground
        ],
        metrics: ThemeMetrics::DEFAULT,
    };

    /// Element Plus light surfaces and blue controls with accessible action shades.
    pub const ELEMENT_PLUS_LIGHT: Self = Self::LIGHT
        .with(ColorToken::Canvas, Color::rgb(245, 247, 250))
        .with(ColorToken::Layer, Color::rgb(255, 255, 255))
        .with(ColorToken::Text, Color::rgb(36, 36, 36))
        .with(ColorToken::TextSecondary, Color::rgb(96, 98, 102))
        .with(ColorToken::TextTertiary, Color::rgb(109, 112, 119))
        // Action is also link ink; the brand blue is too light against Canvas.
        .with(ColorToken::Action, Color::rgb(23, 107, 180))
        .with(ColorToken::Hover, Color::rgb(20, 91, 154))
        .with(ColorToken::Pressed, Color::rgb(16, 77, 132))
        .with(ColorToken::Disabled, Color::rgb(235, 237, 240))
        .with(ColorToken::OnDisabled, Color::rgb(96, 98, 102))
        .with(ColorToken::Focus, Color::rgb(23, 107, 180))
        .with(ColorToken::Selection, Color::rgb(198, 226, 255))
        .with(ColorToken::Subtle, Color::rgb(245, 247, 250))
        .with(ColorToken::SubtleHover, Color::rgb(236, 245, 255))
        .with(ColorToken::SubtlePressed, Color::rgb(217, 236, 255))
        .with(ColorToken::Selected, Color::rgb(217, 236, 255))
        .with(ColorToken::OnSelected, Color::rgb(16, 77, 132))
        .with(ColorToken::Stroke, Color::rgb(132, 139, 151))
        .with(ColorToken::Divider, Color::rgb(220, 223, 230))
        .with(ColorToken::Mica, Color::rgb(240, 244, 249))
        .with(ColorToken::Sidebar, Color::rgb(245, 247, 250))
        .with(ColorToken::SidebarForeground, Color::rgb(36, 36, 36))
        .with(ColorToken::SidebarPrimary, Color::rgb(217, 236, 255))
        .with(ColorToken::SidebarPrimaryForeground, Color::rgb(16, 77, 132))
        .with(ColorToken::SidebarAccent, Color::rgb(236, 245, 255))
        .with(ColorToken::SidebarAccentForeground, Color::rgb(36, 36, 36))
        .with(ColorToken::SidebarBorder, Color::rgb(96, 98, 102))
        .with(ColorToken::SidebarRing, Color::rgb(16, 77, 132))
        .with(ColorToken::CardForeground, Color::rgb(36, 36, 36))
        .with(ColorToken::PopoverForeground, Color::rgb(36, 36, 36))
        .with(ColorToken::SecondaryForeground, Color::rgb(36, 36, 36))
        .with_metrics(ThemeMetrics {
            font_size_sm: 12.0,
            font_size_md: 14.0,
            font_size_lg: 18.0,
            radius_sm: 2.0,
            radius_md: 4.0,
            radius_lg: 8.0,
            ..ThemeMetrics::DEFAULT
        });

    /// Naive UI light surfaces and green controls with accessible action shades.
    pub const NAIVE_UI_LIGHT: Self = Self::LIGHT
        .with(ColorToken::Canvas, Color::rgb(248, 248, 250))
        .with(ColorToken::Layer, Color::rgb(255, 255, 255))
        .with(ColorToken::Text, Color::rgb(36, 36, 36))
        .with(ColorToken::TextSecondary, Color::rgb(96, 98, 102))
        .with(ColorToken::TextTertiary, Color::rgb(109, 109, 112))
        // Action must remain readable against light surfaces as well as under white text.
        .with(ColorToken::Action, Color::rgb(8, 122, 68))
        .with(ColorToken::Hover, Color::rgb(8, 107, 60))
        .with(ColorToken::Pressed, Color::rgb(6, 87, 47))
        .with(ColorToken::Disabled, Color::rgb(237, 237, 240))
        .with(ColorToken::OnDisabled, Color::rgb(96, 98, 102))
        .with(ColorToken::Focus, Color::rgb(8, 122, 68))
        .with(ColorToken::Selection, Color::rgb(183, 229, 206))
        .with(ColorToken::Subtle, Color::rgb(244, 245, 246))
        .with(ColorToken::SubtleHover, Color::rgb(233, 245, 239))
        .with(ColorToken::SubtlePressed, Color::rgb(213, 236, 225))
        .with(ColorToken::Selected, Color::rgb(213, 236, 225))
        .with(ColorToken::OnSelected, Color::rgb(6, 87, 47))
        .with(ColorToken::Stroke, Color::rgb(131, 139, 136))
        .with(ColorToken::Divider, Color::rgb(229, 231, 233))
        .with(ColorToken::Mica, Color::rgb(241, 244, 242))
        .with(ColorToken::Sidebar, Color::rgb(248, 248, 250))
        .with(ColorToken::SidebarForeground, Color::rgb(36, 36, 36))
        .with(ColorToken::SidebarPrimary, Color::rgb(213, 236, 225))
        .with(ColorToken::SidebarPrimaryForeground, Color::rgb(6, 87, 47))
        .with(ColorToken::SidebarAccent, Color::rgb(233, 245, 239))
        .with(ColorToken::SidebarAccentForeground, Color::rgb(36, 36, 36))
        .with(ColorToken::SidebarBorder, Color::rgb(96, 98, 102))
        .with(ColorToken::SidebarRing, Color::rgb(6, 87, 47))
        .with(ColorToken::CardForeground, Color::rgb(36, 36, 36))
        .with(ColorToken::PopoverForeground, Color::rgb(36, 36, 36))
        .with(ColorToken::SecondaryForeground, Color::rgb(36, 36, 36))
        .with_metrics(ThemeMetrics {
            font_size_sm: 12.0,
            font_size_md: 14.0,
            font_size_lg: 16.0,
            radius_sm: 2.0,
            radius_md: 3.0,
            radius_lg: 6.0,
            line_height: 1.6,
            ..ThemeMetrics::DEFAULT
        });

    /// Perceptually interpolates every color token from `self` toward `target` in OKLab space.
    pub fn lerp_oklab(self, target: Self, t: f64) -> Self {
        let factor = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if factor <= 0.0 {
            return self;
        }
        if factor >= 1.0 {
            return target;
        }
        let mut colors = self.colors;
        for (slot, (&a, &b)) in colors
            .iter_mut()
            .zip(self.colors.iter().zip(target.colors.iter()))
        {
            *slot = OklabColor::from_color(a)
                .lerp(OklabColor::from_color(b), factor)
                .to_color();
        }
        Self {
            colors,
            metrics: if factor < 0.5 {
                self.metrics
            } else {
                target.metrics
            },
        }
    }

    /// Derives a WCAG-AA-compliant theme from arbitrary external colors by lifting every foreground
    /// token to at least 4.5:1 contrast against the resolved surface colors.
    pub fn from_external(canvas: Color, surface: Color, text: Color, accent: Color) -> Self {
        let dark = canvas.relative_luminance() < 0.179;
        let base = if dark { Self::DARK } else { Self::LIGHT };
        let lifted_text = text.lift_contrast(surface, 4.5);
        let lifted_secondary = OklabColor::from_color(lifted_text)
            .lerp(OklabColor::from_color(surface), 0.18)
            .to_color()
            .lift_contrast(surface, 4.5);
        let lifted_accent = accent.lift_contrast(surface, 4.5);
        let derived = lifted_accent.derive_interactive_palette(dark);
        base.with(ColorToken::Canvas, canvas)
            .with(ColorToken::Surface, surface)
            .with(ColorToken::Text, lifted_text)
            .with(ColorToken::TextSecondary, lifted_secondary)
            .with(ColorToken::Action, *derived.base())
            .with(ColorToken::Hover, *derived.hover())
            .with(ColorToken::Pressed, *derived.pressed())
            .with(ColorToken::OnAction, *derived.on_accent())
            .with(ColorToken::Selected, *derived.subtle())
            .with(ColorToken::Focus, lifted_accent)
    }

    /// Derives interactive accent state tokens (`Action`, `Hover`, `Pressed`, `OnAction`, `Selected`)
    /// automatically from a single `seed` accent color.
    pub fn from_seed_accent(base: Self, seed: Color, dark: bool) -> Self {
        let palette = seed.derive_interactive_palette(dark);
        base.with(ColorToken::Action, *palette.base())
            .with(ColorToken::Hover, *palette.hover())
            .with(ColorToken::Pressed, *palette.pressed())
            .with(ColorToken::OnAction, *palette.on_accent())
            .with(ColorToken::Selected, *palette.subtle())
            .with(ColorToken::Focus, *palette.base())
    }

    /// Returns a palette with one color replaced.
    pub const fn with(mut self, token: ColorToken, color: Color) -> Self {
        self.colors[token as usize] = color;
        self
    }

    /// Resolves a token to its opaque sRGB color.
    #[must_use]
    pub const fn color(self, token: ColorToken) -> Color {
        self.colors[token as usize]
    }

    /// 返回覆写单个语义色彩 token 后的新主题副本。
    pub const fn with_color(mut self, token: ColorToken, color: Color) -> Self {
        self.colors[token as usize] = color;
        self
    }
}

/// Four-tier theme token override resolver enforcing strict precedence:
/// `default < provider_common < provider_component < local`.
#[derive(Debug, Clone)]
pub struct ThemePriorityResolver {
    base: Theme,
    provider_common: HashMap<usize, Color>,
    provider_component: HashMap<(String, usize), Color>,
    local: HashMap<(String, usize), Color>,
}

impl ThemePriorityResolver {
    /// Creates a precedence resolver backed by `base` theme defaults.
    #[must_use]
    pub fn new(base: Theme) -> Self {
        Self {
            base,
            provider_common: HashMap::new(),
            provider_component: HashMap::new(),
            local: HashMap::new(),
        }
    }

    /// Sets a global provider-level common override (`provider_common`).
    pub fn set_provider_common(&mut self, token: ColorToken, color: Color) {
        self.provider_common.insert(token as usize, color);
    }

    /// Sets a provider-level per-component override (`provider_component`).
    pub fn set_provider_component(
        &mut self,
        component: impl Into<String>,
        token: ColorToken,
        color: Color,
    ) {
        self.provider_component
            .insert((component.into(), token as usize), color);
    }

    /// Sets a local instance-level override (`local`, highest precedence).
    pub fn set_local(&mut self, component: impl Into<String>, token: ColorToken, color: Color) {
        self.local.insert((component.into(), token as usize), color);
    }

    /// Resolves `token` for `component` across all four priority tiers.
    #[must_use]
    pub fn resolve(&self, component: &str, token: ColorToken) -> Color {
        let key = (component.to_string(), token as usize);
        if let Some(&c) = self.local.get(&key) {
            return c;
        }
        if let Some(&c) = self.provider_component.get(&key) {
            return c;
        }
        if let Some(&c) = self.provider_common.get(&(token as usize)) {
            return c;
        }
        self.base.color(token)
    }
}

impl Theme {
    /// Returns the typography, spacing, and corner-radius metrics for this theme.
    #[must_use]
    pub const fn metrics(self) -> ThemeMetrics {
        self.metrics
    }

    /// Returns a copy of this theme using updated [`ThemeMetrics`].
    pub const fn with_metrics(mut self, metrics: ThemeMetrics) -> Self {
        self.metrics = metrics;
        self
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::LIGHT
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ColorSource {
    Literal(Rgba),
    Token(ColorToken),
}

impl ColorSource {
    pub(crate) fn resolve(self, theme: Theme) -> Rgba {
        match self {
            Self::Literal(color) => color,
            Self::Token(token) => theme.color(token).into(),
        }
    }
}

#[derive(Default)]
pub(crate) struct PointerStyle {
    pub(crate) position: Option<Point>,
    cursor: CursorStyle,
    pub(crate) capture: Option<NodeId>,
    pub(crate) hovered: Option<NodeId>,
    pub(crate) pressed: Option<NodeId>,
}

impl Ui {
    /// Changes the fallback palette for nodes without a subtree theme. Does not rerun builders.
    pub fn set_theme(&mut self, theme: Theme) {
        if self.theme != theme {
            self.theme = theme;
            self.preferences = SystemPreferences::new(
                theme,
                self.preferences.reduced_motion(),
                self.preferences.reduced_transparency(),
            );
            self.invalidate_theme(self.root);
        }
    }

    /// 以渐变方式切换主题，而不是瞬间换色。
    ///
    /// 返回的 [`crate::components::ThemeTransition`] 由调用方持有并逐帧 `sample`：每次采样得到的中间主题
    /// 通过 [`Self::set_theme`] 应用即可。Apex 不在这里自行驱动帧，因为帧调度属于
    /// 运行时层（`apex-runtime` 的 `FramePacer`），组件层不应假设存在事件循环。
    ///
    /// 减少动态效果偏好开启时，时长归零——颜色立即切换，与 `MotionPolicy::Disabled` 一致。
    #[must_use]
    pub fn begin_theme_transition(
        &self,
        target: Theme,
        now: std::time::Instant,
    ) -> crate::components::ThemeTransition {
        let duration = if self.preferences.reduced_motion() {
            std::time::Duration::ZERO
        } else {
            std::time::Duration::from_millis(200)
        };
        let mut transition =
            crate::components::ThemeTransition::new(self.theme, target).with_duration(duration);
        transition.start(now);
        transition
    }

    /// Applies updated host system preferences (theme, reduced motion, reduced transparency)
    /// without re-running component builders. Returns whether anything changed.
    pub fn apply_system_preferences(&mut self, preferences: SystemPreferences) -> bool {
        if self.preferences == preferences && self.theme == preferences.theme() {
            return false;
        }
        let theme_changed = self.theme != preferences.theme();
        let transparency_changed =
            self.preferences.reduced_transparency() != preferences.reduced_transparency();
        if self.preferences.reduced_motion() != preferences.reduced_motion() {
            self.paint_dirty.extend(self.shimmers.iter().copied());
            self.shimmer_times = None;
        }
        self.preferences = preferences;
        if transparency_changed {
            self.paint_dirty.extend(
                self.nodes
                    .iter()
                    .filter_map(|(id, node)| node.paint.material.is_some().then_some(*id)),
            );
        }
        if theme_changed {
            self.theme = preferences.theme();
            self.invalidate_theme(self.root);
        }
        #[cfg(feature = "logging")]
        apex::log::info!(
            target: "apex.components",
            reduced_motion = preferences.reduced_motion(),
            reduced_transparency = preferences.reduced_transparency(),
            "applied host system preferences"
        );
        true
    }

    /// Returns the most recently applied host [`SystemPreferences`].
    #[must_use]
    pub const fn system_preferences(&self) -> SystemPreferences {
        self.preferences
    }

    /// Tracks the pointer and the original target of a held press. Returns whether a
    /// hover or pressed target changed. Browser buttons stay pressed during drag-out;
    /// standard controls show a pressed surface only while the pointer is over them.
    pub fn pointer_style(&mut self, position: Option<Point>, capture: Option<NodeId>) -> bool {
        self.pointer.position = position;
        self.pointer.capture = capture;
        self.refresh_pointer_style()
    }

    /// Returns the resolved mouse cursor after input or a layout sync.
    #[must_use]
    pub const fn cursor_style(&self) -> CursorStyle {
        self.pointer.cursor
    }

    pub(crate) fn refresh_pointer_style(&mut self) -> bool {
        let hit = self.pointer.position.and_then(|point| self.hit_test(point));
        self.pointer.cursor = self.cursor_for_hit(hit);
        let hovered = hit.filter(|id| {
            self.nodes.get(id).is_some_and(|node| {
                !node.disabled
                    && (node.role == Role::Button
                        || node.classes.is_some()
                        || self
                            .tree_item(*id)
                            .is_some_and(|(_, expanded)| expanded.is_some()))
            })
        });
        let pressed = self.pointer.capture.filter(|&id| {
            hovered == Some(id)
                || self
                    .nodes
                    .get(&id)
                    .is_some_and(|node| node.browser_button_keys && !node.disabled)
        });
        if (self.pointer.hovered, self.pointer.pressed) == (hovered, pressed) {
            return false;
        }
        self.paint_dirty.extend(
            [self.pointer.hovered, hovered]
                .into_iter()
                .flatten()
                .filter(|id| self.nodes.contains_key(id)),
        );
        if self.pointer.pressed != pressed {
            for id in [self.pointer.pressed, pressed].into_iter().flatten() {
                self.invalidate_press(id);
            }
            self.pointer.pressed = pressed;
        }
        self.pointer.hovered = hovered;
        true
    }

    pub(crate) fn invalidate_press(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.get(&id) {
            self.paint_dirty.insert(id);
            if node.browser_button_keys && node.paint.press_travel != [0.0; 2] {
                self.transform_dirty.insert(id);
            }
        }
    }

    pub(crate) fn is_pressed(&self, id: NodeId) -> bool {
        self.pointer.pressed == Some(id) || self.keyboard_pressed == Some(id)
    }

    fn cursor_for_hit(&self, mut hit: Option<NodeId>) -> CursorStyle {
        while let Some(node) = hit.and_then(|id| self.nodes.get(&id)) {
            if let Some(cursor) = node.cursor {
                return cursor;
            }
            hit = node.parent;
        }
        CursorStyle::Default
    }

    pub(crate) fn invalidate_theme(&mut self, root: NodeId) {
        let inherited = self
            .nodes
            .get(&root)
            .and_then(|node| node.parent)
            .and_then(|parent| self.nodes.get(&parent))
            .map_or(self.theme, |parent| parent.resolved_theme);
        let mut pending = vec![(root, inherited)];
        while let Some((id, inherited)) = pending.pop() {
            let Some(node) = self.nodes.get_mut(&id) else {
                continue;
            };
            if id != root && node.theme.is_some() {
                continue;
            }
            let effective = node.theme.unwrap_or(inherited);
            node.resolved_theme = effective;
            let dirty = node.label.is_some()
                || node.paint.background.is_some()
                || node.paint.material.is_some()
                || node.editor_line.is_some();
            let children = node.children.clone();
            if dirty {
                self.paint_dirty.insert(id);
            }
            pending.extend(children.into_iter().map(|child| (child, effective)));
        }
    }

    pub(crate) fn theme_for(&self, id: NodeId) -> Theme {
        self.nodes
            .get(&id)
            .map_or(self.theme, |node| node.resolved_theme)
    }
}

impl Theme {
    /// 导入 shadcn 主题 JSON 并返回已校验的 [`crate::components::theme_import::ImportedTheme`]（#89 主链路接线）。
    ///
    /// # Errors
    /// JSON 格式或色彩令牌非法时返回 [`crate::components::theme_import::ThemeImportError`]。
    pub fn import_shadcn_json(
        json: &str,
    ) -> Result<
        crate::components::theme_import::ImportedTheme,
        crate::components::theme_import::ThemeImportError,
    > {
        crate::components::theme_import::import_shadcn_theme(json)
    }

    /// 对主题编辑文档执行 WCAG 对比度审计（将 `theme_editor` 接入主链路，#89）。
    #[must_use]
    pub fn audit_document(
        doc: &crate::components::theme_editor::ThemeDocument,
    ) -> Vec<crate::components::theme_editor::ContrastIssue> {
        doc.validate_contrast()
    }

    /// 创建从当前主题平滑过渡到 `target` 的动画状态机（将 `theme_transition` 接入主链路，#89）。
    #[must_use]
    pub fn transition_to(
        self,
        target: Self,
        duration: std::time::Duration,
    ) -> crate::components::theme_transition::ThemeTransition {
        crate::components::theme_transition::ThemeTransition::new(self, target)
            .with_duration(duration)
    }
}
