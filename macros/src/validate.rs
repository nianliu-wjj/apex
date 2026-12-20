//! JSR 303-inspired compile-time `#[derive(Validate)]` expansion.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::parse::Parser;
use syn::spanned::Spanned;
use syn::{
    Attribute, DeriveInput, Expr, ExprArray, GenericArgument, Lit, PathArguments, Token, Type,
    TypePath, TypeReference,
};

use crate::bean::named_fields;

#[derive(Debug)]
enum Rule {
    NotNull(Span),
    NotEmpty,
    IsNumber(Span),
    EnumStrings(Span, Vec<String>),
    EnumInts(Span, Vec<i128>),
    DateFormat(Span, DateFormatKind),
}

#[derive(Debug, Clone, Copy)]
enum DateFormatKind {
    DashDate,      // %Y-%m-%d
    SlashDate,     // %Y/%m/%d
    CompactDate,   // %Y%m%d
    SpaceDateTime, // %Y-%m-%d %H:%M:%S
    IsoDateTime,   // %Y-%m-%dT%H:%M:%S
}

impl DateFormatKind {
    fn parse(raw: &str, span: Span) -> syn::Result<Self> {
        match raw {
            "%Y-%m-%d" => Ok(Self::DashDate),
            "%Y/%m/%d" => Ok(Self::SlashDate),
            "%Y%m%d" => Ok(Self::CompactDate),
            "%Y-%m-%d %H:%M:%S" => Ok(Self::SpaceDateTime),
            "%Y-%m-%dT%H:%M:%S" => Ok(Self::IsoDateTime),
            _ => Err(syn::Error::new(
                span,
                format!(
                    "unsupported date_format `{raw}`; expected one of %Y-%m-%d, %Y/%m/%d, %Y%m%d, %Y-%m-%d %H:%M:%S, %Y-%m-%dT%H:%M:%S"
                ),
            )),
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::DashDate => "%Y-%m-%d",
            Self::SlashDate => "%Y/%m/%d",
            Self::CompactDate => "%Y%m%d",
            Self::SpaceDateTime => "%Y-%m-%d %H:%M:%S",
            Self::IsoDateTime => "%Y-%m-%dT%H:%M:%S",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypeCategory {
    StringLike,
    Int,
    Float,
    Other,
}

fn unwrap_option(ty: &Type) -> Option<&Type> {
    if let Type::Path(TypePath { qself: None, path }) = ty
        && let Some(segment) = path.segments.last()
        && segment.ident == "Option"
        && let PathArguments::AngleBracketed(args) = &segment.arguments
        && let Some(GenericArgument::Type(inner)) = args.args.first()
    {
        return Some(inner);
    }
    None
}

fn classify_type(ty: &Type) -> TypeCategory {
    match ty {
        Type::Reference(TypeReference { elem, .. }) => match elem.as_ref() {
            Type::Path(TypePath { qself: None, path }) if path.is_ident("str") => {
                TypeCategory::StringLike
            }
            other => classify_type(other),
        },
        Type::Path(TypePath { qself: None, path }) => {
            let Some(last) = path.segments.last() else {
                return TypeCategory::Other;
            };
            match last.ident.to_string().as_str() {
                "String" | "str" => TypeCategory::StringLike,
                "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64"
                | "u128" | "usize" => TypeCategory::Int,
                "f32" | "f64" => TypeCategory::Float,
                _ => TypeCategory::Other,
            }
        }
        _ => TypeCategory::Other,
    }
}

fn parse_validate_attrs(attrs: &[Attribute]) -> syn::Result<Vec<Rule>> {
    let mut rules = Vec::new();
    for attr in attrs {
        if !attr.path().is_ident("validate") {
            continue;
        }
        let nested_parser = |input: syn::parse::ParseStream<'_>| -> syn::Result<()> {
            while !input.is_empty() {
                let ident: syn::Ident = input.parse()?;
                let span = ident.span();
                match ident.to_string().as_str() {
                    "not_null" => rules.push(Rule::NotNull(span)),
                    "not_empty" => rules.push(Rule::NotEmpty),
                    "is_number" => rules.push(Rule::IsNumber(span)),
                    "date_format" => {
                        let _eq: Token![=] = input.parse()?;
                        let lit: syn::LitStr = input.parse()?;
                        let kind = DateFormatKind::parse(&lit.value(), lit.span())?;
                        rules.push(Rule::DateFormat(span, kind));
                    }
                    "is_enum" => {
                        let _eq: Token![=] = input.parse()?;
                        let array: ExprArray = input.parse()?;
                        if array.elems.is_empty() {
                            return Err(syn::Error::new(
                                array.span(),
                                "is_enum list must not be empty",
                            ));
                        }
                        let mut strings = Vec::new();
                        let mut ints = Vec::new();
                        for elem in &array.elems {
                            match elem {
                                Expr::Lit(expr_lit) => match &expr_lit.lit {
                                    Lit::Str(s) => strings.push(s.value()),
                                    Lit::Int(i) => ints.push(i.base10_parse::<i128>()?),
                                    other => {
                                        return Err(syn::Error::new_spanned(
                                            other,
                                            "is_enum only supports string or integer literals",
                                        ));
                                    }
                                },
                                other => {
                                    return Err(syn::Error::new_spanned(
                                        other,
                                        "is_enum only supports string or integer literals",
                                    ));
                                }
                            }
                        }
                        if !strings.is_empty() && !ints.is_empty() {
                            return Err(syn::Error::new(
                                array.span(),
                                "is_enum cannot mix string and integer literals",
                            ));
                        }
                        if !strings.is_empty() {
                            rules.push(Rule::EnumStrings(span, strings));
                        } else {
                            rules.push(Rule::EnumInts(span, ints));
                        }
                    }
                    other => {
                        return Err(syn::Error::new(
                            span,
                            format!(
                                "unknown #[validate(...)] rule `{other}`; expected not_null, not_empty, is_number, is_enum, or date_format"
                            ),
                        ));
                    }
                }
                if input.peek(Token![,]) {
                    let _comma: Token![,] = input.parse()?;
                } else if !input.is_empty() {
                    return Err(input.error("expected `,` between validation rules"));
                }
            }
            Ok(())
        };
        let list = attr.meta.require_list()?;
        nested_parser.parse2(list.tokens.clone())?;
    }
    Ok(rules)
}

fn date_validator_helper() -> TokenStream {
    quote! {
        fn __apex_parse_digits(bytes: &[u8], start: usize, len: usize) -> ::core::option::Option<u32> {
            let slice = bytes.get(start..start + len)?;
            let mut value: u32 = 0;
            for &b in slice {
                if !b.is_ascii_digit() {
                    return ::core::option::Option::None;
                }
                value = value.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
            }
            ::core::option::Option::Some(value)
        }

        fn __apex_valid_ymd(year: u32, month: u32, day: u32) -> bool {
            if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || day == 0 {
                return false;
            }
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            let max_day = match month {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 if leap => 29,
                2 => 28,
                _ => return false,
            };
            day <= max_day
        }

        fn __apex_valid_hms(hour: u32, minute: u32, second: u32) -> bool {
            hour <= 23 && minute <= 59 && second <= 59
        }

        fn __apex_valid_date_format(raw: &str, fmt: &str) -> bool {
            let b = raw.as_bytes();
            match fmt {
                "%Y-%m-%d" => {
                    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
                        return false;
                    }
                    let (Some(y), Some(m), Some(d)) = (
                        __apex_parse_digits(b, 0, 4),
                        __apex_parse_digits(b, 5, 2),
                        __apex_parse_digits(b, 8, 2),
                    ) else {
                        return false;
                    };
                    __apex_valid_ymd(y, m, d)
                }
                "%Y/%m/%d" => {
                    if b.len() != 10 || b[4] != b'/' || b[7] != b'/' {
                        return false;
                    }
                    let (Some(y), Some(m), Some(d)) = (
                        __apex_parse_digits(b, 0, 4),
                        __apex_parse_digits(b, 5, 2),
                        __apex_parse_digits(b, 8, 2),
                    ) else {
                        return false;
                    };
                    __apex_valid_ymd(y, m, d)
                }
                "%Y%m%d" => {
                    if b.len() != 8 {
                        return false;
                    }
                    let (Some(y), Some(m), Some(d)) = (
                        __apex_parse_digits(b, 0, 4),
                        __apex_parse_digits(b, 4, 2),
                        __apex_parse_digits(b, 6, 2),
                    ) else {
                        return false;
                    };
                    __apex_valid_ymd(y, m, d)
                }
                "%Y-%m-%d %H:%M:%S" | "%Y-%m-%dT%H:%M:%S" => {
                    let sep = if fmt == "%Y-%m-%dT%H:%M:%S" { b'T' } else { b' ' };
                    if b.len() != 19
                        || b[4] != b'-'
                        || b[7] != b'-'
                        || b[10] != sep
                        || b[13] != b':'
                        || b[16] != b':'
                    {
                        return false;
                    }
                    let (Some(y), Some(m), Some(d), Some(hh), Some(mm), Some(ss)) = (
                        __apex_parse_digits(b, 0, 4),
                        __apex_parse_digits(b, 5, 2),
                        __apex_parse_digits(b, 8, 2),
                        __apex_parse_digits(b, 11, 2),
                        __apex_parse_digits(b, 14, 2),
                        __apex_parse_digits(b, 17, 2),
                    ) else {
                        return false;
                    };
                    __apex_valid_ymd(y, m, d) && __apex_valid_hms(hh, mm, ss)
                }
                _ => false,
            }
        }
    }
}

/// Expands `#[derive(Validate)]`.
pub(crate) fn expand_validate(input: &DeriveInput) -> syn::Result<TokenStream> {
    let fields = named_fields(input, "Validate")?;
    let vis = &input.vis;
    let name = &input.ident;
    let error_ident = format_ident!("{name}ValidationError", span = name.span());
    let violation_ident = format_ident!("{name}ValidationViolation", span = name.span());
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let mut checks = Vec::new();
    let mut needs_date_helper = false;

    for field in fields {
        let rules = parse_validate_attrs(&field.attrs)?;
        if rules.is_empty() {
            continue;
        }
        let Some(field_ident) = &field.ident else {
            continue;
        };
        let field_name_raw = field_ident.to_string();
        let field_name = field_name_raw.strip_prefix("r#").unwrap_or(&field_name_raw);
        let option_inner = unwrap_option(&field.ty);
        let inner_ty = option_inner.unwrap_or(&field.ty);
        let category = classify_type(inner_ty);

        for rule in rules {
            match rule {
                Rule::NotNull(span) => {
                    if option_inner.is_none() {
                        return Err(syn::Error::new(
                            span,
                            "`not_null` can only be applied to `Option<T>` fields",
                        ));
                    }
                    checks.push(quote! {
                        if self.#field_ident.is_none() {
                            __violations.push(#violation_ident {
                                field: #field_name,
                                rule: "not_null",
                                message: ::std::string::String::from("字段不能为空"),
                            });
                        }
                    });
                }
                Rule::NotEmpty => {
                    if option_inner.is_some() {
                        checks.push(quote! {
                            if let ::core::option::Option::Some(__value) = &self.#field_ident {
                                if __value.is_empty() {
                                    __violations.push(#violation_ident {
                                        field: #field_name,
                                        rule: "not_empty",
                                        message: ::std::string::String::from("字段内容不能为空"),
                                    });
                                }
                            }
                        });
                    } else {
                        checks.push(quote! {
                            if self.#field_ident.is_empty() {
                                __violations.push(#violation_ident {
                                    field: #field_name,
                                    rule: "not_empty",
                                    message: ::std::string::String::from("字段内容不能为空"),
                                });
                            }
                        });
                    }
                }
                Rule::IsNumber(span) => match category {
                    TypeCategory::Int | TypeCategory::Float => {
                        // Numeric primitive types inherently satisfy `is_number`.
                    }
                    TypeCategory::StringLike => {
                        let check_expr = quote! {
                            let __text: &str = __value.as_ref();
                            let __parsed = __text.trim().parse::<f64>();
                            if !matches!(__parsed, ::core::result::Result::Ok(n) if n.is_finite()) {
                                __violations.push(#violation_ident {
                                    field: #field_name,
                                    rule: "is_number",
                                    message: ::std::string::String::from("字段必须为有效数字"),
                                });
                            }
                        };
                        if option_inner.is_some() {
                            checks.push(quote! {
                                if let ::core::option::Option::Some(__value) = &self.#field_ident {
                                    #check_expr
                                }
                            });
                        } else {
                            checks.push(quote! {
                                {
                                    let __value = &self.#field_ident;
                                    #check_expr
                                }
                            });
                        }
                    }
                    TypeCategory::Other => {
                        return Err(syn::Error::new(
                            span,
                            "`is_number` only supports `String`, `&str`, or primitive numeric fields",
                        ));
                    }
                },
                Rule::EnumStrings(span, allowed) => {
                    if category != TypeCategory::StringLike {
                        return Err(syn::Error::new(
                            span,
                            "string `is_enum` only supports `String` or `&str` fields",
                        ));
                    }
                    let joined = allowed.join(", ");
                    let msg = format!("字段值必须在允许列表中: [{joined}]");
                    let lits: Vec<syn::LitStr> =
                        allowed.iter().map(|s| syn::LitStr::new(s, span)).collect();
                    let check_expr = quote! {
                        let __text: &str = __value.as_ref();
                        if !matches!(__text, #(#lits)|*) {
                            __violations.push(#violation_ident {
                                field: #field_name,
                                rule: "is_enum",
                                message: ::std::string::String::from(#msg),
                            });
                        }
                    };
                    if option_inner.is_some() {
                        checks.push(quote! {
                            if let ::core::option::Option::Some(__value) = &self.#field_ident {
                                #check_expr
                            }
                        });
                    } else {
                        checks.push(quote! {
                            {
                                let __value = &self.#field_ident;
                                #check_expr
                            }
                        });
                    }
                }
                Rule::EnumInts(span, allowed) => {
                    if category != TypeCategory::Int {
                        return Err(syn::Error::new(
                            span,
                            "integer `is_enum` only supports integer fields",
                        ));
                    }
                    let joined = allowed
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    let msg = format!("字段值必须在允许列表中: [{joined}]");
                    let check_expr = quote! {
                        let __num: i128 = i128::from(*__value);
                        if !matches!(__num, #(#allowed)|*) {
                            __violations.push(#violation_ident {
                                field: #field_name,
                                rule: "is_enum",
                                message: ::std::string::String::from(#msg),
                            });
                        }
                    };
                    if option_inner.is_some() {
                        checks.push(quote! {
                            if let ::core::option::Option::Some(__value) = &self.#field_ident {
                                #check_expr
                            }
                        });
                    } else {
                        checks.push(quote! {
                            {
                                let __value = &self.#field_ident;
                                #check_expr
                            }
                        });
                    }
                }
                Rule::DateFormat(span, fmt_kind) => {
                    if category != TypeCategory::StringLike {
                        return Err(syn::Error::new(
                            span,
                            "`date_format` only supports `String` or `&str` fields",
                        ));
                    }
                    needs_date_helper = true;
                    let fmt_str = fmt_kind.as_str();
                    let msg = format!("字段不符合日期格式 {fmt_str}");
                    let check_expr = quote! {
                        let __text: &str = __value.as_ref();
                        if !__apex_valid_date_format(__text, #fmt_str) {
                            __violations.push(#violation_ident {
                                field: #field_name,
                                rule: "date_format",
                                message: ::std::string::String::from(#msg),
                            });
                        }
                    };
                    if option_inner.is_some() {
                        checks.push(quote! {
                            if let ::core::option::Option::Some(__value) = &self.#field_ident {
                                #check_expr
                            }
                        });
                    } else {
                        checks.push(quote! {
                            {
                                let __value = &self.#field_ident;
                                #check_expr
                            }
                        });
                    }
                }
            }
        }
    }

    let date_helper_tokens = if needs_date_helper {
        date_validator_helper()
    } else {
        TokenStream::new()
    };

    let error_doc = format!("Aggregated validation error returned by `{name}::validate()`.");
    let violation_doc = format!("Single field validation violation for `{name}`.");
    let method_doc =
        format!("Runs all declared validation rules on `{name}` without short-circuiting.");

    Ok(quote! {
        #[doc = #violation_doc]
        #[derive(Debug, Clone, PartialEq, Eq)]
        #vis struct #violation_ident {
            field: &'static str,
            rule: &'static str,
            message: ::std::string::String,
        }

        impl #violation_ident {
            /// Returns the name of the field that failed validation.
            #[must_use]
            pub fn field(&self) -> &'static str {
                self.field
            }

            /// Returns the rule name that triggered this violation.
            #[must_use]
            pub fn rule(&self) -> &'static str {
                self.rule
            }

            /// Returns the human-readable violation description.
            #[must_use]
            pub fn message(&self) -> &str {
                &self.message
            }
        }

        impl ::core::fmt::Display for #violation_ident {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                ::core::write!(f, "{}: {} ({})", self.field, self.message, self.rule)
            }
        }

        #[doc = #error_doc]
        #[derive(Debug, Clone, PartialEq, Eq)]
        #vis struct #error_ident {
            violations: ::std::vec::Vec<#violation_ident>,
        }

        impl #error_ident {
            /// Returns all collected validation violations.
            #[must_use]
            pub fn violations(&self) -> &[#violation_ident] {
                &self.violations
            }

            /// Returns true when no violations were recorded.
            #[must_use]
            pub fn is_empty(&self) -> bool {
                self.violations.is_empty()
            }
        }

        impl ::core::fmt::Display for #error_ident {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                for (index, item) in self.violations.iter().enumerate() {
                    if index > 0 {
                        ::core::write!(f, "; ")?;
                    }
                    ::core::fmt::Display::fmt(item, f)?;
                }
                ::core::result::Result::Ok(())
            }
        }

        impl ::std::error::Error for #error_ident {}

        impl #impl_generics #name #ty_generics #where_clause {
            #[doc = #method_doc]
            pub fn validate(&self) -> ::core::result::Result<(), #error_ident> {
                #date_helper_tokens
                let mut __violations = ::std::vec::Vec::new();
                #(#checks)*
                if __violations.is_empty() {
                    ::core::result::Result::Ok(())
                } else {
                    ::core::result::Result::Err(#error_ident {
                        violations: __violations,
                    })
                }
            }
        }
    })
}
