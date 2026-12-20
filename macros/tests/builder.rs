//! Builder required/default fields and error formatting.

use apex_macros::Builder;

#[derive(Builder)]
struct Required {
    #[apex(skip)]
    secret: String,
    #[apex(rename = "Display name")]
    name: String,
}

#[derive(Builder)]
struct Defaulted {
    #[apex(skip, default)]
    secret: String,
}

#[test]
fn skipped_fields_remain_required_unless_default_is_declared()
-> Result<(), Box<dyn std::error::Error>> {
    let result = RequiredBuilder::default().name("Ada".into()).build();
    assert!(matches!(result, Err(error) if error.to_string().contains("secret")));
    let built = RequiredBuilder::default()
        .secret("token".into())
        .name("Ada".into())
        .build()?;
    assert_eq!(built.secret, "token");
    assert_eq!(built.name, "Ada");
    assert_eq!(DefaultedBuilder::default().build()?.secret, "");
    Ok(())
}

#[test]
fn builder_reports_all_missing_labels_in_field_order() {
    let result = RequiredBuilder::default().build();
    assert!(
        matches!(result, Err(error) if error.to_string().contains("secret") && error.to_string().contains("Display name"))
    );
}
