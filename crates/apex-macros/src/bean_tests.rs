//! Diagnostics for invalid Bean derive input.

use super::{expand_builder, expand_getter};
use syn::{DeriveInput, parse_quote};

#[test]
fn getter_rejects_tuple_structs_unsupported_options_and_duplicate_methods() {
    for (input, message) in [
        (
            parse_quote!(
                struct Pair(u32, u32);
            ),
            "named fields",
        ),
        (
            parse_quote!(
                struct Input {
                    #[apex(unknown)]
                    value: u32,
                }
            ),
            "unsupported field attribute option",
        ),
        (
            parse_quote!(
                struct Input {
                    active: bool,
                    is_active: bool,
                }
            ),
            "is_active",
        ),
    ] {
        let error = expand_getter(&input).map_err(|error| error.to_string());
        assert!(matches!(error, Err(error) if error.contains(message)));
    }
}

#[test]
fn builder_keeps_skipped_fields_required_without_default() -> syn::Result<()> {
    let input: DeriveInput = parse_quote!(
        struct Input {
            #[apex(skip)]
            secret: String,
        }
    );
    let output = expand_builder(&input)?.to_string();
    assert!(output.contains("__missing . push (\"secret\")"));
    Ok(())
}
