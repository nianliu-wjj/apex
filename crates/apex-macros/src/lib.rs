//! Compile-time procedural macros for project-agnostic Bean/Validation/Template boilerplate
//! and (under the default `ui` feature) Apex UI templates.

mod bean;
#[cfg(feature = "ui")]
mod component;
#[cfg(feature = "ui")]
mod optimize;
mod reflect;
#[cfg(feature = "ui")]
mod style;
#[cfg(feature = "ui")]
mod syntax;
mod template;
mod validate;
#[cfg(feature = "ui")]
mod view;

#[cfg(test)]
mod tests;

use proc_macro::TokenStream;
use syn::DeriveInput;

/// Internal entry point; use the `view!` re-export in the UI crate.
#[cfg(feature = "ui")]
#[doc(hidden)]
#[proc_macro]
pub fn __view(input: TokenStream) -> TokenStream {
    view::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Internal entry point; use the `style!` re-export in the UI crate.
#[cfg(feature = "ui")]
#[doc(hidden)]
#[proc_macro]
pub fn __style(input: TokenStream) -> TokenStream {
    style::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Turns a synchronous function accepting `Cx<'_>` and optional cloneable props
/// into a constructor for a retained component. It must return `IntoView`.
#[cfg(feature = "ui")]
#[proc_macro_attribute]
pub fn component(attribute: TokenStream, item: TokenStream) -> TokenStream {
    component::expand(attribute.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Implements the typed `Props` contract for a cloneable, owned input type.
#[cfg(feature = "ui")]
#[proc_macro_derive(Props)]
pub fn props(input: TokenStream) -> TokenStream {
    component::derive(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates read accessors (`field(&self) -> &T` or `is_field(&self) -> bool`).
///
/// Rejects enums and reserved method names at compile time:
///
/// ```compile_fail
/// use apex_macros::Getter;
/// #[derive(Getter)]
/// enum NotAStruct { A }
/// ```
///
/// ```compile_fail
/// use apex_macros::Getter;
/// #[derive(Getter)]
/// struct BadField { fmt: String }
/// ```
#[proc_macro_derive(Getter, attributes(apex, field))]
pub fn derive_getter(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_getter(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates mutating setters (`set_field(&mut self, value: T)`).
#[proc_macro_derive(Setter, attributes(apex, field))]
pub fn derive_setter(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_setter(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates `core::fmt::Display` (`Type { field: value }`), providing `ToString`.
#[proc_macro_derive(ToString, attributes(apex, field))]
pub fn derive_to_string(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_to_string(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates a zero-argument `new() -> Self` constructor using `Default::default()`.
#[proc_macro_derive(NoArgsConstructor, attributes(apex, field))]
pub fn derive_no_args_constructor(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_no_args(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates an all-arguments `with_all(...) -> Self` constructor.
#[proc_macro_derive(AllArgsConstructor, attributes(apex, field))]
pub fn derive_all_args_constructor(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_all_args(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Combines `Getter`, `Setter`, and `ToString`.
#[proc_macro_derive(Bean, attributes(apex, field))]
pub fn derive_bean(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_bean(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Combines `NoArgsConstructor` and `AllArgsConstructor`.
#[proc_macro_derive(Constructors, attributes(apex, field))]
pub fn derive_constructors(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_constructors(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Combines `Bean` (`Getter`, `Setter`, `ToString`) and `Constructors` (`new`, `with_all`).
#[proc_macro_derive(Data, attributes(apex, field))]
pub fn derive_data(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_data(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates `TypeBuilder`, fluent setters, `build()`, and `TypeBuilderError`.
///
/// Rejects reserved builder field names at compile time:
///
/// ```compile_fail
/// use apex_macros::Builder;
/// #[derive(Builder)]
/// struct BadBuilder { build: u32 }
/// ```
#[proc_macro_derive(Builder, attributes(apex, field))]
pub fn derive_builder(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    bean::expand_builder(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates JSR 303-inspired `validate(&self)` and violation error types.
///
/// Rejects invalid `not_null` on non-`Option` fields at compile time:
///
/// ```compile_fail
/// use apex_macros::Validate;
/// #[derive(Validate)]
/// struct InvalidRule {
///     #[validate(not_null)]
///     name: String,
/// }
/// ```
#[proc_macro_derive(Validate, attributes(validate))]
pub fn derive_validate(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    validate::expand_validate(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates a standardized business template execution method on an inherent `impl`.
///
/// Rejects async hooks and missing `process` implementations at compile time:
///
/// ```compile_fail
/// use apex_macros::business_template;
/// struct Svc;
/// #[business_template(input = u32, output = u32, error = ())]
/// impl Svc {
///     async fn process(&self, input: &u32) -> Result<u32, ()> { Ok(*input) }
/// }
/// ```
#[proc_macro_attribute]
pub fn business_template(attribute: TokenStream, item: TokenStream) -> TokenStream {
    template::expand_business_template(attribute.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates runtime-reflectable field metadata (`reflect_meta`) along with TypeScript and Python
/// `.pyi` stub generators for named structs.
#[proc_macro_derive(ReflectMeta)]
pub fn derive_reflect_meta(input: TokenStream) -> TokenStream {
    let parsed = syn::parse_macro_input!(input as DeriveInput);
    reflect::expand_reflect_meta(&parsed)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
