/// Builds one typed [`Element`](crate::components::Element) from a declarative template.
///
/// Wrapping a Rust expression in `{ ... }` inserts a custom element, or supplies the
/// label of `Text`, `Button` or `TextInput`. A `for` child requires each generated element to have
/// a sibling-unique `key`; interpolated elements must supply their own keys.
///
/// ```
/// use apex::components::view;
/// let enabled = true;
/// let _ = view! {
///     Column(padding: 24, gap: 12) {
///         Text { "Apex" }
///         if enabled { Button(on_click: || {}) { "Add" } }
///         TextInput(value: "", on_change: |_value: String| {}) { "Name" }
///         for label in ["One", "Two"] {
///             Text(key: label) { { label } }
///         }
///     }
/// };
/// ```
///
/// Property types are checked by Rust:
///
/// ```compile_fail
/// # use apex::components::view;
/// let _ = view! { Text(font_size: "large") { "Apex" } };
/// ```
///
/// An unkeyed list fails at the template source:
///
/// ```compile_fail
/// # use apex::components::view;
/// let _ = view! { Column { for row in ["One"] { Text { { row } } } } };
/// ```
#[macro_export]
macro_rules! view {
    ($($input:tt)*) => {
        $crate::components::__view!($crate; $($input)*)
    };
}

/// Builds a typed style transformation with no runtime selector parsing.
///
/// ```
/// use apex::components::{style, view};
/// let _ = view! { Text(styled: style! { padding: 12; font_size: 18; }) { "Apex" } };
/// ```
///
/// Non-style props cannot be set from `style!`:
/// ```compile_fail
/// # use apex::components::style;
/// let _ = style! { key: "wrong"; };
/// ```
#[macro_export]
macro_rules! style {
    ($($input:tt)*) => {
        $crate::components::__style!($crate; $($input)*)
    };
}

/// Resolves a semantic design token path at compile time with zero runtime lookup overhead
/// (`docs/REQUIREMENTS.md` §7.1 / §9.6).
///
/// ```
/// use apex::components::{ColorToken, token};
/// assert_eq!(token!(color.primary), ColorToken::Action);
/// assert_eq!(token!(color.surface), ColorToken::Surface);
/// ```
#[macro_export]
macro_rules! token {
    (color.primary) => {
        $crate::components::ColorToken::Action
    };
    (color.on_primary) => {
        $crate::components::ColorToken::OnAction
    };
    (color.background) => {
        $crate::components::ColorToken::Canvas
    };
    (color.canvas) => {
        $crate::components::ColorToken::Canvas
    };
    (color.surface) => {
        $crate::components::ColorToken::Surface
    };
    (color.layer) => {
        $crate::components::ColorToken::Layer
    };
    (color.overlay) => {
        $crate::components::ColorToken::Overlay
    };
    (color.text) => {
        $crate::components::ColorToken::Text
    };
    (color.muted) => {
        $crate::components::ColorToken::TextSecondary
    };
    (color.subtle) => {
        $crate::components::ColorToken::Subtle
    };
    (color.selected) => {
        $crate::components::ColorToken::Selected
    };
    (color.border) => {
        $crate::components::ColorToken::Stroke
    };
    (color.divider) => {
        $crate::components::ColorToken::Divider
    };
    (color.focus) => {
        $crate::components::ColorToken::Focus
    };
    (color.danger) => {
        $crate::components::ColorToken::Danger
    };
    (color.warning) => {
        $crate::components::ColorToken::Warning
    };
    (color.success) => {
        $crate::components::ColorToken::Success
    };
    (color.info) => {
        $crate::components::ColorToken::Info
    };
}
