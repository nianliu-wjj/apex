use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::{Result, Token};

use crate::syntax::{Property, properties, with_crate};

pub(crate) fn expand(input: TokenStream) -> Result<TokenStream> {
    with_crate(input, |root, input| {
        let props = properties::<Token![;]>(input)?;
        for prop in &props {
            if !matches!(
                prop.name.to_string().as_str(),
                "background"
                    | "background_token"
                    | "foreground"
                    | "foreground_token"
                    | "font_size"
                    | "font_weight"
                    | "font_family"
                    | "italic"
                    | "tabular_numbers"
                    | "gap"
                    | "padding"
                    | "radius"
                    | "clip"
                    | "width"
                    | "height"
                    | "aspect_ratio"
                    | "sticky_top"
                    | "opacity"
                    | "elevation"
                    | "shadow"
                    | "inset_shadow"
                    | "cursor"
                    | "tab_index"
            ) {
                return Err(syn::Error::new(prop.name.span(), "unknown style property"));
            }
        }
        let target = Ident::new("__apex_target", Span::mixed_site());
        let setters = props.into_iter().map(Property::setter);
        Ok(quote!(move |#target: #root::Element| #target #(#setters)*))
    })
}
