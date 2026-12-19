//! `#[business_template(...)]` attribute macro for standardized service execution pipelines.

use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{FnArg, Ident, ImplItem, ImplItemFn, ItemImpl, LitBool, LitStr, Path, Token, Type};

struct TemplateArgs {
    input: Type,
    output: Type,
    error: Type,
    method: Option<LitStr>,
    log: bool,
    logger: Option<Path>,
    target: Option<LitStr>,
}

impl Parse for TemplateArgs {
    fn parse(stream: ParseStream<'_>) -> syn::Result<Self> {
        let mut input_ty: Option<Type> = None;
        let mut output_ty: Option<Type> = None;
        let mut error_ty: Option<Type> = None;
        let mut method: Option<LitStr> = None;
        let mut log = false;
        let mut logger: Option<Path> = None;
        let mut target: Option<LitStr> = None;

        while !stream.is_empty() {
            let key: Ident = stream.parse()?;
            let _eq: Token![=] = stream.parse()?;
            match key.to_string().as_str() {
                "input" => input_ty = Some(stream.parse()?),
                "output" => output_ty = Some(stream.parse()?),
                "error" => error_ty = Some(stream.parse()?),
                "method" => method = Some(stream.parse()?),
                "log" => {
                    let flag: LitBool = stream.parse()?;
                    log = flag.value;
                }
                "logger" | "log_path" => logger = Some(stream.parse()?),
                "target" => target = Some(stream.parse()?),
                other => {
                    return Err(syn::Error::new(
                        key.span(),
                        format!(
                            "unknown #[business_template] argument `{other}`; expected input, output, error, method, log, logger, or target"
                        ),
                    ));
                }
            }
            if stream.peek(Token![,]) {
                let _comma: Token![,] = stream.parse()?;
            } else if !stream.is_empty() {
                return Err(stream.error("expected `,` between #[business_template] arguments"));
            }
        }

        let input = input_ty.ok_or_else(|| {
            stream.error("missing required `input = Type` in #[business_template]")
        })?;
        let output = output_ty.ok_or_else(|| {
            stream.error("missing required `output = Type` in #[business_template]")
        })?;
        let error = error_ty.ok_or_else(|| {
            stream.error("missing required `error = Type` in #[business_template]")
        })?;

        Ok(Self {
            input,
            output,
            error,
            method,
            log,
            logger,
            target,
        })
    }
}

fn check_hook_signature(method: &ImplItemFn) -> syn::Result<()> {
    if method.sig.asyncness.is_some() {
        return Err(syn::Error::new(
            method.sig.asyncness.span(),
            "business_template hooks must be synchronous (async hooks are not supported)",
        ));
    }
    let valid_self = matches!(
        method.sig.inputs.first(),
        Some(FnArg::Receiver(recv)) if recv.reference.is_some() && recv.mutability.is_none()
    );
    if !valid_self {
        return Err(syn::Error::new(
            method.sig.inputs.span(),
            format!(
                "business_template hook `{}` must take `&self` as its first parameter",
                method.sig.ident
            ),
        ));
    }
    Ok(())
}

/// Expands `#[business_template(...)]` on an inherent `impl` block.
pub(crate) fn expand_business_template(
    attr: TokenStream,
    item: TokenStream,
) -> syn::Result<TokenStream> {
    let args: TemplateArgs = syn::parse2(attr)?;
    let mut item_impl: ItemImpl = syn::parse2(item)?;

    if item_impl.trait_.is_some() {
        return Err(syn::Error::new_spanned(
            &item_impl,
            "#[business_template] only supports inherent `impl` blocks, not trait implementations",
        ));
    }

    let method_name = args
        .method
        .as_ref()
        .map_or_else(|| String::from("execute"), LitStr::value);
    let method_span = args
        .method
        .as_ref()
        .map_or_else(|| item_impl.self_ty.span(), LitStr::span);
    let method_ident = format_ident!("{method_name}", span = method_span);
    let method_lit = LitStr::new(&method_name, method_span);

    let hook_names = [
        "validate", "before", "process", "after", "on_error", "finalize",
    ];
    let mut defined_hooks = HashSet::new();
    let mut process_vis = None;

    for impl_item in &item_impl.items {
        if let ImplItem::Fn(func) = impl_item {
            let ident_str = func.sig.ident.to_string();
            if ident_str == method_name {
                return Err(syn::Error::new(
                    func.sig.ident.span(),
                    format!(
                        "method `{method_name}` conflicts with the generated business_template entry point"
                    ),
                ));
            }
            if hook_names.contains(&ident_str.as_str()) {
                check_hook_signature(func)?;
                defined_hooks.insert(ident_str.clone());
                if ident_str == "process" {
                    process_vis = Some(func.vis.clone());
                }
            }
        }
    }

    let Some(vis) = process_vis else {
        return Err(syn::Error::new_spanned(
            &item_impl,
            "#[business_template] requires a `fn process(&self, input: &Input) -> Result<Output, Error>` method",
        ));
    };

    let input_ty = &args.input;
    let output_ty = &args.output;
    let error_ty = &args.error;

    if !defined_hooks.contains("validate") {
        item_impl.items.push(syn::parse_quote! {
            fn validate(&self, _input: &#input_ty) -> ::core::result::Result<(), #error_ty> {
                ::core::result::Result::Ok(())
            }
        });
    }
    if !defined_hooks.contains("before") {
        item_impl.items.push(syn::parse_quote! {
            fn before(&self, _input: &#input_ty) -> ::core::result::Result<(), #error_ty> {
                ::core::result::Result::Ok(())
            }
        });
    }
    if !defined_hooks.contains("after") {
        item_impl.items.push(syn::parse_quote! {
            fn after(&self, _input: &#input_ty, _output: &#output_ty) {}
        });
    }
    if !defined_hooks.contains("on_error") {
        item_impl.items.push(syn::parse_quote! {
            fn on_error(&self, _input: &#input_ty, _error: &#error_ty) {}
        });
    }
    if !defined_hooks.contains("finalize") {
        item_impl.items.push(syn::parse_quote! {
            fn finalize(&self, _input: &#input_ty) {}
        });
    }

    let logger_path: Path = args.logger.unwrap_or_else(|| syn::parse_quote!(apex::log));
    let target_lit = args
        .target
        .unwrap_or_else(|| LitStr::new("apex.template", method_span));

    let log_start = if args.log {
        quote! {
            #logger_path::debug!(target: #target_lit, template = #method_lit, "business template start");
        }
    } else {
        TokenStream::new()
    };
    let log_err = if args.log {
        quote! {
            #logger_path::error!(target: #target_lit, template = #method_lit, "business template failed");
        }
    } else {
        TokenStream::new()
    };
    let log_end = if args.log {
        quote! {
            #logger_path::debug!(target: #target_lit, template = #method_lit, "business template finished");
        }
    } else {
        TokenStream::new()
    };

    let doc = format!(
        "Executes the `{method_name}` business template pipeline (`validate -> before -> process -> after/on_error -> finalize`)."
    );

    item_impl.items.push(syn::parse_quote! {
        #[doc = #doc]
        #vis fn #method_ident(&self, input: &#input_ty) -> ::core::result::Result<#output_ty, #error_ty> {
            #log_start
            let __result = match self.validate(input).and_then(|()| self.before(input)) {
                ::core::result::Result::Ok(()) => match self.process(input) {
                    ::core::result::Result::Ok(__output) => {
                        self.after(input, &__output);
                        ::core::result::Result::Ok(__output)
                    }
                    ::core::result::Result::Err(__err) => {
                        #log_err
                        self.on_error(input, &__err);
                        ::core::result::Result::Err(__err)
                    }
                },
                ::core::result::Result::Err(__err) => {
                    #log_err
                    self.on_error(input, &__err);
                    ::core::result::Result::Err(__err)
                }
            };
            self.finalize(input);
            #log_end
            __result
        }
    });

    Ok(quote! { #item_impl })
}
