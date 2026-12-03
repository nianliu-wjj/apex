/// Builds one typed [`Element`](crate::Element) from a declarative template.
///
/// Wrapping a Rust expression in `{ ... }` inserts a custom element, or supplies the
/// label of `Text`, `Button` or `TextInput`. A `for` child requires each generated element to have
/// a sibling-unique `key`; interpolated elements must supply their own keys.
///
/// ```
/// use apex_components::view;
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
/// # use apex_components::view;
/// let _ = view! { Text(font_size: "large") { "Apex" } };
/// ```
///
/// An unkeyed list fails at the template source:
///
/// ```compile_fail
/// # use apex_components::view;
/// let _ = view! { Column { for row in ["One"] { Text { { row } } } } };
/// ```
#[macro_export]
macro_rules! view {
    ($($input:tt)*) => {
        $crate::__view!($crate; $($input)*)
    };
}

/// Builds a typed style transformation with no runtime selector parsing.
///
/// ```
/// use apex_components::{style, view};
/// let _ = view! { Text(styled: style! { padding: 12; font_size: 18; }) { "Apex" } };
/// ```
///
/// Non-style props cannot be set from `style!`:
/// ```compile_fail
/// # use apex_components::style;
/// let _ = style! { key: "wrong"; };
/// ```
#[macro_export]
macro_rules! style {
    ($($input:tt)*) => {
        $crate::__style!($crate; $($input)*)
    };
}
