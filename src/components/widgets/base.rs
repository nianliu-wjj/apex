//! Shared widget base state, emphasis variants, size tiers, and visual recipe resolver.

use apex::core::Rgba;

use crate::components::{ColorToken, Density, UiConfig};

/// Shared interactive state tracked by widget bases and consumed by recipes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BaseState {
    hovered: bool,
    pressed: bool,
    focused: bool,
    disabled: bool,
    selected: bool,
    loading: bool,
    invalid: bool,
}

impl BaseState {
    /// Creates a default idle state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            hovered: false,
            pressed: false,
            focused: false,
            disabled: false,
            selected: false,
            loading: false,
            invalid: false,
        }
    }

    /// Sets hovered state.
    #[must_use]
    pub const fn with_hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Sets pressed state.
    #[must_use]
    pub const fn with_pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Sets focused state.
    #[must_use]
    pub const fn with_focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets disabled state.
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets selected state.
    #[must_use]
    pub const fn with_selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets loading state.
    #[must_use]
    pub const fn with_loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Sets invalid/error state.
    #[must_use]
    pub const fn with_invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Returns whether hovered.
    #[must_use]
    pub const fn is_hovered(self) -> bool {
        self.hovered
    }

    /// Returns whether pressed.
    #[must_use]
    pub const fn is_pressed(self) -> bool {
        self.pressed
    }

    /// Returns whether focused.
    #[must_use]
    pub const fn is_focused(self) -> bool {
        self.focused
    }

    /// Returns whether disabled.
    #[must_use]
    pub const fn is_disabled(self) -> bool {
        self.disabled
    }

    /// Returns whether selected.
    #[must_use]
    pub const fn is_selected(self) -> bool {
        self.selected
    }

    /// Returns whether loading.
    #[must_use]
    pub const fn is_loading(self) -> bool {
        self.loading
    }

    /// Returns whether invalid.
    #[must_use]
    pub const fn is_invalid(self) -> bool {
        self.invalid
    }
}

/// Visual emphasis variant shared across buttons, badges, alerts, and indicators.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// Primary brand emphasis.
    #[default]
    Primary,
    /// Secondary neutral surface.
    Secondary,
    /// Minimal chrome ghost style.
    Ghost,
    /// Positive / completed semantic accent.
    Success,
    /// Cautionary semantic accent.
    Warning,
    /// Destructive / error semantic accent.
    Danger,
}

/// Standard control size tiers scaled by active [`Density`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WidgetSize {
    /// Compact small control.
    Sm,
    /// Standard medium control.
    #[default]
    Md,
    /// Prominent large control.
    Lg,
}

impl WidgetSize {
    /// Resolves control padding in logical pixels under `density`.
    #[must_use]
    pub fn padding(self, density: Density) -> f32 {
        let base = match self {
            Self::Sm => 4.0,
            Self::Md => 8.0,
            Self::Lg => 12.0,
        };
        base * density.scale()
    }

    /// Resolves typography size in logical pixels.
    #[must_use]
    pub const fn font_size(self) -> f32 {
        match self {
            Self::Sm => 13.0,
            Self::Md => 15.0,
            Self::Lg => 18.0,
        }
    }
}

/// Resolved visual recipe colors for a widget instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedRecipe {
    background: Rgba,
    foreground: Rgba,
    radius: u16,
}

impl ResolvedRecipe {
    /// Resolves surface and ink colors from `config`, `variant`, and interactive `state`.
    #[must_use]
    pub fn resolve(config: &UiConfig, variant: Variant, state: BaseState) -> Self {
        let theme = config.theme();
        let (bg, fg) = Self::palette(variant, state);
        Self {
            background: theme.color(bg).into(),
            foreground: theme.color(fg).into(),
            radius: config.tokens().radius_md() as u16,
        }
    }

    pub(crate) fn palette(variant: Variant, state: BaseState) -> (ColorToken, ColorToken) {
        if state.is_disabled() || state.is_loading() {
            return (ColorToken::Disabled, ColorToken::OnDisabled);
        }
        if state.is_invalid() {
            return (ColorToken::Danger, ColorToken::DestructiveForeground);
        }
        let interaction = match variant {
            Variant::Primary => (
                ColorToken::Action,
                ColorToken::Hover,
                ColorToken::Pressed,
                ColorToken::OnAction,
            ),
            Variant::Secondary => (
                ColorToken::Subtle,
                ColorToken::SubtleHover,
                ColorToken::SubtlePressed,
                ColorToken::SecondaryForeground,
            ),
            Variant::Ghost => (
                ColorToken::Canvas,
                ColorToken::SubtleHover,
                ColorToken::SubtlePressed,
                ColorToken::Text,
            ),
            Variant::Success => return (ColorToken::Success, ColorToken::OnAction),
            Variant::Warning => return (ColorToken::Warning, ColorToken::OnAction),
            Variant::Danger => return (ColorToken::Danger, ColorToken::DestructiveForeground),
        };
        let (rest, hover, pressed, ink) = interaction;
        if state.is_pressed() {
            (pressed, ink)
        } else if state.is_hovered() {
            (hover, ink)
        } else if state.is_selected() {
            (ColorToken::Selected, ColorToken::OnSelected)
        } else {
            (rest, ink)
        }
    }

    /// Returns the resolved background RGBA color.
    #[must_use]
    pub const fn background(self) -> Rgba {
        self.background
    }

    /// Returns the resolved foreground RGBA color.
    #[must_use]
    pub const fn foreground(self) -> Rgba {
        self.foreground
    }

    /// Returns the resolved corner radius in logical pixels.
    #[must_use]
    pub const fn radius(self) -> f32 {
        self.radius as f32
    }
}
