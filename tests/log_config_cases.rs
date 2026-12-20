//! Level parsing, rule boundaries, directive errors, and override precedence.

extern crate apex as apex_base;
use apex_base::log::{Config, Format, Level, TargetRule};
use std::str::FromStr;

#[test]
fn levels_formats_and_directives_validate_and_resolve() -> Result<(), Box<dyn std::error::Error>> {
    for (name, level) in [
        ("off", Level::Off),
        (" ERROR ", Level::Error),
        ("warning", Level::Warn),
        ("info", Level::Info),
        ("debug", Level::Debug),
        ("trace", Level::Trace),
    ] {
        assert_eq!(Level::from_str(name)?, level);
        assert_eq!(Level::from_u8(level.as_u8()), level);
        assert_eq!(level.to_string(), level.as_str());
    }
    assert_eq!(Level::from_u8(255), Level::Off);
    assert!(Level::from_str("invalid").is_err());
    assert_eq!(Format::from_str("compact")?, Format::Text);
    assert_eq!(Format::from_str(" JSON ")?, Format::Json);
    assert!(Format::from_str("yaml").is_err());
    assert!(TargetRule::new(" ", Level::Info).is_err());
    let rule = TargetRule::new(" apex ", Level::Debug)?;
    assert_eq!((rule.target_prefix(), rule.level()), ("apex", Level::Debug));
    for target in ["apex", "apex.ui", "apex::ui"] {
        assert!(rule.matches(target));
    }
    for target in ["apexui", "apex:ui", "other"] {
        assert!(!rule.matches(target));
    }
    let mut config = Config::default()
        .with_format(Format::Json)
        .with_color(true)
        .with_spans(true)
        .with_template("{m}");
    config.apply_directive_list(" ,error,apex.ui=trace,apex=warn,apex.ui=debug,")?;
    assert_eq!(config.effective_level_for("apex.ui.child"), Level::Debug);
    assert_eq!(config.effective_level_for("other"), Level::Error);
    assert_eq!(config.max_effective_level(), Level::Trace);
    assert_eq!(
        (
            config.format(),
            config.color(),
            config.spans(),
            config.template()
        ),
        (Format::Json, true, true, "{m}")
    );
    assert_eq!(config.target_rules().len(), 3);
    config.set_level(Level::Off);
    assert_eq!(config.level(), Level::Off);
    assert!(config.apply_directive_list("=info").is_err());
    assert!(config.apply_directive_list("apex=invalid").is_err());
    assert!(Config::new().with_target_filter("", Level::Trace).is_err());
    assert_eq!(
        Config::from_env_with_prefix("APEX_LOG_UNDEFINED_TEST_PREFIX")?,
        Config::new()
    );
    Ok(())
}
