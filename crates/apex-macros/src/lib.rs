//! Compile-time lowering for Apex UI templates.

mod component;
mod style;
mod syntax;
mod view;

use proc_macro::TokenStream;

/// Internal entry point; use the `view!` re-export in the UI crate.
#[doc(hidden)]
#[proc_macro]
pub fn __view(input: TokenStream) -> TokenStream {
    view::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Internal entry point; use the `style!` re-export in the UI crate.
#[doc(hidden)]
#[proc_macro]
pub fn __style(input: TokenStream) -> TokenStream {
    style::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Turns a synchronous function accepting `Cx<'_>` and optional cloneable props
/// into a constructor for a retained component. It must return `IntoView`.
#[proc_macro_attribute]
pub fn component(attribute: TokenStream, item: TokenStream) -> TokenStream {
    component::expand(attribute.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Implements the typed `Props` contract for a cloneable, owned input type.
#[proc_macro_derive(Props)]
pub fn props(input: TokenStream) -> TokenStream {
    component::derive(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
