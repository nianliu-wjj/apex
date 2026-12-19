//! Unified cross-widget capability traits (`Sizable`, `Disableable`, `Selectable`, `Changeable`,
//! `ParentElement`) enabling generic helpers to operate uniformly across buttons, switches,
//! sliders, inputs, and containers.

/// Standard discrete widget size tiers aligned with desktop 24/32/40px heights.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetSize {
    /// Compact 24px control height.
    Small,
    /// Standard 32px control height.
    #[default]
    Medium,
    /// Spacious 40px control height.
    Large,
}

impl WidgetSize {
    /// Logical control height in pixels.
    #[must_use]
    pub const fn height_px(self) -> f32 {
        match self {
            Self::Small => 24.0,
            Self::Medium => 32.0,
            Self::Large => 40.0,
        }
    }
}

/// Shared sizing contract implemented by sized controls.
pub trait Sizable {
    /// Sets the widget size tier.
    fn set_size(&mut self, size: WidgetSize);
    /// Returns the active widget size tier.
    fn size(&self) -> WidgetSize;
}

/// Shared enable/disable contract.
pub trait Disableable {
    /// Enables or disables interaction.
    fn set_disabled(&mut self, disabled: bool);
    /// Returns whether the widget is currently disabled.
    fn is_disabled(&self) -> bool;
}

/// Shared selection/active-state contract.
pub trait Selectable {
    /// Updates selection state.
    fn set_selected(&mut self, selected: bool);
    /// Returns whether the widget is currently selected.
    fn is_selected(&self) -> bool;
}

/// Shared typed value-change contract for switches, inputs, sliders, and selectors.
pub trait Changeable<T> {
    /// Replaces the current widget value.
    fn set_value(&mut self, value: T);
    /// Borrows the current widget value.
    fn value(&self) -> &T;
}

/// Shared container child-management contract.
pub trait ParentElement {
    /// Appends a child identifier to this container.
    fn push_child_id(&mut self, child_id: u64);
    /// Returns ordered child identifiers.
    fn children_ids(&self) -> &[u64];
}

/// Concrete reusable widget state adapter implementing all five capability traits for generic UI
/// orchestration, form bindings, and widget catalogs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetStateAdapter<T> {
    size: WidgetSize,
    disabled: bool,
    selected: bool,
    value: T,
    children: Vec<u64>,
}

impl<T> WidgetStateAdapter<T> {
    /// Creates an enabled, medium-sized widget adapter holding `initial_value`.
    #[must_use]
    pub const fn new(initial_value: T) -> Self {
        Self {
            size: WidgetSize::Medium,
            disabled: false,
            selected: false,
            value: initial_value,
            children: Vec::new(),
        }
    }
}

impl<T> Sizable for WidgetStateAdapter<T> {
    fn set_size(&mut self, size: WidgetSize) {
        self.size = size;
    }

    fn size(&self) -> WidgetSize {
        self.size
    }
}

impl<T> Disableable for WidgetStateAdapter<T> {
    fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    fn is_disabled(&self) -> bool {
        self.disabled
    }
}

impl<T> Selectable for WidgetStateAdapter<T> {
    fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl<T> Changeable<T> for WidgetStateAdapter<T> {
    fn set_value(&mut self, value: T) {
        self.value = value;
    }

    fn value(&self) -> &T {
        &self.value
    }
}

impl<T> ParentElement for WidgetStateAdapter<T> {
    fn push_child_id(&mut self, child_id: u64) {
        self.children.push(child_id);
    }

    fn children_ids(&self) -> &[u64] {
        &self.children
    }
}
