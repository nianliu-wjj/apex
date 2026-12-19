//! Catalog parity errors, fallbacks, strict lookup, plurals, formatting, and RTL protection.
use apex::app::{I18n, LocaleCatalog, PluralForms};
use apex::components::Direction;

#[test]
fn catalogs_report_missing_extra_keys_and_preserve_fallbacks()
-> Result<(), Box<dyn std::error::Error>> {
    let base = LocaleCatalog::new("en", Direction::Ltr)
        .with_message("greeting", "Hello {name}")
        .with_plural(
            "items",
            PluralForms::new("{n} item", "{n} items").with_zero("empty"),
        );
    assert_eq!((base.id(), base.direction()), ("en", Direction::Ltr));
    let mut i18n = I18n::new(base);
    assert!(i18n.validate_catalogs().is_ok());
    assert_eq!(i18n.plural("items", 0), "empty");
    assert_eq!(i18n.plural("items", 1), "1 item");
    assert_eq!(i18n.plural("items", 2), "2 items");
    assert_eq!(i18n.plural("missing", 2), "2 missing");
    assert_eq!(
        i18n.tr_interpolated("greeting", &[("name", "A")]),
        "Hello A"
    );
    assert_eq!(i18n.tr_display("missing"), "missing");
    i18n.register(
        LocaleCatalog::new("ar", Direction::Rtl)
            .with_message("extra", "value")
            .with_plural("extra", PluralForms::new("one", "other"))
            .with_number_separators('.', ','),
    );
    let parity = i18n.validate_catalogs().err().ok_or("parity")?;
    assert_eq!(parity[0].locale(), "ar");
    assert_eq!(parity[0].missing(), &["greeting", "plural:items"]);
    assert_eq!(parity[0].extra(), &["extra", "plural:extra"]);
    assert!(!i18n.set_locale("missing"));
    assert!(i18n.set_locale("ar"));
    assert_eq!(
        (i18n.active_locale(), i18n.direction()),
        ("ar", Direction::Rtl)
    );
    assert_eq!(i18n.tr("greeting"), "Hello {name}");
    let missing = i18n.tr_strict("greeting").err().ok_or("missing")?;
    assert_eq!((missing.locale(), missing.key()), ("ar", "greeting"));
    assert!(!missing.to_string().is_empty());
    assert!(i18n.tr_display("extra").starts_with('\u{200f}'));
    assert!(i18n.plural("items", 2).starts_with('\u{200f}'));
    assert_eq!(i18n.format_int(1_234_567), "1.234.567");
    assert_eq!(i18n.format_int(0), "0");
    Ok(())
}
