use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::{DeriveInput, FnArg, ItemFn, Result, ReturnType, parse_quote, parse2};

pub(crate) fn expand(attribute: TokenStream, input: TokenStream) -> Result<TokenStream> {
    let ItemFn {
        attrs,
        vis,
        mut sig,
        block,
    } = parse2(input)?;
    let name = sig.ident.clone();
    if !attribute.is_empty() {
        return Err(syn::Error::new_spanned(
            attribute,
            "`component` takes no arguments",
        ));
    }
    if sig.asyncness.is_some()
        || sig.constness.is_some()
        || sig.unsafety.is_some()
        || sig.abi.is_some()
        || !sig.generics.params.is_empty()
        || sig.generics.where_clause.is_some()
        || sig.variadic.is_some()
        || matches!(sig.output, ReturnType::Default)
    {
        return Err(syn::Error::new_spanned(
            sig,
            "expected a synchronous function returning `IntoView`",
        ));
    }
    let types = sig
        .inputs
        .iter()
        .map(|argument| match argument {
            FnArg::Typed(argument) => Ok(argument.ty.as_ref().clone()),
            FnArg::Receiver(_) => Err(syn::Error::new_spanned(
                argument,
                "a component cannot take `self`",
            )),
        })
        .collect::<Result<Vec<_>>>()?;
    let root = ui_crate(name.span())?;
    let props = Ident::new("__apex_props", Span::mixed_site());
    let cx = Ident::new("__apex_context", Span::mixed_site());
    let render = Ident::new("__apex_render", Span::mixed_site());
    let (arguments, values, validate) = match types.as_slice() {
        [_] => (quote!(), quote!(#cx), quote!()),
        [props_ty, _] => (
            quote!(#props: #props_ty),
            quote!(::core::clone::Clone::clone(&#props), #cx),
            {
                let check = Ident::new("__apex_check_props", Span::mixed_site());
                quote!(fn #check(_: &impl #root::Props) {} #check(&#props);)
            },
        ),
        _ => {
            return Err(syn::Error::new_spanned(
                sig,
                "expected `(cx: Cx<'_>)` or `(props: Props, cx: Cx<'_>)`",
            ));
        }
    };
    sig.ident = render.clone();
    Ok(quote! {
        #(#attrs)*
        #[allow(non_snake_case)]
        #vis fn #name(#arguments) -> #root::Element {
            #sig #block
            #validate
            #root::Element::component(move |#cx| #render(#values))
        }
    })
}

pub(crate) fn ui_crate(span: Span) -> Result<TokenStream> {
    for (package, own_crate) in [
        ("apex", "apex"),
        ("apex-ui", "apex"),
        ("apex-runtime", "apex_runtime"),
        ("apex-components", "apex_components"),
    ] {
        if let Ok(result) = crate_name(package) {
            let name = match result {
                FoundCrate::Itself => own_crate.to_owned(),
                // crates.io 发布名是 apex-ui，但库目标名（以及工作区依赖键）仍为 apex。
                FoundCrate::Name(name) if name == "apex_ui" => "apex".to_owned(),
                FoundCrate::Name(name) => name,
            };
            let alias = Ident::new(&name, span);
            return Ok(quote!(::#alias));
        }
    }
    Err(syn::Error::new(
        span,
        "add a direct dependency on `apex` / `apex-ui` (or legacy `apex-runtime` / `apex-components`)",
    ))
}

pub(crate) fn derive(input: TokenStream) -> Result<TokenStream> {
    let DeriveInput {
        ident,
        mut generics,
        ..
    } = parse2(input)?;
    let root = ui_crate(ident.span())?;
    generics
        .make_where_clause()
        .predicates
        .push(parse_quote!(Self: Clone + 'static));
    let (parameters, arguments, constraints) = generics.split_for_impl();
    Ok(quote!(impl #parameters #root::Props for #ident #arguments #constraints {}))
}
