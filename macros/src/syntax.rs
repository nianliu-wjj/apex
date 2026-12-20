use std::collections::HashSet;

use proc_macro2::{TokenStream, TokenTree};
use quote::{quote, quote_spanned};
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::{Expr, ExprLit, Ident, Lit, LitFloat, Result, Token};

pub(crate) fn with_crate(
    input: TokenStream,
    expand: impl FnOnce(&TokenStream, ParseStream<'_>) -> Result<TokenStream>,
) -> Result<TokenStream> {
    Parser::parse2(
        |input: ParseStream<'_>| {
            let mut root = TokenStream::new();
            while !input.peek(Token![;]) {
                root.extend([input.parse::<TokenTree>()?]);
            }
            input.parse::<Token![;]>()?;
            expand(&root, input)
        },
        input,
    )
}

pub(crate) struct Property {
    pub(crate) name: Ident,
    pub(crate) value: Expr,
}

pub(crate) fn properties<S: syn::parse::Parse>(input: ParseStream<'_>) -> Result<Vec<Property>> {
    let values = Punctuated::<Property, S>::parse_terminated(input)?;
    let mut names = HashSet::new();
    for value in &values {
        if !names.insert(&value.name) {
            return Err(syn::Error::new(value.name.span(), "duplicate property"));
        }
    }
    Ok(values.into_iter().collect())
}

impl syn::parse::Parse for Property {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let name = input.parse()?;
        input.parse::<Token![:]>()?;
        Ok(Self {
            name,
            value: input.parse()?,
        })
    }
}

impl Property {
    pub(crate) fn setter(self) -> TokenStream {
        let Self { name, value } = self;
        let value = match &value {
            Expr::Lit(ExprLit {
                lit: Lit::Int(n), ..
            }) if n.suffix().is_empty()
                && matches!(
                    name.to_string().as_str(),
                    "padding" | "gap" | "radius" | "font_size" | "width" | "height"
                ) =>
            {
                let number = LitFloat::new(&format!("{}.0", n.base10_digits()), n.span());
                quote!(#number)
            }
            _ => quote!(#value),
        };
        quote_spanned!(name.span()=> .#name(#value))
    }
}
