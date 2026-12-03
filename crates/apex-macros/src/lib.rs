//! Compile-time lowering for Apex UI templates.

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
