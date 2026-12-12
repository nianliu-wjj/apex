//! Derive macros for Bean-style accessors, constructors, Display, and Builders.

use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Field, Fields, Ident, LitStr, Type, TypePath};

/// Parsed `#[apex(...)]` / `#[field(...)]` field options shared across Bean and Builder derives.
#[derive(Debug, Default)]
pub(crate) struct ApexFieldAttr {
    pub(crate) skip: bool,
    pub(crate) rename: Option<String>,
    pub(crate) default: bool,
}

pub(crate) fn parse_apex_attr(attrs: &[Attribute]) -> syn::Result<ApexFieldAttr> {
    let mut parsed = ApexFieldAttr::default();
    for attr in attrs {
        if !attr.path().is_ident("apex") && !attr.path().is_ident("field") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("skip") {
                parsed.skip = true;
                Ok(())
            } else if meta.path.is_ident("default") {
                parsed.default = true;
                Ok(())
            } else if meta.path.is_ident("rename") {
                let value: LitStr = meta.value()?.parse()?;
                parsed.rename = Some(value.value());
                Ok(())
            } else {
                Err(meta
                    .error("unsupported field attribute option; expected skip, rename, or default"))
            }
        })?;
    }
    Ok(parsed)
}

pub(crate) fn named_fields<'a>(
    input: &'a DeriveInput,
    macro_name: &str,
) -> syn::Result<Vec<&'a Field>> {
    match &input.data {
        Data::Struct(data_struct) => match &data_struct.fields {
            Fields::Named(named) => Ok(named.named.iter().collect()),
            _ => Err(syn::Error::new_spanned(
                input,
                format!("{macro_name} only supports structs with named fields"),
            )),
        },
        _ => Err(syn::Error::new_spanned(
            input,
            format!("{macro_name} only supports structs with named fields"),
        )),
    }
}

fn is_bool_type(ty: &Type) -> bool {
    if let Type::Path(TypePath { qself: None, path }) = ty {
        return path.is_ident("bool");
    }
    false
}

fn raw_stripped_name(ident: &Ident) -> String {
    let name = ident.to_string();
    name.strip_prefix("r#").unwrap_or(&name).to_owned()
}

/// Expands `#[derive(Getter)]`.
pub(crate) fn expand_getter(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = named_fields(input, "Getter")?;
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let mut seen_methods = HashSet::new();
    let mut methods = Vec::with_capacity(fields.len());

    for field in fields {
        let attr = parse_apex_attr(&field.attrs)?;
        if attr.skip {
            continue;
        }
        let Some(field_ident) = &field.ident else {
            continue;
        };
        let raw_name = raw_stripped_name(field_ident);
        if raw_name == "fmt" || raw_name == "to_string" {
            return Err(syn::Error::new(
                field_ident.span(),
                format!(
                    "Getter rejects field name `{raw_name}` to avoid shadowing standard methods"
                ),
            ));
        }
        let ty = &field.ty;
        let is_bool = is_bool_type(ty);
        let method_ident = if is_bool {
            if raw_name.starts_with("is_") {
                format_ident!("{raw_name}", span = field_ident.span())
            } else {
                format_ident!("is_{raw_name}", span = field_ident.span())
            }
        } else {
            field_ident.clone()
        };
        let method_key = raw_stripped_name(&method_ident);
        if !seen_methods.insert(method_key.clone()) {
            return Err(syn::Error::new(
                field_ident.span(),
                format!("duplicate generated getter method `{method_key}`"),
            ));
        }

        let doc = format!("Returns the `{raw_name}` field value.");
        if is_bool {
            methods.push(quote! {
                #[doc = #doc]
                #[must_use]
                pub fn #method_ident(&self) -> bool {
                    self.#field_ident
                }
            });
        } else {
            methods.push(quote! {
                #[doc = #doc]
                #[must_use]
                pub fn #method_ident(&self) -> &#ty {
                    &self.#field_ident
                }
            });
        }
    }

    Ok(quote! {
        impl #impl_generics #name #ty_generics #where_clause {
            #(#methods)*
        }
    })
}

/// Expands `#[derive(Setter)]`.
pub(crate) fn expand_setter(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = named_fields(input, "Setter")?;
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let mut methods = Vec::with_capacity(fields.len());
    for field in fields {
        let attr = parse_apex_attr(&field.attrs)?;
        if attr.skip {
            continue;
        }
        let Some(field_ident) = &field.ident else {
            continue;
        };
        let raw_name = raw_stripped_name(field_ident);
        let setter_ident = format_ident!("set_{raw_name}", span = field_ident.span());
        let ty = &field.ty;
        let doc = format!("Sets the `{raw_name}` field value.");
        methods.push(quote! {
            #[doc = #doc]
            pub fn #setter_ident(&mut self, value: #ty) {
                self.#field_ident = value;
            }
        });
    }

    Ok(quote! {
        impl #impl_generics #name #ty_generics #where_clause {
            #(#methods)*
        }
    })
}

/// Expands `#[derive(ToString)]` by generating `core::fmt::Display`.
pub(crate) fn expand_to_string(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = named_fields(input, "ToString")?;
    let name = &input.ident;
    let name_str = name.to_string();
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let mut writes = Vec::new();
    let mut visible_index = 0usize;
    for field in fields {
        let attr = parse_apex_attr(&field.attrs)?;
        if attr.skip {
            continue;
        }
        let Some(field_ident) = &field.ident else {
            continue;
        };
        let label = attr
            .rename
            .unwrap_or_else(|| raw_stripped_name(field_ident));
        let prefix = if visible_index == 0 { " " } else { ", " };
        visible_index += 1;
        writes.push(quote! {
            ::core::write!(f, "{}{}: {}", #prefix, #label, self.#field_ident)?;
        });
    }

    let body = if visible_index == 0 {
        quote! {
            ::core::write!(f, "{} {{}}", #name_str)
        }
    } else {
        quote! {
            ::core::write!(f, "{} {{", #name_str)?;
            #(#writes)*
            ::core::write!(f, " }}")
        }
    };

    Ok(quote! {
        impl #impl_generics ::core::fmt::Display for #name #ty_generics #where_clause {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                #body
            }
        }
    })
}

/// Expands `#[derive(NoArgsConstructor)]`.
pub(crate) fn expand_no_args(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = named_fields(input, "NoArgsConstructor")?;
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let inits = fields.iter().filter_map(|field| {
        let ident = field.ident.as_ref()?;
        Some(quote! { #ident: ::core::default::Default::default() })
    });
    let doc = format!("Creates a `{name}` with all fields initialized via `Default::default()`.");

    Ok(quote! {
        impl #impl_generics #name #ty_generics #where_clause {
            #[doc = #doc]
            #[must_use]
            pub fn new() -> Self {
                Self {
                    #(#inits,)*
                }
            }
        }
    })
}

/// Expands `#[derive(AllArgsConstructor)]`.
pub(crate) fn expand_all_args(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = named_fields(input, "AllArgsConstructor")?;
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let mut params = Vec::with_capacity(fields.len());
    let mut assign = Vec::with_capacity(fields.len());
    for field in fields {
        let Some(ident) = &field.ident else {
            continue;
        };
        let ty = &field.ty;
        params.push(quote! { #ident: #ty });
        assign.push(quote! { #ident });
    }
    let doc = format!("Creates a `{name}` from all field values in declaration order.");

    Ok(quote! {
        impl #impl_generics #name #ty_generics #where_clause {
            #[doc = #doc]
            #[must_use]
            #[allow(clippy::too_many_arguments)]
            pub fn with_all(#(#params),*) -> Self {
                Self {
                    #(#assign,)*
                }
            }
        }
    })
}

/// Expands `#[derive(Bean)]` (`Getter` + `Setter` + `ToString`).
pub(crate) fn expand_bean(input: &DeriveInput) -> syn::Result<TokenStream> {
    let g = expand_getter(input)?;
    let s = expand_setter(input)?;
    let t = expand_to_string(input)?;
    Ok(quote! { #g #s #t })
}

/// Expands `#[derive(Constructors)]` (`NoArgsConstructor` + `AllArgsConstructor`).
pub(crate) fn expand_constructors(input: &DeriveInput) -> syn::Result<TokenStream> {
    let n = expand_no_args(input)?;
    let a = expand_all_args(input)?;
    Ok(quote! { #n #a })
}

/// Expands `#[derive(Data)]` (`Bean` + `Constructors`).
pub(crate) fn expand_data(input: &DeriveInput) -> syn::Result<TokenStream> {
    let b = expand_bean(input)?;
    let c = expand_constructors(input)?;
    Ok(quote! { #b #c })
}

/// Expands `#[derive(Builder)]`.
pub(crate) fn expand_builder(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = named_fields(input, "Builder")?;
    let vis = &input.vis;
    let name = &input.ident;
    let builder_ident = format_ident!("{name}Builder", span = name.span());
    let error_ident = format_ident!("{name}BuilderError", span = name.span());
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let mut seen_names = HashSet::new();
    let mut builder_fields = Vec::with_capacity(fields.len());
    let mut default_inits = Vec::with_capacity(fields.len());
    let mut setter_methods = Vec::with_capacity(fields.len());
    let mut missing_checks = Vec::with_capacity(fields.len());
    let mut extract_fields = Vec::with_capacity(fields.len());

    for field in fields {
        let attr = parse_apex_attr(&field.attrs)?;
        let Some(field_ident) = &field.ident else {
            continue;
        };
        let raw_name = raw_stripped_name(field_ident);
        if raw_name == "build" || raw_name == "default" {
            return Err(syn::Error::new(
                field_ident.span(),
                format!(
                    "Builder rejects field name `{raw_name}` because it conflicts with generated methods"
                ),
            ));
        }
        if !seen_names.insert(raw_name.clone()) {
            return Err(syn::Error::new(
                field_ident.span(),
                format!("duplicate normalized builder field name `{raw_name}`"),
            ));
        }

        let ty = &field.ty;
        let label = attr.rename.unwrap_or_else(|| raw_name.clone());
        let setter_doc = format!("Sets the `{raw_name}` field on the builder.");

        builder_fields.push(quote! { #field_ident: ::core::option::Option<#ty> });
        default_inits.push(quote! { #field_ident: ::core::option::Option::None });
        setter_methods.push(quote! {
            #[doc = #setter_doc]
            #[must_use]
            pub fn #field_ident(mut self, value: #ty) -> Self {
                self.#field_ident = ::core::option::Option::Some(value);
                self
            }
        });

        if attr.default {
            extract_fields.push(quote! {
                #field_ident: self.#field_ident.unwrap_or_else(::core::default::Default::default)
            });
        } else {
            missing_checks.push(quote! {
                if self.#field_ident.is_none() {
                    __missing.push(#label);
                }
            });
            extract_fields.push(quote! {
                #field_ident: match self.#field_ident {
                    ::core::option::Option::Some(value) => value,
                    ::core::option::Option::None => return ::core::result::Result::Err(#error_ident { missing: __missing }),
                }
            });
        }
    }

    let builder_doc = format!("Fluent builder for `{name}`.");
    let error_doc = format!("Error returned when required fields of `{name}` were not set.");
    let entry_doc = format!("Creates a new `{builder_ident}`.");
    let build_doc = format!("Validates required fields and constructs `{name}`.");

    Ok(quote! {
        #[doc = #error_doc]
        #[derive(Debug, Clone, PartialEq, Eq)]
        #vis struct #error_ident {
            missing: ::std::vec::Vec<&'static str>,
        }

        impl #error_ident {
            /// Returns the missing required field labels in declaration order.
            #[must_use]
            pub fn missing(&self) -> &[&'static str] {
                &self.missing
            }
        }

        impl ::core::fmt::Display for #error_ident {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                ::core::write!(f, "missing required fields for {}: {}", stringify!(#name), self.missing.join(", "))
            }
        }

        impl ::std::error::Error for #error_ident {}

        #[doc = #builder_doc]
        #[derive(Debug)]
        #vis struct #builder_ident #impl_generics #where_clause {
            #(#builder_fields,)*
        }

        impl #impl_generics ::core::default::Default for #builder_ident #ty_generics #where_clause {
            fn default() -> Self {
                Self {
                    #(#default_inits,)*
                }
            }
        }

        impl #impl_generics #name #ty_generics #where_clause {
            #[doc = #entry_doc]
            #[must_use]
            pub fn builder() -> #builder_ident #ty_generics {
                #builder_ident::default()
            }
        }

        impl #impl_generics #builder_ident #ty_generics #where_clause {
            #(#setter_methods)*

            #[doc = #build_doc]
            pub fn build(self) -> ::core::result::Result<#name #ty_generics, #error_ident> {
                let mut __missing = ::std::vec::Vec::new();
                #(#missing_checks)*
                if !__missing.is_empty() {
                    return ::core::result::Result::Err(#error_ident { missing: __missing });
                }
                ::core::result::Result::Ok(#name {
                    #(#extract_fields,)*
                })
            }
        }
    })
}

#[cfg(test)]
#[path = "bean_tests.rs"]
mod tests;
