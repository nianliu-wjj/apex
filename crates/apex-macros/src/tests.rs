//! Expansion and diagnostic coverage grouped by procedural macro module.

mod bean {
    use crate::bean::*;
    use syn::{DeriveInput, parse_quote};

    #[test]
    fn all_derives_accept_empty_and_generic_named_structs() -> syn::Result<()> {
        for input in [
            parse_quote!(
                struct Empty {}
            ),
            parse_quote!(
                struct Input<T: Default> {
                    value: T,
                    enabled: bool,
                    is_ready: bool,
                    r#type: String,
                }
            ),
            parse_quote!(
                struct Input {
                    #[field(skip, default, rename = "hidden")]
                    secret: String,
                    value: u32,
                }
            ),
        ] {
            let input: DeriveInput = input;
            for expand in [
                expand_getter,
                expand_setter,
                expand_to_string,
                expand_no_args,
                expand_all_args,
                expand_bean,
                expand_constructors,
                expand_data,
                expand_builder,
            ] {
                let output = expand(&input)?;
                let _: syn::File = syn::parse2(output)?;
            }
        }
        Ok(())
    }

    #[test]
    fn accessors_preserve_raw_names_boolean_convention_and_skipped_fields() -> syn::Result<()> {
        let input = parse_quote!(
            struct Input {
                enabled: bool,
                is_ready: bool,
                r#type: String,
                #[apex(skip)]
                secret: String,
            }
        );
        let getters = expand_getter(&input)?.to_string();
        assert!(getters.contains("fn is_enabled"));
        assert!(getters.contains("fn is_ready"));
        assert!(getters.contains("fn r#type"));
        assert!(!getters.contains("fn secret"));
        let setters = expand_setter(&input)?.to_string();
        assert!(setters.contains("fn set_type"));
        assert!(!setters.contains("fn set_secret"));
        Ok(())
    }

    #[test]
    fn field_attributes_ignore_unrelated_metadata_and_combine_aliases() -> syn::Result<()> {
        let input: DeriveInput = parse_quote!(
            struct Input {
                #[doc = "value"]
                #[apex(skip)]
                #[field(default, rename = "alias")]
                value: String,
            }
        );
        let fields = named_fields(&input, "test")?;
        let options = parse_apex_attr(&fields[0].attrs)?;
        assert!(options.skip && options.default);
        assert_eq!(options.rename.as_deref(), Some("alias"));
        Ok(())
    }

    #[test]
    fn all_derives_reject_non_named_structs() {
        for input in [
            parse_quote!(
                enum Input {
                    A,
                }
            ),
            parse_quote!(
                struct Input;
            ),
            parse_quote!(
                struct Input(u32);
            ),
            parse_quote!(union Input { value: u32 }),
        ] {
            for expand in [
                expand_getter,
                expand_setter,
                expand_to_string,
                expand_no_args,
                expand_all_args,
                expand_bean,
                expand_constructors,
                expand_data,
                expand_builder,
            ] {
                assert!(
                    matches!(expand(&input), Err(error) if error.to_string().contains("named fields"))
                );
            }
        }
    }

    #[test]
    fn getter_and_builder_reject_reserved_names() -> syn::Result<()> {
        for name in ["fmt", "to_string"] {
            let input: DeriveInput = syn::parse_str(&format!("struct Input {{ {name}: u32 }}"))?;
            assert!(
                matches!(expand_getter(&input), Err(error) if error.to_string().contains(name))
            );
        }
        for name in ["build", "default"] {
            let input: DeriveInput = syn::parse_str(&format!("struct Input {{ {name}: u32 }}"))?;
            assert!(
                matches!(expand_builder(&input), Err(error) if error.to_string().contains(name))
            );
        }
        Ok(())
    }
}

mod validate {
    use crate::validate::expand_validate;
    use syn::{DeriveInput, parse_quote};

    #[test]
    fn every_rule_expands_for_optional_and_required_values() -> syn::Result<()> {
        let input = parse_quote! {
            struct Input<'a> {
                ignored: bool,
                #[validate(not_empty)] text: String,
                #[validate(not_null, not_empty, is_number, is_enum = ["1", "2"])] optional: Option<String>,
                #[validate(is_number)] number: i64,
                #[validate(is_number)] float: f64,
                #[validate(is_enum = [1, 2])] integer: u8,
                #[validate(is_enum = [1, 2])] optional_integer: Option<u32>,
                #[validate(is_enum = ["yes", "no"])] borrowed: &'a str,
                #[validate(is_number)] optional_borrowed: Option<&'a str>,
                #[validate(date_format = "%Y-%m-%d")] date: String,
                #[validate(date_format = "%Y/%m/%d")] optional_date: Option<String>,
                #[validate(date_format = "%Y%m%d")] compact: String,
                #[validate(date_format = "%Y-%m-%d %H:%M:%S")] datetime: String,
                #[validate(date_format = "%Y-%m-%dT%H:%M:%S")] iso: String,
            }
        };
        let output = expand_validate(&input)?;
        let text = output.to_string();
        assert!(text.contains("__apex_valid_date_format"));
        assert!(text.contains("is_finite"));
        assert!(text.contains("InputValidationViolation"));
        let _: syn::File = syn::parse2(output)?;
        Ok(())
    }

    #[test]
    fn invalid_rules_report_the_specific_contract() -> syn::Result<()> {
        for (rule, ty, message) in [
            ("not_null", "String", "Option"),
            ("is_number", "bool", "only supports"),
            ("is_enum = [\"a\"]", "u32", "string `is_enum`"),
            ("is_enum = [1]", "String", "integer `is_enum`"),
            ("date_format = \"%Y-%m-%d\"", "u32", "only supports"),
            (
                "date_format = \"%d-%m-%Y\"",
                "String",
                "unsupported date_format",
            ),
            ("is_enum = []", "String", "must not be empty"),
            ("is_enum = [true]", "String", "literals"),
            ("is_enum = [value]", "String", "literals"),
            ("is_enum = [\"a\", 1]", "String", "cannot mix"),
            ("unknown", "String", "unknown"),
            ("not_empty is_number", "String", "expected `,`"),
        ] {
            let input: DeriveInput = syn::parse_str(&format!(
                "struct Input {{ #[validate({rule})] value: {ty} }}"
            ))?;
            assert!(
                matches!(expand_validate(&input), Err(error) if error.to_string().contains(message)),
                "{rule}: {ty}"
            );
        }
        Ok(())
    }

    #[test]
    fn empty_validation_has_no_date_helpers_and_non_structs_are_rejected() -> syn::Result<()> {
        let empty = parse_quote!(
            struct Empty {}
        );
        assert!(
            !expand_validate(&empty)?
                .to_string()
                .contains("__apex_valid_date_format")
        );
        assert!(
            expand_validate(&parse_quote!(
                enum Input {
                    A,
                }
            ))
            .is_err()
        );
        assert!(
            expand_validate(&parse_quote!(
                struct Input(u32);
            ))
            .is_err()
        );
        Ok(())
    }
}

mod template {
    use crate::template::expand_business_template;
    use quote::quote;

    #[test]
    fn missing_hooks_are_generated_with_default_or_custom_entrypoint() -> syn::Result<()> {
        for attributes in [
            quote!(input = u32, output = u32, error = ()),
            quote!(
                input = u32,
                output = u32,
                error = (),
                method = "run",
                log = true,
                log_path = my_log,
                target = "service"
            ),
        ] {
            let output = expand_business_template(
                attributes,
                quote!(impl Service { const VERSION: u32 = 1; pub fn process(&self, value: &u32) -> Result<u32, ()> { Ok(*value) } }),
            )?;
            let text = output.to_string();
            for hook in ["validate", "before", "after", "on_error", "finalize"] {
                assert!(text.contains(&format!("fn {hook}")));
            }
            let _: syn::File = syn::parse2(output)?;
        }
        Ok(())
    }

    #[test]
    fn arguments_and_hook_contracts_reject_invalid_templates() {
        let valid = quote!(impl Service { fn process(&self, value: &u32) -> Result<u32, ()> { Ok(*value) } });
        for (attributes, message) in [
            (quote!(), "input"),
            (quote!(input = u32), "output"),
            (quote!(input = u32, output = u32), "error"),
            (quote!(input = u32 output = u32), "expected `,`"),
            (quote!(unknown = u32), "unknown"),
        ] {
            assert!(
                matches!(expand_business_template(attributes, valid.clone()), Err(error) if error.to_string().contains(message))
            );
        }
        let attributes = quote!(input = u32, output = u32, error = ());
        for (item, message) in [
            (quote!(impl SomeTrait for Service {}), "inherent"),
            (quote!(impl Service {}), "requires"),
            (quote!(impl Service { fn execute(&self) {} }), "conflicts"),
            (
                quote!(impl Service { async fn process(&self, value: &u32) {} }),
                "synchronous",
            ),
            (
                quote!(impl Service { fn process(&mut self, value: &u32) {} }),
                "&self",
            ),
            (quote!(impl Service { fn process(value: &u32) {} }), "&self"),
        ] {
            assert!(
                matches!(expand_business_template(attributes.clone(), item), Err(error) if error.to_string().contains(message))
            );
        }
    }
}

#[cfg(feature = "ui")]
mod style {
    use crate::style::expand;
    use quote::quote;

    #[test]
    fn supported_style_properties_and_numeric_literals_expand() -> syn::Result<()> {
        let output = expand(
            quote!(::apex_components; background: color; background_token: token; foreground: color; foreground_token: token; font_size: 12; font_family: "sans"; gap: 4; padding: 8; radius: 6; clip: true; width: 100; height: 50.5;),
        )?;
        let text = output.to_string();
        assert!(text.contains("padding (8.0)"));
        assert!(text.contains("height (50.5)"));
        let _: syn::Expr = syn::parse2(output)?;
        assert!(expand(quote!(::apex_components;)).is_ok());
        Ok(())
    }

    #[test]
    fn invalid_and_duplicate_properties_fail_instead_of_being_ignored() {
        assert!(
            matches!(expand(quote!(::apex_components; definitely_not_a_style: 1;)), Err(error) if error.to_string().contains("unknown style property"))
        );
        assert!(
            matches!(expand(quote!(::apex_components; padding: 1; padding: 2;)), Err(error) if error.to_string().contains("duplicate property"))
        );
        // `opacity` 已进入样式白名单，应正常展开。
        assert!(expand(quote!(::apex_components; opacity: 0.5;)).is_ok());
        assert!(expand(quote!(::apex_components padding: 1)).is_err());
    }
}

#[cfg(feature = "ui")]
mod view {
    use crate::view::expand;
    use quote::quote;

    #[test]
    fn elements_expressions_and_control_flow_expand_to_valid_rust() -> syn::Result<()> {
        let output = expand(quote!(::apex_components;
            Column(padding: 8) {
                Text { "title" }
                Row { Button(on_click: || {}) { { label } } }
                Stack { Scroll { TextInput(value: value, on_change: |_| {}) { "input" } } }
                if active { Text { "yes" } } else { Text { "no" } }
                if visible { { custom() } }
                for item in items { Text(key: item) { { item } } }
                Text { "end" }
            }
        ))?;
        let _: syn::Expr = syn::parse2(output)?;
        assert!(expand(quote!(::apex_components; { custom() })).is_ok());
        Ok(())
    }

    #[test]
    fn invalid_views_emit_actionable_diagnostics() {
        for (input, message) in [
            (
                quote!(::apex_components; Missing {}),
                "unknown view element",
            ),
            (quote!(::apex_components; Button { "go" }), "on_click"),
            (
                quote!(::apex_components; TextInput(on_change: |_| {}) { "input" }),
                "value",
            ),
            (
                quote!(::apex_components; TextInput(value: "") { "input" }),
                "on_change",
            ),
            (
                quote!(::apex_components; Text { "a" "b" }),
                "single text value",
            ),
            (
                quote!(::apex_components; Text { { value } "other" }),
                "single text value",
            ),
            (
                quote!(::apex_components; { one two }),
                "single Rust expression",
            ),
            (
                quote!(::apex_components; Column { for item in items { Text { "value" } } }),
                "key",
            ),
        ] {
            assert!(matches!(expand(input), Err(error) if error.to_string().contains(message)));
        }
    }

    #[test]
    fn nesting_limit_accepts_128_levels_and_rejects_129() -> syn::Result<()> {
        let mut value = quote!(Text { "leaf" });
        for _ in 1..128 {
            value = quote!(Column { #value });
        }
        assert!(expand(quote!(::apex_components; #value)).is_ok());
        value = quote!(Column { #value });
        assert!(
            matches!(expand(quote!(::apex_components; #value)), Err(error) if error.to_string().contains("128"))
        );
        Ok(())
    }
}

#[cfg(feature = "ui")]
mod component {
    use crate::component::{derive, expand, ui_crate};
    use proc_macro2::Span;
    use quote::quote;

    #[test]
    fn component_rejects_arguments_and_unsupported_function_forms() {
        assert!(
            matches!(expand(quote!(option), quote!(fn View(cx: Cx<'_>) -> Element {})), Err(error) if error.to_string().contains("takes no arguments"))
        );
        for input in [
            quote!(
                async fn View(cx: Cx<'_>) -> Element {}
            ),
            quote!(
                const fn View(cx: Cx<'_>) -> Element {}
            ),
            quote!(
                unsafe fn View(cx: Cx<'_>) -> Element {}
            ),
            quote!(
                extern "C" fn View(cx: Cx<'_>) -> Element {}
            ),
            quote!(
                fn View<T>(cx: Cx<'_>) -> Element {}
            ),
            quote!(
                fn View(cx: Cx<'_>) -> Element
                where
                    X: Clone,
                {
                }
            ),
            quote!(
                fn View(cx: Cx<'_>) {}
            ),
            quote!(
                fn View(&self) -> Element {}
            ),
        ] {
            assert!(expand(quote!(), input).is_err());
        }
    }

    #[test]
    fn malformed_items_receivers_and_variadics_emit_specific_diagnostics() {
        assert!(
            expand(
                quote!(),
                quote!(
                    struct View;
                )
            )
            .is_err()
        );
        assert!(
            derive(quote!(
                fn View() {}
            ))
            .is_err()
        );
        assert!(matches!(
            expand(quote!(), quote!(fn View(&self) -> Element {})),
            Err(error) if error.to_string().contains("cannot take `self`")
        ));
        assert!(matches!(
            expand(quote!(), quote!(fn View(cx: Cx<'_>, ...) -> Element {})),
            Err(error) if error.to_string().contains("synchronous function returning `IntoView`")
        ));
    }

    #[test]
    fn consumer_with_apex_dependency_resolves_component_and_props_root() {
        // 合并后组件/运行时统一由 `apex` 暴露，`ui_crate` 优先解析 `apex` 并生成 `::apex` 根路径。
        let result = ui_crate(Span::call_site());
        assert!(
            result.is_ok(),
            "apex dev-dependency should resolve the UI crate root"
        );
        let Ok(resolved) = result else {
            return;
        };
        assert_eq!(resolved.to_string().replace(' ', ""), "::apex");
        assert!(
            expand(
                quote!(),
                quote!(
                    fn View(cx: Cx<'_>) -> Element {}
                )
            )
            .is_ok()
        );
        assert!(
            derive(quote!(
                struct Props {}
            ))
            .is_ok()
        );
    }
}
