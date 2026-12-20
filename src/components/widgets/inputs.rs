//! Interactive input and control widgets (Base state machines + Recipe renderers).

use std::rc::Rc;

use apex::core::Color;
use apex::text::MAX_TEXT_BYTES;

use crate::components::AccessibilityState;
use crate::components::widgets::{BaseState, Variant, WidgetSize};
use crate::components::{ColorToken, Element, UiConfig};

/// Renders a themed `Button` respecting variant, size, disabled, and loading state.
pub fn button_view(
    label: impl Into<String>,
    variant: Variant,
    size: WidgetSize,
    state: BaseState,
    config: &UiConfig,
    on_click: impl Fn() + 'static,
) -> Element {
    let text = if state.is_loading() {
        format!("{}...", label.into())
    } else {
        label.into()
    };
    let mut button = Element::button(text, on_click)
        .disabled(state.is_disabled() || state.is_loading())
        .padding(size.padding(config.density()))
        .font_size(size.font_size())
        .radius(config.tokens().radius_md())
        .theme(config.theme());
    button.paint.button_recipe = Some((variant, state));
    button
}

/// Corner shape for an icon-only button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconButtonShape {
    /// A square surface.
    #[default]
    Square,
    /// A circular surface in the same square hit box.
    Circle,
}

/// An icon-only button needs a nonblank accessible name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("icon button requires a nonblank accessible name")]
pub struct IconButtonLabelError;

/// Renders a named icon button in a fixed 24, 32 or 40 logical-pixel box.
/// Place a symbolic glyph in the button, not the accessible action label.
/// Loading replaces the glyph with an ellipsis, exposes busy state and blocks activation.
///
/// # Errors
/// Returns [`IconButtonLabelError`] if `label` is blank after trimming.
pub fn icon_button_view(
    glyph: &str,
    label: &str,
    size: WidgetSize,
    shape: IconButtonShape,
    state: BaseState,
    config: &UiConfig,
    on_click: impl Fn() + 'static,
) -> Result<Element, IconButtonLabelError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(IconButtonLabelError);
    }
    let side = match size {
        WidgetSize::Sm => 24.0,
        WidgetSize::Md => 32.0,
        WidgetSize::Lg => 40.0,
    };
    let glyph = if state.is_loading() { "…" } else { glyph };
    let mut button = Element::button(glyph, on_click)
        .disabled(state.is_disabled() || state.is_loading())
        .width(side)
        .height(side)
        .padding(0.0)
        .font_size(size.font_size())
        .radius(match shape {
            IconButtonShape::Square => 0.0,
            IconButtonShape::Circle => side * 0.5,
        })
        .theme(config.theme());
    button.style.flex_shrink = 0.0;
    button.paint.fixed_text = true;
    button.paint.center_text = true;
    button.paint.button_recipe = Some((Variant::Secondary, state));
    let accessibility = button.accessibility.get_or_insert_with(Box::default);
    accessibility.label = Some(Rc::from(label));
    accessibility.state = if state.is_loading() {
        Some(AccessibilityState::Busy)
    } else {
        state
            .is_selected()
            .then_some(AccessibilityState::Toggled(Some(true)))
    };
    Ok(button)
}

/// Controlled password value and visibility. The default value is empty and masked.
#[derive(Clone, Default)]
pub struct PasswordBoxModel {
    value: Rc<str>,
    revealed: bool,
    disabled: bool,
}

impl PasswordBoxModel {
    /// Returns the committed value to the owning application, not to clipboard or AT.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Sets a single-line value or leaves it unchanged if it exceeds the edit budget.
    pub fn set_value(&mut self, value: impl Into<Rc<str>>) -> bool {
        let value = value.into();
        if !crate::components::edit::valid_text(&value, MAX_TEXT_BYTES) {
            return false;
        }
        self.value = value;
        true
    }

    /// Whether the password is masked on screen.
    #[must_use]
    pub const fn obscured(&self) -> bool {
        !self.revealed
    }

    /// Changes visibility without modifying the value.
    pub const fn set_revealed(&mut self, revealed: bool) {
        self.revealed = revealed;
    }

    /// Disables both editing and the reveal button.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Renders a named password field and a focusable reveal toggle.
/// Feed `on_change` and `on_reveal` back into the next view; `on_commit` runs on Enter.
pub fn password_box_view(
    model: &PasswordBoxModel,
    label: &str,
    config: &UiConfig,
    on_change: impl Fn(String) + 'static,
    on_reveal: impl Fn(bool) + 'static,
    on_commit: impl Fn(String) + 'static,
) -> Element {
    let mut field = Element::text_input(label, Rc::clone(&model.value), on_change)
        .height(52.0)
        .disabled(model.disabled)
        .theme(config.theme())
        .on_text_submit(on_commit);
    if let Some(edit) = &mut field.field {
        edit.obscured = Some(model.obscured());
    }
    let revealed = model.revealed;
    let toggle = button_view(
        if revealed {
            config.text_resolved("hide_password")
        } else {
            config.text_resolved("show_password")
        },
        Variant::Secondary,
        WidgetSize::Md,
        BaseState::new().with_disabled(model.disabled),
        config,
        move || on_reveal(!revealed),
    )
    .accessibility_state(AccessibilityState::Toggled(Some(revealed)));
    Element::row([field, toggle])
        .gap(4.0)
        .direction(config.direction())
}

/// Base state for a two-state `Toggle` button.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ToggleModel {
    pressed: bool,
    disabled: bool,
}

impl ToggleModel {
    /// Creates a new toggle model.
    #[must_use]
    pub const fn new(pressed: bool) -> Self {
        Self {
            pressed,
            disabled: false,
        }
    }

    /// Sets whether the control is disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Flips the pressed state when enabled, returning the new value.
    pub fn toggle(&mut self) -> bool {
        if !self.disabled {
            self.pressed = !self.pressed;
        }
        self.pressed
    }

    /// Returns whether currently pressed.
    #[must_use]
    pub const fn is_pressed(self) -> bool {
        self.pressed
    }
}

/// Renders a `Toggle` control.
pub fn toggle_view(
    label: &str,
    model: ToggleModel,
    config: &UiConfig,
    on_toggle: impl Fn() + 'static,
) -> Element {
    let variant = if model.pressed {
        Variant::Primary
    } else {
        Variant::Secondary
    };
    button_view(
        label,
        variant,
        WidgetSize::Md,
        BaseState::new()
            .with_selected(model.pressed)
            .with_disabled(model.disabled),
        config,
        on_toggle,
    )
    .accessibility_state(AccessibilityState::Toggled(Some(model.pressed)))
}

/// Base state for a tri-state `Checkbox` (unchecked, checked, indeterminate).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CheckboxModel {
    checked: bool,
    indeterminate: bool,
    disabled: bool,
}

impl CheckboxModel {
    /// Creates a checkbox with initial `checked` state.
    #[must_use]
    pub const fn new(checked: bool) -> Self {
        Self {
            checked,
            indeterminate: false,
            disabled: false,
        }
    }

    /// Marks the checkbox as indeterminate.
    #[must_use]
    pub const fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Disables user interaction.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Toggles checked state (clearing indeterminate first) when enabled.
    pub fn toggle(&mut self) -> bool {
        if !self.disabled {
            self.indeterminate = false;
            self.checked = !self.checked;
        }
        self.checked
    }

    /// Returns whether checked.
    #[must_use]
    pub const fn is_checked(self) -> bool {
        self.checked
    }

    /// Returns whether indeterminate.
    #[must_use]
    pub const fn is_indeterminate(self) -> bool {
        self.indeterminate
    }
}

/// Renders a `Checkbox` widget.
pub fn checkbox_view(
    label: &str,
    model: CheckboxModel,
    config: &UiConfig,
    on_toggle: impl Fn() + 'static,
) -> Element {
    let mark = if model.indeterminate {
        "[-]"
    } else if model.checked {
        "[x]"
    } else {
        "[ ]"
    };
    button_view(
        format!("{mark} {label}"),
        if model.checked {
            Variant::Primary
        } else {
            Variant::Secondary
        },
        WidgetSize::Sm,
        BaseState::new()
            .with_selected(model.checked)
            .with_disabled(model.disabled),
        config,
        on_toggle,
    )
    .accessibility_state(AccessibilityState::Toggled(
        (!model.indeterminate).then_some(model.checked),
    ))
}

/// Base state for a boolean `Switch` control.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SwitchModel {
    on: bool,
    disabled: bool,
}

impl SwitchModel {
    /// Creates a switch with initial state `on`.
    #[must_use]
    pub const fn new(on: bool) -> Self {
        Self {
            on,
            disabled: false,
        }
    }

    /// Disables user interaction.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Toggles the switch when enabled.
    pub fn toggle(&mut self) -> bool {
        if !self.disabled {
            self.on = !self.on;
        }
        self.on
    }

    /// Returns whether the switch is enabled (`on`).
    #[must_use]
    pub const fn is_on(self) -> bool {
        self.on
    }
}

/// Renders a `Switch` widget.
pub fn switch_view(
    label: &str,
    model: SwitchModel,
    config: &UiConfig,
    on_toggle: impl Fn() + 'static,
) -> Element {
    let indicator = if model.on { "ON" } else { "OFF" };
    button_view(
        format!("{label}: {indicator}"),
        if model.on {
            Variant::Success
        } else {
            Variant::Secondary
        },
        WidgetSize::Sm,
        BaseState::new()
            .with_selected(model.on)
            .with_disabled(model.disabled),
        config,
        on_toggle,
    )
    .accessibility_state(AccessibilityState::Toggled(Some(model.on)))
}

/// Base state for mutually exclusive `Radio` options with keyboard wrapping navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioGroupModel {
    options: Vec<String>,
    selected: usize,
}

impl RadioGroupModel {
    /// Creates a radio group with `options` and initial `selected` index clamped to range.
    #[must_use]
    pub fn new(options: Vec<String>, selected: usize) -> Self {
        let clamped = if options.is_empty() {
            0
        } else {
            selected.min(options.len() - 1)
        };
        Self {
            options,
            selected: clamped,
        }
    }

    /// Selects option `index` if in range.
    pub fn select(&mut self, index: usize) {
        if index < self.options.len() {
            self.selected = index;
        }
    }

    /// Moves selection to the next option (wrapping around).
    pub fn select_next(&mut self) {
        if !self.options.is_empty() {
            self.selected = (self.selected + 1) % self.options.len();
        }
    }

    /// Moves selection to the previous option (wrapping around).
    pub fn select_prev(&mut self) {
        if !self.options.is_empty() {
            self.selected = (self.selected + self.options.len() - 1) % self.options.len();
        }
    }

    /// Returns the active option index.
    #[must_use]
    pub const fn selected(&self) -> usize {
        self.selected
    }

    /// Returns the active option label.
    #[must_use]
    pub fn selected_label(&self) -> Option<&str> {
        self.options.get(self.selected).map(String::as_str)
    }
}

/// Renders a `Radio` group.
pub fn radio_group_view(
    model: &RadioGroupModel,
    config: &UiConfig,
    on_select: impl Fn(usize) + 'static,
) -> Element {
    let cb = std::rc::Rc::new(on_select);
    Element::row(model.options.iter().enumerate().map(|(idx, label)| {
        let active = idx == model.selected;
        let mark = if active { "(o)" } else { "( )" };
        let cb = std::rc::Rc::clone(&cb);
        button_view(
            format!("{mark} {label}"),
            if active {
                Variant::Primary
            } else {
                Variant::Secondary
            },
            WidgetSize::Sm,
            BaseState::new().with_selected(active),
            config,
            move || cb(idx),
        )
        .key(format!("radio-{idx}"))
    }))
    .gap(6.0)
}

/// Base state for a bounded continuous/stepped `Slider`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderModel {
    min: f64,
    max: f64,
    step: f64,
    value: f64,
}

impl SliderModel {
    /// Creates a slider clamped to `[min, max]` with positive `step`.
    #[must_use]
    pub fn new(min: f64, max: f64, step: f64, value: f64) -> Self {
        let lo = if min.is_finite() { min } else { 0.0 };
        let hi = if max.is_finite() && max >= lo {
            max
        } else {
            lo + 1.0
        };
        let st = if step.is_finite() && step > 0.0 {
            step
        } else {
            1.0
        };
        let mut model = Self {
            min: lo,
            max: hi,
            step: st,
            value: lo,
        };
        model.set_value(value);
        model
    }

    /// Snaps and clamps `value` onto the valid slider grid.
    pub fn set_value(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        let clamped = value.clamp(self.min, self.max);
        let steps = ((clamped - self.min) / self.step).round();
        self.value = (self.min + steps * self.step).clamp(self.min, self.max);
    }

    /// Advances by one step.
    pub fn step_up(&mut self) {
        self.set_value(self.value + self.step);
    }

    /// Decrements by one step.
    pub fn step_down(&mut self) {
        self.set_value(self.value - self.step);
    }

    /// Returns the normalized progress ratio in `0.0..=1.0`.
    #[must_use]
    pub fn ratio(&self) -> f32 {
        let span = self.max - self.min;
        if span <= 0.0 {
            0.0
        } else {
            ((self.value - self.min) / span).clamp(0.0, 1.0) as f32
        }
    }

    /// Returns the current numeric value.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.value
    }
}

/// Renders a `Slider` widget with step buttons and progress track.
pub fn slider_view(
    label: &str,
    model: SliderModel,
    config: &UiConfig,
    on_dec: impl Fn() + 'static,
    on_inc: impl Fn() + 'static,
) -> Element {
    Element::row([
        Element::text(format!("{label}: {:.2}", model.value())).foreground_token(ColorToken::Text),
        button_view(
            "-",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_dec,
        ),
        crate::components::widgets::display::progress(model.ratio(), 140.0, 8.0, config),
        button_view(
            "+",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_inc,
        ),
    ])
    .gap(6.0)
}

/// Base state for a dual-thumb `RangeSlider` maintaining `start <= end`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeSliderModel {
    min: f64,
    max: f64,
    start: f64,
    end: f64,
}

impl RangeSliderModel {
    /// Creates a range slider enforcing `min <= start <= end <= max`.
    #[must_use]
    pub fn new(min: f64, max: f64, start: f64, end: f64) -> Self {
        let lo = if min.is_finite() { min } else { 0.0 };
        let hi = if max.is_finite() && max >= lo {
            max
        } else {
            lo + 1.0
        };
        let s = start.clamp(lo, hi);
        let e = end.clamp(s, hi);
        Self {
            min: lo,
            max: hi,
            start: s,
            end: e,
        }
    }

    /// Updates the lower thumb without crossing `end`.
    pub fn set_start(&mut self, value: f64) {
        if value.is_finite() {
            self.start = value.clamp(self.min, self.end);
        }
    }

    /// Updates the upper thumb without crossing `start`.
    pub fn set_end(&mut self, value: f64) {
        if value.is_finite() {
            self.end = value.clamp(self.start, self.max);
        }
    }

    /// Returns `(start, end)`.
    #[must_use]
    pub const fn range(&self) -> (f64, f64) {
        (self.start, self.end)
    }
}

/// Renders a `RangeSlider` bar accurately highlighting `[start, end]` inside the track.
pub fn range_slider_view(label: &str, model: RangeSliderModel, config: &UiConfig) -> Element {
    let (s, e) = model.range();
    let span = (model.max - model.min).max(f64::EPSILON);
    let track_w = 180.0_f32;
    let start_frac = ((s - model.min) / span).clamp(0.0, 1.0) as f32;
    let end_frac = ((e - model.min) / span).clamp(start_frac as f64, 1.0) as f32;
    let lead_w = track_w * start_frac;
    let active_w = (track_w * (end_frac - start_frac)).max(4.0);
    let track = Element::row([
        Element::column([]).width(lead_w).height(8.0),
        Element::column([])
            .width(active_w)
            .height(8.0)
            .radius(4.0)
            .background_token(ColorToken::Action),
    ])
    .width(track_w)
    .height(8.0)
    .radius(4.0)
    .background_token(ColorToken::Subtle)
    .with_role(crate::components::Role::Slider);
    Element::column([
        Element::text(format!("{label}: [{s:.1}, {e:.1}]")).foreground_token(ColorToken::Text),
        track,
    ])
    .gap(4.0)
    .theme(config.theme())
}

/// Base state for a bounded numeric input (`NumberInput`) with increment/decrement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberInputModel {
    slider: SliderModel,
}

impl NumberInputModel {
    /// Creates a bounded number input.
    #[must_use]
    pub fn new(min: f64, max: f64, step: f64, value: f64) -> Self {
        Self {
            slider: SliderModel::new(min, max, step, value),
        }
    }

    /// Parses text into a clamped numeric value, returning `true` when valid.
    pub fn apply_text(&mut self, text: &str) -> bool {
        if let Ok(parsed) = text.trim().parse::<f64>()
            && parsed.is_finite()
        {
            self.slider.set_value(parsed);
            return true;
        }
        false
    }

    /// Increments by one step.
    pub fn increment(&mut self) {
        self.slider.step_up();
    }

    /// Decrements by one step.
    pub fn decrement(&mut self) {
        self.slider.step_down();
    }

    /// Returns the current value.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.slider.value()
    }
}

/// Renders a `NumberInput` control.
pub fn number_input_view(
    label: &str,
    model: NumberInputModel,
    config: &UiConfig,
    on_dec: impl Fn() + 'static,
    on_inc: impl Fn() + 'static,
) -> Element {
    Element::row([
        Element::text(label.to_owned()).foreground_token(ColorToken::Text),
        button_view(
            "-",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_dec,
        ),
        Element::text(format!("{}", model.value()))
            .padding(4.0)
            .background_token(ColorToken::Surface),
        button_view(
            "+",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_inc,
        ),
    ])
    .gap(6.0)
}

/// Base state for an RGB/Hex `ColorPicker` with preset swatches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorPickerModel {
    selected: Color,
    swatches: Vec<Color>,
}

impl ColorPickerModel {
    /// Creates a color picker with initial color and selectable swatches.
    #[must_use]
    pub fn new(selected: Color, swatches: Vec<Color>) -> Self {
        Self { selected, swatches }
    }

    /// Parses `#RRGGBB` hex notation and updates the selected color.
    pub fn set_hex(&mut self, hex: &str) -> bool {
        let trimmed = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        if trimmed.len() != 6 || !trimmed.is_ascii() {
            return false;
        }
        let Ok(r) = u8::from_str_radix(&trimmed[0..2], 16) else {
            return false;
        };
        let Ok(g) = u8::from_str_radix(&trimmed[2..4], 16) else {
            return false;
        };
        let Ok(b) = u8::from_str_radix(&trimmed[4..6], 16) else {
            return false;
        };
        self.selected = Color::rgb(r, g, b);
        true
    }

    /// Selects a color directly.
    pub fn set_color(&mut self, color: Color) {
        self.selected = color;
    }

    /// Returns the selected color.
    #[must_use]
    pub const fn color(&self) -> Color {
        self.selected
    }

    /// Formats the selected color as `#RRGGBB`.
    #[must_use]
    pub fn to_hex(&self) -> String {
        format!(
            "#{:02X}{:02X}{:02X}",
            self.selected.red(),
            self.selected.green(),
            self.selected.blue()
        )
    }
}

/// Renders a `ColorPicker` with current swatch and preset palette buttons.
pub fn color_picker_view(
    model: &ColorPickerModel,
    config: &UiConfig,
    on_pick: impl Fn(Color) + 'static,
) -> Element {
    let cb = std::rc::Rc::new(on_pick);
    let swatches = Element::row(model.swatches.iter().enumerate().map(|(idx, &col)| {
        let cb = std::rc::Rc::clone(&cb);
        Element::button(" ", move || cb(col))
            .key(format!("swatch-{idx}"))
            .width(24.0)
            .height(24.0)
            .radius(config.tokens().radius_sm())
            .background(col.into())
    }))
    .gap(4.0);
    Element::column([
        Element::text(format!("Color: {}", model.to_hex())).foreground_token(ColorToken::Text),
        swatches,
    ])
    .gap(6.0)
}

/// Base state for a multi-line `Textarea` supporting line-aware cursor editing.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TextareaModel {
    text: String,
    cursor_byte: usize,
}

impl TextareaModel {
    /// Creates a textarea initialized with `initial` text and caret at the end.
    #[must_use]
    pub fn new(initial: impl Into<String>) -> Self {
        let text = initial.into();
        let len = text.len();
        Self {
            text,
            cursor_byte: len,
        }
    }

    /// Inserts UTF-8 text (including newlines) at the caret.
    pub fn insert(&mut self, slice: &str) {
        self.text.insert_str(self.cursor_byte, slice);
        self.cursor_byte += slice.len();
    }

    /// Deletes one character immediately preceding the caret.
    pub fn backspace(&mut self) {
        if self.cursor_byte == 0 {
            return;
        }
        if let Some((start, _)) = self.text[..self.cursor_byte].char_indices().next_back() {
            self.text.drain(start..self.cursor_byte);
            self.cursor_byte = start;
        }
    }

    /// Returns the total line count (at least 1).
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.text.bytes().filter(|&b| b == b'\n').count() + 1
    }

    /// Returns zero-based `(line, column_chars)` of the caret.
    #[must_use]
    pub fn caret_line_col(&self) -> (usize, usize) {
        let prefix = &self.text[..self.cursor_byte];
        let line = prefix.bytes().filter(|&b| b == b'\n').count();
        let col = prefix
            .rsplit('\n')
            .next()
            .map_or(0, |segment| segment.chars().count());
        (line, col)
    }

    /// Returns the full multi-line buffer contents.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Renders a multi-line `Textarea` preview surface.
pub fn textarea_view(label: &str, model: &TextareaModel, config: &UiConfig) -> Element {
    let lines: Vec<Element> = model
        .text()
        .split('\n')
        .enumerate()
        .map(|(idx, line)| {
            Element::text(if line.is_empty() { " " } else { line }.to_owned())
                .key(format!("ta-line-{idx}"))
                .foreground_token(ColorToken::Text)
        })
        .collect();
    Element::column([
        Element::text(format!("{label} ({} lines)", model.line_count()))
            .foreground_token(ColorToken::Text),
        Element::column(lines)
            .padding(config.tokens().spacing(1.0, config.density()))
            .radius(config.tokens().radius_sm())
            .background_token(ColorToken::Surface)
            .clip(true),
    ])
    .gap(4.0)
}

/// One labeled option inside a [`SelectModel`] or [`ComboboxModel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectOption {
    value: String,
    label: String,
    disabled: bool,
}

impl SelectOption {
    /// Creates an enabled select option.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            disabled: false,
        }
    }

    /// Marks the option disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Returns the underlying value.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Returns the display label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Returns whether disabled.
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// Base state for a single-selection `Select` control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectModel {
    options: Vec<SelectOption>,
    selected: Option<usize>,
    open: bool,
}

impl SelectModel {
    /// Creates a select model with options and optional initial index.
    #[must_use]
    pub fn new(options: Vec<SelectOption>, selected: Option<usize>) -> Self {
        let valid = selected.filter(|&i| options.get(i).is_some_and(|o| !o.disabled));
        Self {
            options,
            selected: valid,
            open: false,
        }
    }

    /// Toggles dropdown visibility.
    pub fn toggle_open(&mut self) {
        self.open = !self.open;
    }

    /// Selects an enabled option by index and closes the dropdown.
    pub fn select(&mut self, index: usize) -> bool {
        if self.options.get(index).is_some_and(|o| !o.disabled) {
            self.selected = Some(index);
            self.open = false;
            return true;
        }
        false
    }

    /// Moves selection to the next enabled option.
    pub fn select_next(&mut self) {
        let len = self.options.len();
        if len == 0 {
            return;
        }
        let start = self.selected.map_or(0, |i| (i + 1) % len);
        for offset in 0..len {
            let idx = (start + offset) % len;
            if !self.options[idx].disabled {
                self.selected = Some(idx);
                return;
            }
        }
    }

    /// Returns the selected option if any.
    #[must_use]
    pub fn selected_option(&self) -> Option<&SelectOption> {
        self.selected.and_then(|i| self.options.get(i))
    }

    /// Returns whether the popup menu is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }
}

/// Renders a `Select` control.
pub fn select_view(
    placeholder: &str,
    model: &SelectModel,
    config: &UiConfig,
    on_toggle: impl Fn() + 'static,
    on_select: impl Fn(usize) + 'static,
) -> Element {
    let trigger_label = model
        .selected_option()
        .map_or(placeholder, SelectOption::label);
    let mut children = vec![button_view(
        format!("{trigger_label} v"),
        Variant::Secondary,
        WidgetSize::Md,
        BaseState::new().with_selected(model.open),
        config,
        on_toggle,
    )];
    if model.open {
        let cb = std::rc::Rc::new(on_select);
        let list = Element::column(model.options.iter().enumerate().map(|(idx, opt)| {
            let cb = std::rc::Rc::clone(&cb);
            let active = model.selected == Some(idx);
            button_view(
                opt.label(),
                if active {
                    Variant::Primary
                } else {
                    Variant::Ghost
                },
                WidgetSize::Sm,
                BaseState::new()
                    .with_selected(active)
                    .with_disabled(opt.disabled),
                config,
                move || cb(idx),
            )
            .key(format!("opt-{idx}"))
        }))
        .gap(2.0);
        children.push(list);
    }
    Element::column(children).gap(4.0)
}

/// Base state for a filterable `Combobox`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComboboxModel {
    options: Vec<SelectOption>,
    query: String,
    selected_value: Option<String>,
}

impl ComboboxModel {
    /// Creates a combobox with options.
    #[must_use]
    pub fn new(options: Vec<SelectOption>) -> Self {
        Self {
            options,
            query: String::new(),
            selected_value: None,
        }
    }

    /// Updates the case-insensitive filter query.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
    }

    /// Returns filtered options matching the current query.
    #[must_use]
    pub fn filtered(&self) -> Vec<&SelectOption> {
        let needle = self.query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return self.options.iter().collect();
        }
        self.options
            .iter()
            .filter(|opt| {
                opt.label.to_ascii_lowercase().contains(&needle)
                    || opt.value.to_ascii_lowercase().contains(&needle)
            })
            .collect()
    }

    /// Selects an enabled option by value.
    pub fn select_value(&mut self, value: &str) -> bool {
        if let Some(opt) = self
            .options
            .iter()
            .find(|opt| opt.value == value && !opt.disabled)
        {
            self.selected_value = Some(opt.value.clone());
            self.query = opt.label.clone();
            return true;
        }
        false
    }

    /// Returns the currently selected option value.
    #[must_use]
    pub fn selected_value(&self) -> Option<&str> {
        self.selected_value.as_deref()
    }
}

/// Renders a `Combobox` control.
pub fn combobox_view(
    label: &str,
    model: &ComboboxModel,
    config: &UiConfig,
    on_query: impl Fn(String) + 'static,
    on_pick: impl Fn(String) + 'static,
) -> Element {
    let pick = std::rc::Rc::new(on_pick);
    let options = Element::column(model.filtered().into_iter().enumerate().map(|(idx, opt)| {
        let pick = std::rc::Rc::clone(&pick);
        let value = opt.value.clone();
        button_view(
            opt.label(),
            Variant::Ghost,
            WidgetSize::Sm,
            BaseState::new().with_disabled(opt.disabled),
            config,
            move || pick(value.clone()),
        )
        .key(format!("cb-opt-{idx}"))
    }))
    .gap(2.0);
    Element::column([
        Element::text_input(label, model.query.clone(), on_query),
        options,
    ])
    .gap(4.0)
}

/// Valid Gregorian calendar date used by [`CalendarModel`] and [`DatePickerModel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CalendarDate {
    year: i32,
    month: u8,
    day: u8,
}

impl CalendarDate {
    /// Constructs a validated Gregorian calendar date, rejecting invalid month/day/leap combinations.
    #[must_use]
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if year < 1 || year > 9999 || month < 1 || month > 12 || day < 1 {
            return None;
        }
        if day > days_in_month(year, month) {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Returns `(year, month, day)`.
    #[must_use]
    pub const fn ymd(self) -> (i32, u8, u8) {
        (self.year, self.month, self.day)
    }

    /// Formats as ISO-8601 `YYYY-MM-DD`.
    #[must_use]
    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Returns the exact number of days in `(year, month)` according to Gregorian leap-year rules.
#[must_use]
pub const fn days_in_month(year: i32, month: u8) -> u8 {
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    }
}

/// Base state for a monthly `Calendar` grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarModel {
    view_year: i32,
    view_month: u8,
    selected: Option<CalendarDate>,
}

impl CalendarModel {
    /// Creates a calendar positioned on `(year, month)`.
    #[must_use]
    pub fn new(year: i32, month: u8, selected: Option<CalendarDate>) -> Self {
        Self {
            view_year: year.clamp(1, 9999),
            view_month: month.clamp(1, 12),
            selected,
        }
    }

    /// Navigates to the next month.
    pub fn next_month(&mut self) {
        if self.view_month == 12 {
            self.view_month = 1;
            self.view_year = (self.view_year + 1).min(9999);
        } else {
            self.view_month += 1;
        }
    }

    /// Navigates to the previous month.
    pub fn prev_month(&mut self) {
        if self.view_month == 1 {
            self.view_month = 12;
            self.view_year = (self.view_year - 1).max(1);
        } else {
            self.view_month -= 1;
        }
    }

    /// Selects a valid day within the current viewed month.
    pub fn select_day(&mut self, day: u8) -> Option<CalendarDate> {
        let date = CalendarDate::new(self.view_year, self.view_month, day)?;
        self.selected = Some(date);
        Some(date)
    }

    /// Returns all days (`1..=days_in_month`) in the currently viewed month.
    #[must_use]
    pub fn days(&self) -> Vec<u8> {
        (1..=days_in_month(self.view_year, self.view_month)).collect()
    }

    /// Returns the currently selected date, if any.
    #[must_use]
    pub const fn selected(&self) -> Option<CalendarDate> {
        self.selected
    }

    /// Returns `(view_year, view_month)`.
    #[must_use]
    pub const fn view_ym(&self) -> (i32, u8) {
        (self.view_year, self.view_month)
    }
}

/// 计算公历 `year-month-1` 对应的星期索引（`0 = Sunday ..= 6 = Saturday`，Sakamoto 算法）。
fn first_weekday_sun0(year: i32, month: u8) -> usize {
    const TABLE: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let m = usize::from(month.clamp(1, 12));
    let y = if m < 3 { year - 1 } else { year };
    ((y + y / 4 - y / 100 + y / 400 + TABLE[m - 1] + 1).rem_euclid(7)) as usize
}

/// Renders a `Calendar` month view with weekday header and true first-day column alignment.
pub fn calendar_view(
    model: &CalendarModel,
    config: &UiConfig,
    on_select: impl Fn(u8) + 'static,
) -> Element {
    let cb = std::rc::Rc::new(on_select);
    let (year, month) = model.view_ym();
    let heading = Element::text(format!("{year:04}-{month:02}")).foreground_token(ColorToken::Text);
    let weekday_header = Element::row(["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"].into_iter().map(
        |wd| {
            Element::text(wd)
                .width(32.0)
                .foreground_token(ColorToken::TextSecondary)
        },
    ))
    .gap(2.0);
    let leading_blanks = first_weekday_sun0(year, month);
    let mut grid_cells: Vec<Option<u8>> = vec![None; leading_blanks];
    grid_cells.extend(model.days().into_iter().map(Some));
    let weeks: Vec<Element> = grid_cells
        .chunks(7)
        .enumerate()
        .map(|(row_idx, chunk)| {
            Element::row(chunk.iter().enumerate().map(|(col_idx, cell)| {
                match cell {
                    Some(day) => {
                        let day = *day;
                        let cb = std::rc::Rc::clone(&cb);
                        let active = model
                            .selected()
                            .is_some_and(|d| d.ymd() == (year, month, day));
                        button_view(
                            format!("{day:02}"),
                            if active {
                                Variant::Primary
                            } else {
                                Variant::Ghost
                            },
                            WidgetSize::Sm,
                            BaseState::new().with_selected(active),
                            config,
                            move || cb(day),
                        )
                        .width(32.0)
                        .key(format!("day-{day}"))
                    }
                    None => Element::column([])
                        .width(32.0)
                        .key(format!("blank-{row_idx}-{col_idx}")),
                }
            }))
            .key(format!("week-{row_idx}"))
            .gap(2.0)
        })
        .collect();
    let mut children = vec![heading, weekday_header];
    children.extend(weeks);
    Element::column(children)
        .padding(8.0)
        .gap(4.0)
        .radius(config.tokens().radius_md())
        .background_token(ColorToken::Surface)
}

/// Base state for a `DatePicker` combining an ISO text representation with a [`CalendarModel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatePickerModel {
    calendar: CalendarModel,
    open: bool,
}

impl DatePickerModel {
    /// Creates a date picker centered on `year/month`.
    #[must_use]
    pub fn new(year: i32, month: u8, selected: Option<CalendarDate>) -> Self {
        Self {
            calendar: CalendarModel::new(year, month, selected),
            open: false,
        }
    }

    /// Toggles popup calendar visibility.
    pub fn toggle_open(&mut self) {
        self.open = !self.open;
    }

    /// Selects `day` in the active month and closes the popup.
    pub fn pick_day(&mut self, day: u8) -> Option<CalendarDate> {
        let picked = self.calendar.select_day(day)?;
        self.open = false;
        Some(picked)
    }

    /// Returns the formatted ISO date string (`YYYY-MM-DD`) if a date is selected.
    #[must_use]
    pub fn formatted(&self) -> Option<String> {
        self.calendar.selected().map(CalendarDate::to_iso)
    }

    /// Returns a reference to the underlying [`CalendarModel`].
    #[must_use]
    pub const fn calendar(&self) -> &CalendarModel {
        &self.calendar
    }
}

/// Renders a `DatePicker` widget.
pub fn date_picker_view(
    model: &DatePickerModel,
    config: &UiConfig,
    on_toggle: impl Fn() + 'static,
    on_pick: impl Fn(u8) + 'static,
) -> Element {
    let label = model
        .formatted()
        .unwrap_or_else(|| config.text_resolved("select_date").into_owned());
    let mut children = vec![button_view(
        label,
        Variant::Secondary,
        WidgetSize::Md,
        BaseState::new().with_selected(model.open),
        config,
        on_toggle,
    )];
    if model.open {
        children.push(calendar_view(model.calendar(), config, on_pick));
    }
    Element::column(children).gap(4.0)
}

/// One tab header entry inside [`TabsModel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabItem {
    id: String,
    label: String,
    disabled: bool,
}

impl TabItem {
    /// Creates an enabled tab descriptor.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            disabled: false,
        }
    }

    /// Marks the tab disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Returns the tab identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the display label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
}

/// Base state for keyboard-navigable `Tabs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabsModel {
    tabs: Vec<TabItem>,
    active: usize,
}

impl TabsModel {
    /// Creates a tab model activating the first enabled tab at or after `active`.
    #[must_use]
    pub fn new(tabs: Vec<TabItem>, active: usize) -> Self {
        let initial = tabs
            .get(active)
            .filter(|t| !t.disabled)
            .map(|_| active)
            .or_else(|| tabs.iter().position(|t| !t.disabled))
            .unwrap_or(0);
        Self {
            tabs,
            active: initial,
        }
    }

    /// Activates tab `index` if enabled.
    pub fn activate(&mut self, index: usize) -> bool {
        if self.tabs.get(index).is_some_and(|t| !t.disabled) {
            self.active = index;
            return true;
        }
        false
    }

    /// Moves focus/selection to the next enabled tab (wrapping around).
    pub fn activate_next(&mut self) {
        let len = self.tabs.len();
        if len == 0 {
            return;
        }
        for offset in 1..=len {
            let idx = (self.active + offset) % len;
            if !self.tabs[idx].disabled {
                self.active = idx;
                return;
            }
        }
    }

    /// Returns the active tab index.
    #[must_use]
    pub const fn active(&self) -> usize {
        self.active
    }

    /// Returns the active tab id, if any.
    #[must_use]
    pub fn active_id(&self) -> Option<&str> {
        self.tabs.get(self.active).map(TabItem::id)
    }
}

/// Renders a `Tabs` header strip paired with the active `panel` element.
pub fn tabs_view(
    model: &TabsModel,
    panel: Element,
    config: &UiConfig,
    on_activate: impl Fn(usize) + 'static,
) -> Element {
    crate::components::widgets::navigation::pivot(model, panel, config, on_activate)
}

impl TabsModel {
    pub(super) fn entries(&self) -> impl Iterator<Item = (usize, &TabItem, bool)> {
        self.tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| (index, tab, index == self.active))
    }
}

impl TabItem {
    pub(super) const fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// Renders a single `Collapsible` disclosure section.
pub fn collapsible_view(
    title: &str,
    expanded: bool,
    body: Element,
    config: &UiConfig,
    on_toggle: impl Fn() + 'static,
) -> Element {
    let prefix = if expanded { "v" } else { ">" };
    let mut header = button_view(
        format!("{prefix} {title}"),
        Variant::Secondary,
        WidgetSize::Sm,
        BaseState::new().with_selected(expanded),
        config,
        on_toggle,
    )
    .accessibility_state(AccessibilityState::Expanded(expanded));
    header.accessibility.get_or_insert_with(Box::default).label = Some(Rc::from(title));
    let mut children = vec![header];
    if expanded {
        children.push(body);
    }
    Element::column(children).gap(4.0)
}

/// One section entry inside an [`AccordionModel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccordionItem {
    title: String,
    content: String,
    expanded: bool,
}

impl AccordionItem {
    /// Creates an accordion section.
    #[must_use]
    pub fn new(title: impl Into<String>, content: impl Into<String>, expanded: bool) -> Self {
        Self {
            title: title.into(),
            content: content.into(),
            expanded,
        }
    }

    /// Returns whether this section is expanded.
    #[must_use]
    pub const fn is_expanded(&self) -> bool {
        self.expanded
    }
}

/// Base state for single- or multi-expand `Accordion` sections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccordionModel {
    items: Vec<AccordionItem>,
    allow_multiple: bool,
}

impl AccordionModel {
    /// Creates an accordion model.
    #[must_use]
    pub fn new(items: Vec<AccordionItem>, allow_multiple: bool) -> Self {
        Self {
            items,
            allow_multiple,
        }
    }

    /// Toggles section `index`, collapsing siblings when `allow_multiple == false`.
    pub fn toggle(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        let target_next = !self.items[index].expanded;
        if !self.allow_multiple && target_next {
            for item in &mut self.items {
                item.expanded = false;
            }
        }
        self.items[index].expanded = target_next;
    }

    /// Returns all accordion sections.
    #[must_use]
    pub fn items(&self) -> &[AccordionItem] {
        &self.items
    }
}

/// Renders an `Accordion` widget.
pub fn accordion_view(
    model: &AccordionModel,
    config: &UiConfig,
    on_toggle: impl Fn(usize) + 'static,
) -> Element {
    let cb = std::rc::Rc::new(on_toggle);
    Element::column(model.items.iter().enumerate().map(|(idx, item)| {
        let cb = std::rc::Rc::clone(&cb);
        collapsible_view(
            &item.title,
            item.expanded,
            Element::text(item.content.clone())
                .padding(6.0)
                .background_token(ColorToken::Surface),
            config,
            move || cb(idx),
        )
        .key(format!("acc-{idx}"))
    }))
    .gap(6.0)
}
