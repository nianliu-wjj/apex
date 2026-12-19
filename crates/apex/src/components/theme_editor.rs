//! V6 Theme Editor & Token Exporter (`GAP-ANALYSIS-V2 §10.9`):
//! [`ThemeDocument`] derives complete light/dark/high-contrast semantic palettes from a single
//! seed [`Color`] in perceptual OKLab/OKLCH space, validates WCAG 2.1 contrast ratios across all
//! foreground/background token pairs, and exports identical CSS custom properties, Rust `const`
//! definitions, and lossless JSON theme documents.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use apex::core::Color;

use crate::components::{ColorToken, Theme};

/// Reported contrast failure returned by [`ThemeDocument::validate_contrast`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastIssue {
    foreground: ColorToken,
    background: ColorToken,
    ratio: f64,
    required: f64,
}

impl ContrastIssue {
    /// Foreground color token failing contrast.
    #[must_use]
    pub const fn foreground(self) -> ColorToken {
        self.foreground
    }

    /// Background color token paired against `foreground`.
    #[must_use]
    pub const fn background(self) -> ColorToken {
        self.background
    }

    /// Measured WCAG 2.1 contrast ratio (`1.0..=21.0`).
    #[must_use]
    pub const fn ratio(self) -> f64 {
        self.ratio
    }

    /// Required minimum contrast threshold (e.g. `4.5` for AA, `7.0` for high-contrast AAA).
    #[must_use]
    pub const fn required(self) -> f64 {
        self.required
    }
}

/// Primitive authoring knobs edited inside the theme editor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrimitiveTokens {
    seed: Color,
    dark: bool,
    high_contrast: bool,
    radius_scale: f32,
    spacing_unit: f32,
}

impl PrimitiveTokens {
    /// Creates primitive theme editor knobs from a brand seed color and polarity flags.
    #[must_use]
    pub fn new(seed: Color, dark: bool, high_contrast: bool) -> Self {
        Self {
            seed,
            dark,
            high_contrast,
            radius_scale: 1.0,
            spacing_unit: 8.0,
        }
    }

    /// Brand seed color driving OKLab/OKLCH state derivation.
    #[must_use]
    pub const fn seed(self) -> Color {
        self.seed
    }

    /// Whether dark surface polarity is active.
    #[must_use]
    pub const fn is_dark(self) -> bool {
        self.dark
    }

    /// Whether high-contrast accessibility mode is active.
    #[must_use]
    pub const fn is_high_contrast(self) -> bool {
        self.high_contrast
    }

    /// Corner radius scale multiplier (`0.0..=2.0`).
    #[must_use]
    pub const fn radius_scale(self) -> f32 {
        self.radius_scale
    }

    /// Base 4px/8px grid spacing unit in logical pixels.
    #[must_use]
    pub const fn spacing_unit(self) -> f32 {
        self.spacing_unit
    }
}

/// Editable, serializable theme document supporting OKLab/OKLCH seed derivation, semantic token
/// overrides, WCAG 2.1 contrast auditing, and single-source CSS / Rust / JSON export.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeDocument {
    name: String,
    primitives: PrimitiveTokens,
    semantic_overrides: BTreeMap<ColorToken, Color>,
}

impl ThemeDocument {
    /// Derives a complete light or dark [`ThemeDocument`] from a single brand `seed` color using
    /// perceptual OKLab/OKLCH derivation with automatic WCAG contrast lifting on action/focus pairs.
    #[must_use]
    pub fn derive_from_seed(name: impl Into<String>, seed: Color, dark: bool) -> Self {
        let base_theme = if dark { Theme::DARK } else { Theme::LIGHT };
        let surface = base_theme.color(ColorToken::Surface);
        let derived = seed.derive_interactive_palette(dark);

        let action = derived.base().lift_contrast(surface, 3.0);
        let on_action = derived.on_accent().lift_contrast(action, 4.5);
        let hover = derived.hover().lift_contrast(on_action, 4.5);
        let pressed = derived.pressed().lift_contrast(on_action, 4.5);
        let focus = derived.base().lift_contrast(surface, 3.0);
        let subtle = *derived.subtle();
        let on_selected = base_theme
            .color(ColorToken::OnSelected)
            .lift_contrast(subtle, 4.5);

        let mut semantic_overrides = BTreeMap::new();
        semantic_overrides.insert(ColorToken::Action, action);
        semantic_overrides.insert(ColorToken::Hover, hover);
        semantic_overrides.insert(ColorToken::Pressed, pressed);
        semantic_overrides.insert(ColorToken::OnAction, on_action);
        semantic_overrides.insert(ColorToken::Focus, focus);
        semantic_overrides.insert(ColorToken::Selected, subtle);
        semantic_overrides.insert(ColorToken::OnSelected, on_selected);

        Self {
            name: name.into(),
            primitives: PrimitiveTokens::new(seed, dark, false),
            semantic_overrides,
        }
    }

    /// Derives a high-contrast accessible theme document anchored on [`Theme::CONTRAST`] where all
    /// audited pairs satisfy strict WCAG contrast guarantees (`0` contrast issues).
    #[must_use]
    pub fn derive_high_contrast(name: impl Into<String>, seed: Color) -> Self {
        let base = Theme::CONTRAST;
        let surface = base.color(ColorToken::Surface);
        let action = seed.lift_contrast(surface, 7.0);
        let on_action = base.color(ColorToken::OnAction).lift_contrast(action, 7.0);
        let mut semantic_overrides = BTreeMap::new();
        semantic_overrides.insert(ColorToken::Action, action);
        semantic_overrides.insert(ColorToken::OnAction, on_action);
        Self {
            name: name.into(),
            primitives: PrimitiveTokens::new(seed, true, true),
            semantic_overrides,
        }
    }

    /// Theme document display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Primitive seed & polarity configuration.
    #[must_use]
    pub const fn primitives(&self) -> PrimitiveTokens {
        self.primitives
    }

    /// Explicitly overridden semantic color tokens.
    #[must_use]
    pub const fn semantic_overrides(&self) -> &BTreeMap<ColorToken, Color> {
        &self.semantic_overrides
    }

    /// Inserts or replaces an explicit semantic color token override.
    pub fn set_override(&mut self, token: ColorToken, color: Color) {
        self.semantic_overrides.insert(token, color);
    }

    /// Removes an explicit semantic token override, falling back to the base theme palette.
    pub fn remove_override(&mut self, token: ColorToken) -> Option<Color> {
        self.semantic_overrides.remove(&token)
    }

    /// Materializes a runtime [`Theme`] applying all derived and custom overrides onto the base theme.
    pub fn resolve_theme(&self) -> Theme {
        let mut theme = if self.primitives.high_contrast {
            Theme::CONTRAST
        } else if self.primitives.dark {
            Theme::DARK
        } else {
            Theme::LIGHT
        };
        for (&token, &color) in &self.semantic_overrides {
            theme = theme.with(token, color);
        }
        theme
    }

    /// Audits critical foreground/background pairs against WCAG 2.1 thresholds (`>= 4.5:1` for AA
    /// normal text, `>= 7.0:1` for high-contrast themes). Returns an empty list on full compliance.
    #[must_use]
    pub fn validate_contrast(&self) -> Vec<ContrastIssue> {
        let theme = self.resolve_theme();
        let min_normal = if self.primitives.high_contrast {
            7.0
        } else {
            4.5
        };
        let pairs = [
            (ColorToken::CardForeground, ColorToken::Layer, min_normal),
            (
                ColorToken::PopoverForeground,
                ColorToken::Overlay,
                min_normal,
            ),
            (
                ColorToken::SecondaryForeground,
                ColorToken::Subtle,
                min_normal,
            ),
            (
                ColorToken::SecondaryForeground,
                ColorToken::SubtleHover,
                min_normal,
            ),
            (
                ColorToken::SecondaryForeground,
                ColorToken::SubtlePressed,
                min_normal,
            ),
            (ColorToken::SidebarBorder, ColorToken::Sidebar, min_normal),
            (ColorToken::SidebarBorder, ColorToken::Canvas, min_normal),
            (ColorToken::Text, ColorToken::Canvas, min_normal),
            (ColorToken::Text, ColorToken::Surface, min_normal),
            (
                ColorToken::SidebarForeground,
                ColorToken::Sidebar,
                min_normal,
            ),
            (
                ColorToken::SidebarAccentForeground,
                ColorToken::SidebarAccent,
                min_normal,
            ),
            (
                ColorToken::SidebarForeground,
                ColorToken::SubtlePressed,
                min_normal,
            ),
            (ColorToken::TextSecondary, ColorToken::Surface, 4.5),
            (ColorToken::OnAction, ColorToken::Action, min_normal),
            (ColorToken::OnSelected, ColorToken::Selected, 4.5),
            (
                ColorToken::SidebarPrimaryForeground,
                ColorToken::SidebarPrimary,
                min_normal,
            ),
            (
                ColorToken::DestructiveForeground,
                ColorToken::Danger,
                min_normal,
            ),
            (ColorToken::Danger, ColorToken::Surface, 4.5),
            (ColorToken::Success, ColorToken::Surface, 4.5),
            (ColorToken::Info, ColorToken::Surface, 4.5),
        ];
        let mut issues = Vec::new();
        let chart_pairs = [
            ColorToken::Chart1,
            ColorToken::Chart2,
            ColorToken::Chart3,
            ColorToken::Chart4,
            ColorToken::Chart5,
        ]
        .into_iter()
        .flat_map(|ink| {
            [
                ColorToken::Canvas,
                ColorToken::Surface,
                ColorToken::Layer,
                ColorToken::Overlay,
            ]
            .into_iter()
            .map(move |surface| (ink, surface, min_normal))
        });
        let sidebar_ring_pairs = [
            ColorToken::Sidebar,
            ColorToken::SidebarPrimary,
            ColorToken::SidebarAccent,
            ColorToken::SubtlePressed,
            ColorToken::FocusInner,
        ]
        .map(|bg| (ColorToken::SidebarRing, bg, min_normal));
        for (fg, bg, required) in pairs
            .into_iter()
            .chain(chart_pairs)
            .chain(sidebar_ring_pairs)
        {
            let ratio = theme.color(fg).contrast_ratio(theme.color(bg));
            if ratio < required {
                issues.push(ContrastIssue {
                    foreground: fg,
                    background: bg,
                    ratio,
                    required,
                });
            }
        }
        issues
    }

    /// Exports all resolved [`ColorToken`]s as CSS custom properties (`:root { --apex-color-... }`)
    /// matching [`Self::resolve_theme`] identically.
    #[must_use]
    pub fn to_css_vars(&self) -> String {
        let theme = self.resolve_theme();
        let mut out = String::from(":root {\n");
        for token in ColorToken::ALL {
            let c = theme.color(token);
            let _ = writeln!(
                out,
                "  --apex-color-{}: #{:02x}{:02x}{:02x};",
                token_kebab_name(token),
                c.red(),
                c.green(),
                c.blue()
            );
        }
        out.push_str("}\n");
        out
    }

    /// Exports a Rust `Theme` builder snippet reproducing this theme document deterministically.
    #[must_use]
    pub fn to_rust_snippet(&self, fn_name: &str) -> String {
        let base = if self.primitives.high_contrast {
            "Theme::CONTRAST"
        } else if self.primitives.dark {
            "Theme::DARK"
        } else {
            "Theme::LIGHT"
        };
        let mut out = format!("pub const fn {fn_name}() -> Theme {{\n    {base}");
        for (&token, &c) in &self.semantic_overrides {
            let _ = write!(
                out,
                "\n        .with(ColorToken::{token:?}, Color::rgb({}, {}, {}))",
                c.red(),
                c.green(),
                c.blue()
            );
        }
        out.push_str("\n}\n");
        out
    }

    /// Serializes this [`ThemeDocument`] to deterministic JSON for editor save/import workflows.
    #[must_use]
    pub fn to_json(&self) -> String {
        let s = self.primitives.seed;
        let mut out = format!(
            "{{\"name\":\"{}\",\"seed\":\"#{:02x}{:02x}{:02x}\",\"dark\":{},\"highContrast\":{},\"overrides\":{{",
            escape_json(&self.name),
            s.red(),
            s.green(),
            s.blue(),
            self.primitives.dark,
            self.primitives.high_contrast,
        );
        for (idx, (&token, &c)) in self.semantic_overrides.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "\"{}\":\"#{:02x}{:02x}{:02x}\"",
                token_kebab_name(token),
                c.red(),
                c.green(),
                c.blue()
            );
        }
        out.push_str("}}");
        out
    }

    /// Imports a [`ThemeDocument`] previously produced by [`Self::to_json`].
    ///
    /// # Errors
    /// Returns an error string if required fields or hex colors are malformed.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let name = extract_json_string(raw, "\"name\"")?;
        let seed_hex = extract_json_string(raw, "\"seed\"")?;
        let seed = parse_hex_color(&seed_hex)?;
        let dark = extract_json_bool(raw, "\"dark\"")?;
        let high_contrast = extract_json_bool(raw, "\"highContrast\"")?;
        let mut semantic_overrides = BTreeMap::new();
        if let Some(ov_pos) = raw.find("\"overrides\":{") {
            let after = &raw[ov_pos + "\"overrides\":{".len()..];
            if let Some(end) = after.find('}') {
                let body = &after[..end];
                for pair in body.split(',').filter(|s| !s.trim().is_empty()) {
                    if let Some((k_raw, v_raw)) = pair.split_once(':') {
                        let k = k_raw.trim().trim_matches('"');
                        let v = v_raw.trim().trim_matches('"');
                        if let Some(tok) = parse_token_kebab(k) {
                            semantic_overrides.insert(tok, parse_hex_color(v)?);
                        }
                    }
                }
            }
        }
        Ok(Self {
            name,
            primitives: PrimitiveTokens::new(seed, dark, high_contrast),
            semantic_overrides,
        })
    }
}

fn token_kebab_name(token: ColorToken) -> String {
    if let Some(name) = token.css_name_override() {
        return name.to_owned();
    }
    let raw = format!("{token:?}");
    let mut out = String::with_capacity(raw.len() + 4);
    for (idx, ch) in raw.chars().enumerate() {
        if ch.is_ascii_uppercase() && idx > 0 {
            out.push('-');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

fn parse_token_kebab(name: &str) -> Option<ColorToken> {
    ColorToken::ALL
        .into_iter()
        .find(|&tok| token_kebab_name(tok) == name)
}

fn parse_hex_color(hex: &str) -> Result<Color, String> {
    let stripped = hex.strip_prefix('#').unwrap_or(hex);
    if stripped.len() != 6 {
        return Err(format!("invalid hex color '{hex}'"));
    }
    let r = u8::from_str_radix(&stripped[0..2], 16).map_err(|e| e.to_string())?;
    let g = u8::from_str_radix(&stripped[2..4], 16).map_err(|e| e.to_string())?;
    let b = u8::from_str_radix(&stripped[4..6], 16).map_err(|e| e.to_string())?;
    Ok(Color::with_all(r, g, b))
}

fn extract_field_value<'a>(raw: &'a str, key: &str) -> Result<&'a str, String> {
    // A theme's name may equal a field name, e.g. "dark".
    raw.match_indices(key)
        .find_map(|(start, _)| raw[start + key.len()..].trim_start().strip_prefix(':'))
        .map(str::trim_start)
        .ok_or_else(|| format!("missing field {key}"))
}

fn extract_json_string(raw: &str, key: &str) -> Result<String, String> {
    let rest = extract_field_value(raw, key)?;
    let rest = rest
        .strip_prefix('"')
        .ok_or_else(|| format!("expected string value for {key}"))?;
    let end = rest
        .find('"')
        .ok_or_else(|| format!("unterminated string value for {key}"))?;
    Ok(rest[..end].to_owned())
}

fn extract_json_bool(raw: &str, key: &str) -> Result<bool, String> {
    let rest = extract_field_value(raw, key)?;
    if rest.starts_with("true") {
        Ok(true)
    } else if rest.starts_with("false") {
        Ok(false)
    } else {
        Err(format!("expected boolean value for {key}"))
    }
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
