//! V6 Core Widget State Matrix & Recipe Audit (`GAP-ANALYSIS-V2 §10.8`):
//! Audits resolved recipes for 20 core widgets × 7 interactive states × every built-in preset.
//! The recipe fingerprints describe structure, not rendered component pixels.

use apex::core::Rgba;

use crate::components::widgets::{BaseState, ResolvedRecipe, Variant};
use crate::components::{ConfigOverrides, Element, Theme, UiConfig};

/// Seven standardized interactive control states audited across every core widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetStateKind {
    /// Pointer hovering over control.
    Hovered,
    /// Pointer or keyboard actively pressing control.
    Pressed,
    /// Keyboard focus active.
    Focused,
    /// Interaction disabled.
    Disabled,
    /// Checked / active / selected state.
    Selected,
    /// Asynchronous operation in flight.
    Loading,
    /// Validation error state.
    Invalid,
}

impl WidgetStateKind {
    /// All 7 mandatory interactive states.
    pub const ALL: [Self; 7] = [
        Self::Hovered,
        Self::Pressed,
        Self::Focused,
        Self::Disabled,
        Self::Selected,
        Self::Loading,
        Self::Invalid,
    ];

    /// Converts this state enum into a concrete [`BaseState`] for recipe resolution.
    #[must_use]
    pub const fn to_base_state(self) -> BaseState {
        match self {
            Self::Hovered => BaseState::new().with_hovered(true),
            Self::Pressed => BaseState::new().with_pressed(true),
            Self::Focused => BaseState::new().with_focused(true),
            Self::Disabled => BaseState::new().with_disabled(true),
            Self::Selected => BaseState::new().with_selected(true),
            Self::Loading => BaseState::new().with_loading(true),
            Self::Invalid => BaseState::new().with_invalid(true),
        }
    }
}

/// Built-in semantic palettes and metrics for use with [`ConfigOverrides::theme_preset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemePreset {
    /// Standard desktop light theme.
    Light,
    /// Standard desktop dark theme.
    Dark,
    /// High-contrast accessibility theme (`Theme::CONTRAST`).
    Contrast,
    /// Element Plus light surfaces, blue actions, and compact corner radii.
    ElementPlusLight,
    /// Naive UI light surfaces, green actions, and compact typography.
    NaiveUiLight,
}

impl ThemePreset {
    /// Every built-in preset.
    pub const ALL: [Self; 5] = [
        Self::Light,
        Self::Dark,
        Self::Contrast,
        Self::ElementPlusLight,
        Self::NaiveUiLight,
    ];

    /// Resolves this preset to its [`Theme`] palette.
    pub const fn theme(self) -> Theme {
        match self {
            Self::Light => Theme::LIGHT,
            Self::Dark => Theme::DARK,
            Self::Contrast => Theme::CONTRAST,
            Self::ElementPlusLight => Theme::ELEMENT_PLUS_LIGHT,
            Self::NaiveUiLight => Theme::NAIVE_UI_LIGHT,
        }
    }
}

/// Twenty core UI widgets audited across all seven interactive states and built-in presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoreWidgetKind {
    /// Primary push button.
    Button,
    /// Boolean checkbox control.
    Checkbox,
    /// Toggle switch control.
    Switch,
    /// Radio option control.
    Radio,
    /// Continuous value slider.
    Slider,
    /// Single-line text input.
    TextInput,
    /// Multi-line text area.
    Textarea,
    /// Single-choice select menu.
    Select,
    /// Filterable combobox input.
    Combobox,
    /// Date picker input.
    DatePicker,
    /// Tab strip selector.
    Tabs,
    /// Breadcrumb trail.
    Breadcrumb,
    /// Pagination controls.
    Pagination,
    /// Collapsible accordion panel.
    Accordion,
    /// Surface card container.
    Card,
    /// Status badge pill.
    Badge,
    /// Inline alert banner.
    Alert,
    /// Modal dialog surface.
    Dialog,
    /// Transient toast notification.
    Toast,
    /// Floating tooltip surface.
    Tooltip,
}

impl CoreWidgetKind {
    /// All 20 core widgets audited in the state matrix.
    pub const ALL: [Self; 20] = [
        Self::Button,
        Self::Checkbox,
        Self::Switch,
        Self::Radio,
        Self::Slider,
        Self::TextInput,
        Self::Textarea,
        Self::Select,
        Self::Combobox,
        Self::DatePicker,
        Self::Tabs,
        Self::Breadcrumb,
        Self::Pagination,
        Self::Accordion,
        Self::Card,
        Self::Badge,
        Self::Alert,
        Self::Dialog,
        Self::Toast,
        Self::Tooltip,
    ];

    /// Default emphasis [`Variant`] used when resolving this widget's baseline recipe.
    #[must_use]
    pub const fn default_variant(self) -> Variant {
        match self {
            Self::Button | Self::Switch | Self::Slider => Variant::Primary,
            Self::Alert => Variant::Warning,
            Self::Badge => Variant::Success,
            Self::Tooltip | Self::Breadcrumb => Variant::Ghost,
            _ => Variant::Secondary,
        }
    }
}

/// One resolved cell in the state matrix audit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateMatrixCell {
    widget: CoreWidgetKind,
    state: WidgetStateKind,
    theme: ThemePreset,
    background: Rgba,
    foreground: Rgba,
    radius: u16,
    contrast_ratio: f64,
    fingerprint: u64,
}

impl StateMatrixCell {
    /// Audited widget kind.
    #[must_use]
    pub const fn widget(self) -> CoreWidgetKind {
        self.widget
    }

    /// Audited interactive state.
    #[must_use]
    pub const fn state(self) -> WidgetStateKind {
        self.state
    }

    /// Audited theme preset.
    #[must_use]
    pub const fn theme(self) -> ThemePreset {
        self.theme
    }

    /// Resolved background RGBA.
    #[must_use]
    pub const fn background(self) -> Rgba {
        self.background
    }

    /// Resolved foreground RGBA.
    #[must_use]
    pub const fn foreground(self) -> Rgba {
        self.foreground
    }

    /// Resolved corner radius.
    #[must_use]
    pub const fn radius(self) -> u16 {
        self.radius
    }

    /// Foreground-to-background WCAG contrast ratio.
    #[must_use]
    pub const fn contrast_ratio(self) -> f64 {
        self.contrast_ratio
    }

    /// Deterministic snapshot fingerprint hash for automated matrix golden diffing.
    #[must_use]
    pub const fn fingerprint(self) -> u64 {
        self.fingerprint
    }

    /// Renders this matrix cell into an actual [`Element`] preview card for headless golden capture.
    pub fn render_element(self) -> Element {
        let label = format!("{:?} · {:?} · {:?}", self.widget, self.state, self.theme);
        Element::column([Element::text(label).foreground(self.foreground)])
            .background(self.background)
            .radius(f32::from(self.radius))
            .padding(8.0)
            .width(180.0)
            .height(36.0)
    }
}

/// Structural audit of all core `widget × state × theme` combinations.
#[derive(Debug, Clone)]
pub struct StateMatrixAudit {
    cells: Vec<StateMatrixCell>,
    missing_states: usize,
}

impl StateMatrixAudit {
    /// Generates and audits the core widget state matrix.
    #[must_use]
    pub fn generate() -> Self {
        let mut cells = Vec::with_capacity(
            CoreWidgetKind::ALL.len() * WidgetStateKind::ALL.len() * ThemePreset::ALL.len(),
        );
        let base_cfg = UiConfig::new();
        for &theme_preset in &ThemePreset::ALL {
            let cfg = UiConfig::merge(
                &base_cfg,
                &ConfigOverrides::new().theme_preset(theme_preset),
            );
            for &widget in &CoreWidgetKind::ALL {
                let variant = widget.default_variant();
                for &state in &WidgetStateKind::ALL {
                    let recipe = ResolvedRecipe::resolve(&cfg, variant, state.to_base_state());
                    let bg = recipe.background();
                    let fg = recipe.foreground();
                    let radius = recipe.radius().round().clamp(0.0, f32::from(u16::MAX)) as u16;
                    let contrast = bg.color().contrast_ratio(*fg.color());
                    let fingerprint = cell_fingerprint(widget, state, theme_preset, bg, fg, radius);
                    cells.push(StateMatrixCell {
                        widget,
                        state,
                        theme: theme_preset,
                        background: bg,
                        foreground: fg,
                        radius,
                        contrast_ratio: contrast,
                        fingerprint,
                    });
                }
            }
        }
        let expected =
            CoreWidgetKind::ALL.len() * WidgetStateKind::ALL.len() * ThemePreset::ALL.len();
        let missing_states = expected.saturating_sub(cells.len());
        Self {
            cells,
            missing_states,
        }
    }

    /// All generated matrix cells.
    #[must_use]
    pub fn cells(&self) -> &[StateMatrixCell] {
        &self.cells
    }

    /// Number of missing state combinations (must be `0`).
    #[must_use]
    pub const fn missing_states(&self) -> usize {
        self.missing_states
    }

    /// Returns whether every `(widget, state, theme)` cell is present with nonzero opacity.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.missing_states == 0
            && self
                .cells
                .iter()
                .all(|c| *c.background.alpha() > 0 && *c.foreground.alpha() > 0)
    }
}

fn cell_fingerprint(
    widget: CoreWidgetKind,
    state: WidgetStateKind,
    theme: ThemePreset,
    bg: Rgba,
    fg: Rgba,
    radius: u16,
) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let bytes = [
        widget as u8,
        state as u8,
        theme as u8,
        *bg.color().red(),
        *bg.color().green(),
        *bg.color().blue(),
        *bg.alpha(),
        *fg.color().red(),
        *fg.color().green(),
        *fg.color().blue(),
        *fg.alpha(),
        (radius & 0xFF) as u8,
        (radius >> 8) as u8,
    ];
    for b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
