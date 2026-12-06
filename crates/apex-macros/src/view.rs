use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::parse::ParseStream;
use syn::{Expr, LitStr, Pat, Result, Token, braced, parenthesized, token};

use crate::optimize::{
    compute_patch_flags, fold_const_bool, is_const_literal, is_prunable_noop_prop,
};
use crate::syntax::{Property, properties, with_crate};

const MAX_DEPTH: u32 = 128;

pub(crate) fn expand(input: TokenStream) -> Result<TokenStream> {
    with_crate(input, |root, input| {
        let value = node(root, input, 1, false)?;
        let typed = Ident::new("__apex_view", Span::mixed_site());
        Ok(quote!({ let #typed: #root::Element = #value; #typed }))
    })
}

fn node(
    root: &TokenStream,
    input: ParseStream<'_>,
    depth: u32,
    keyed: bool,
) -> Result<TokenStream> {
    if depth > MAX_DEPTH {
        return Err(input.error("view exceeds 128 levels"));
    }
    if input.peek(token::Brace) {
        let body;
        braced!(body in input);
        let value = expression(&body)?;
        return Ok(quote!(#value));
    }
    let component: Ident = input.parse()?;
    let mut props = if input.peek(token::Paren) {
        let props;
        parenthesized!(props in input);
        properties::<Token![,]>(&props)?
    } else {
        Vec::new()
    };
    if keyed && !props.iter().any(|prop| prop.name == "key") {
        return Err(syn::Error::new(
            component.span(),
            "add `key: ...` to elements rendered by `for`",
        ));
    }
    let body;
    braced!(body in input);
    // shortcut: lower to retained descriptions; emit direct static bindings once compiled nodes exist.
    let node = match component.to_string().as_str() {
        "Row" | "Column" | "Stack" | "Scroll" => {
            let constructor = Ident::new(&component.to_string().to_lowercase(), component.span());
            let items = children(root, &body, depth, false)?;
            quote!(#root::Element::#constructor(#items))
        }
        "Text" => {
            let label = label(&body)?;
            quote!(#root::Element::text(#label))
        }
        "Button" => {
            let action = required(&mut props, &component, "on_click")?;
            let label = label(&body)?;
            quote!(#root::Element::button(#label, #action))
        }
        "TextInput" => {
            let value = required(&mut props, &component, "value")?;
            let change = required(&mut props, &component, "on_change")?;
            let label = label(&body)?;
            quote!(#root::Element::text_input(#label, #value, #change))
        }
        _ => {
            return Err(syn::Error::new(
                component.span(),
                "unknown view element; use `{ expression }` for a Rust component",
            ));
        }
    };
    // 编译期裁剪确定为无副作用的默认零值属性（如 padding: 0 / gap: 0 / radius: 0），并计算 PatchFlags 位掩码。
    let kept_props: Vec<Property> = props
        .into_iter()
        .filter(|prop| !is_prunable_noop_prop(&prop.name.to_string(), &prop.value))
        .collect();
    let dynamic_props = kept_props.iter().any(|prop| !is_const_literal(&prop.value));
    let _patch_flags = compute_patch_flags(
        matches!(
            component.to_string().as_str(),
            "Text" | "Button" | "TextInput"
        ),
        dynamic_props,
        matches!(
            component.to_string().as_str(),
            "Row" | "Column" | "Stack" | "Scroll"
        ),
    )
    .bits();
    let setters = kept_props.into_iter().map(Property::setter);
    Ok(quote!(#node #(#setters)*))
}

fn required(props: &mut Vec<Property>, component: &Ident, name: &str) -> Result<Expr> {
    let index = props
        .iter()
        .position(|prop| prop.name == name)
        .ok_or_else(|| {
            syn::Error::new(
                component.span(),
                format!("{component} requires `{name}: ...`"),
            )
        })?;
    Ok(props.remove(index).value)
}

fn label(input: ParseStream<'_>) -> Result<TokenStream> {
    if input.peek(token::Brace) {
        let inner;
        braced!(inner in input);
        let value = expression(&inner)?;
        if !input.is_empty() {
            return Err(input.error("expected a single text value"));
        }
        return Ok(quote!(#value));
    }
    let text: LitStr = input.parse()?;
    if !input.is_empty() {
        return Err(input.error("expected a single text value"));
    }
    Ok(quote!(#text))
}

fn expression(input: ParseStream<'_>) -> Result<Expr> {
    let value = input.parse()?;
    if !input.is_empty() {
        return Err(input.error("expected a single Rust expression"));
    }
    Ok(value)
}

fn children(
    root: &TokenStream,
    input: ParseStream<'_>,
    depth: u32,
    keyed: bool,
) -> Result<TokenStream> {
    let items = Ident::new("__apex_items", Span::mixed_site());
    let mut static_nodes = Vec::new();
    let mut statements = TokenStream::new();
    while !input.is_empty() {
        if input.peek(Token![if]) || input.peek(Token![for]) {
            let control = control(root, input, depth + 1, keyed, &items)?;
            statements.extend(quote!(#items.extend([#(#static_nodes),*]); #control));
            static_nodes.clear();
        } else {
            static_nodes.push(node(root, input, depth + 1, keyed)?);
        }
    }
    if statements.is_empty() {
        return Ok(quote!([#(#static_nodes),*]));
    }
    Ok(quote!({
        let mut #items = ::std::vec::Vec::new();
        #statements
        #items.extend([#(#static_nodes),*]);
        #items
    }))
}

fn control(
    root: &TokenStream,
    input: ParseStream<'_>,
    depth: u32,
    keyed: bool,
    items: &Ident,
) -> Result<TokenStream> {
    if depth > MAX_DEPTH {
        return Err(input.error("view exceeds 128 levels"));
    }
    let body;
    if input.peek(Token![if]) {
        input.parse::<Token![if]>()?;
        let condition = input.call(Expr::parse_without_eager_brace)?;
        braced!(body in input);
        let when_true = children(root, &body, depth, keyed)?;
        let when_false = if input.peek(Token![else]) {
            input.parse::<Token![else]>()?;
            let other;
            braced!(other in input);
            Some(children(root, &other, depth, keyed)?)
        } else {
            None
        };
        // 编译期折叠布尔字面量条件分支（if true / if false），避免无效分支进入产物。
        if let Some(const_cond) = fold_const_bool(&condition) {
            return Ok(if const_cond {
                quote!(#items.extend(#when_true);)
            } else if let Some(false_branch) = when_false {
                quote!(#items.extend(#false_branch);)
            } else {
                TokenStream::new()
            });
        }
        let otherwise = when_false
            .map(|branch| quote!(else { #items.extend(#branch); }))
            .unwrap_or_default();
        Ok(quote!(if #condition { #items.extend(#when_true); } #otherwise))
    } else {
        input.parse::<Token![for]>()?;
        let pat = input.call(Pat::parse_single)?;
        input.parse::<Token![in]>()?;
        let iter = input.call(Expr::parse_without_eager_brace)?;
        braced!(body in input);
        let value = children(root, &body, depth, true)?;
        Ok(quote!(for #pat in #iter { #items.extend(#value); }))
    }
}
