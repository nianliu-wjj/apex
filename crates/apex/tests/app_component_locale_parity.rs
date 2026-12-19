//! U7 国际化键集一致性门禁：`en-US / zh-CN / ja-JP / de-DE / ar-SA / he-IL` 全部 68 个组件键
//! 在内置表与 `.ftl` 资源中严格一致且非空，同时校验 RTL（`ar`/`he`）方向与 `U+200F` 双向保护。

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use apex::app::{I18n, LocaleCatalog};
use apex::components::Direction;
use apex::components::locale::{
    COMPONENT_LOCALE_KEYS, locale_direction, lookup_component_text, lookup_component_text_strict,
};

const REQUIRED_LOCALES: &[&str] = &["en-US", "zh-CN", "ja-JP", "de-DE", "ar-SA", "he-IL"];

#[test]
fn required_locales_strictly_cover_all_68_component_keys_and_rtl_bidi() {
    assert_eq!(COMPONENT_LOCALE_KEYS.len(), 68);
    for locale in ["en-US", "zh-CN", "ja-JP", "de-DE", "ar-SA", "he-IL", "he"] {
        let missing: Vec<&str> = COMPONENT_LOCALE_KEYS
            .iter()
            .copied()
            .filter(|key| lookup_component_text_strict(locale, key).is_none_or(str::is_empty))
            .collect();
        assert!(missing.is_empty(), "{locale} 缺少严格翻译键: {missing:?}");
    }
    // `he` 必须返回真实希伯来语文案，不得回退到 `en-US`。
    for &key in COMPONENT_LOCALE_KEYS {
        assert_ne!(
            lookup_component_text("he", key),
            lookup_component_text("en-US", key),
            "he 键 `{key}` 意外回退为英文"
        );
    }

    assert_eq!(locale_direction("en-US"), Direction::Ltr);
    assert_eq!(locale_direction("zh-CN"), Direction::Ltr);
    assert_eq!(locale_direction("ja-JP"), Direction::Ltr);
    assert_eq!(locale_direction("de-DE"), Direction::Ltr);
    assert_eq!(locale_direction("ar-SA"), Direction::Rtl);
    assert_eq!(locale_direction("he-IL"), Direction::Rtl);
    assert_eq!(locale_direction("he"), Direction::Rtl);

    // 验证 I18n 在希伯来语下对混合 ASCII 文案前置 U+200F 方向保护符。
    let he_catalog =
        LocaleCatalog::new("he-IL", Direction::Rtl).with_message("version_label", "Apex 2.0 אישור");
    let mut i18n = I18n::new(he_catalog);
    let en_catalog =
        LocaleCatalog::new("en-US", Direction::Ltr).with_message("version_label", "Apex 2.0 OK");
    i18n.register(en_catalog);
    let rendered = i18n.tr_display("version_label");
    assert!(
        rendered.starts_with('\u{200F}'),
        "RTL he-IL 混合文本必须带 U+200F 保护: {rendered:?}"
    );
}

#[test]
fn ftl_files_match_component_locale_keys_exactly() -> Result<(), Box<dyn std::error::Error>> {
    let locales_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    let expected: BTreeSet<&str> = COMPONENT_LOCALE_KEYS.iter().copied().collect();

    for &locale in REQUIRED_LOCALES {
        let path = locales_dir.join(format!("{locale}.ftl"));
        let raw = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let mut actual = BTreeSet::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = trimmed.split_once('=') {
                let key = key.trim();
                let value = value.trim();
                assert!(
                    !value.is_empty(),
                    "{locale}.ftl key `{key}` has empty value"
                );
                assert!(
                    actual.insert(key.to_owned()),
                    "{locale}.ftl contains duplicate key `{key}`"
                );
            }
        }
        let actual_refs: BTreeSet<&str> = actual.iter().map(String::as_str).collect();
        let missing: Vec<&str> = expected.difference(&actual_refs).copied().collect();
        let extra: Vec<&str> = actual_refs.difference(&expected).copied().collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "{locale}.ftl 键集不匹配: missing={missing:?}, extra={extra:?}"
        );
    }

    #[cfg(feature = "i18n-fluent")]
    {
        use apex::app::{FluentI18n, Translations};

        let mut translations = Translations::new();
        for &locale in REQUIRED_LOCALES {
            let path = locales_dir.join(format!("{locale}.ftl"));
            let raw = fs::read_to_string(&path)?;
            translations
                .add_namespaced("components", locale, &raw)
                .map_err(|diags| format!("failed to parse {locale}.ftl: {diags:?}"))?;
        }
        let catalog = translations
            .build()
            .map_err(|diags| format!("Fluent catalog parity diagnostics: {diags:?}"))?;
        let runtime = FluentI18n::new(catalog, &["he-IL"]);
        assert_eq!(runtime.format("components", "save", None).value(), "שמור");
        assert_eq!(
            runtime.format("components", "show_password", None).value(),
            "הצג סיסמה"
        );
        assert!(runtime.set_locale(&["ar-SA"]));
        assert_eq!(runtime.format("components", "save", None).value(), "حفظ");
        assert!(runtime.set_locale(&["ja-JP"]));
        assert_eq!(runtime.format("components", "save", None).value(), "保存");
    }

    Ok(())
}
