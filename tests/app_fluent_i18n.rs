//! Real Fluent parsing, formatting, lookup, resource replacement, and diagnostics.
#![cfg(feature = "i18n-fluent")]

use apex::app::{FluentArgs, FluentCatalog, FluentDiagnosticKind, FluentI18n, Translations};

fn strict(files: &[(&str, &str, &str)]) -> FluentCatalog {
    let mut translations = Translations::new();
    for (namespace, locale, text) in files {
        assert!(
            translations
                .add_namespaced(namespace, locale, *text)
                .is_ok()
        );
    }
    match translations.build() {
        Ok(catalog) => catalog,
        Err(diagnostics) => unreachable!("unexpected catalog diagnostics: {diagnostics:?}"),
    }
}

fn partial(files: &[(&str, &str, &str)]) -> FluentCatalog {
    let mut translations = Translations::new();
    for (namespace, locale, text) in files {
        assert!(
            translations
                .add_namespaced(namespace, locale, *text)
                .is_ok()
        );
    }
    match translations.build_with_diagnostics() {
        Ok(catalog) => catalog,
        Err(diagnostics) => unreachable!("invalid source catalog: {diagnostics:?}"),
    }
}

#[test]
fn multiple_files_namespaces_attributes_and_live_message() {
    let catalog = strict(&[
        (
            "app",
            "EN-us",
            "-brand = Apex\ntitle = { -brand }\n    .label = Welcome, { $name }!\n",
        ),
        ("app", "en-US", "other = Another file\n"),
        (
            "app",
            "fr",
            "-brand = Apex FR\ntitle = { -brand }\n    .label = Bonjour, { $name } !\nother = Autre fichier\n",
        ),
        ("menu.settings", "en-US", "title = Settings\n"),
        ("menu.settings", "fr", "title = Paramètres\n"),
    ]);
    assert_eq!(catalog.languages().collect::<Vec<_>>(), ["en-US", "fr"]);
    let i18n = FluentI18n::new(catalog, &["de", "fr-CA"]);
    let name = String::from("Lin");
    let message = i18n.message("title.label").arg("name", name.as_str());
    assert_eq!(i18n.language(), "fr");
    assert_eq!(message.to_string(), "Bonjour, Lin !");
    assert_eq!(i18n.message("other").to_string(), "Autre fichier");
    assert_eq!(
        i18n.message_namespaced("menu.settings", "title")
            .to_string(),
        "Paramètres"
    );
    assert!(i18n.set_locale(&["en-US"]));
    assert_eq!(message.to_string(), "Welcome, Lin!");
    assert_eq!(i18n.message("title").to_string(), "Apex");
}

#[test]
fn numeric_plural_select_term_arguments_and_number_builtin() {
    let catalog = strict(&[(
        "app",
        "en",
        r#"
-salutation = { $style ->
    [formal] Dear
   *[other] Hi
}
greeting = { -salutation(style: "formal") }, { $name }!
count = { $n ->
    [one] One item
   *[other] { NUMBER($n, minimumFractionDigits: 2) } items
}
nested = { $kind ->
    [compact] { count }
   *[other] { $n ->
        [one] Single
       *[other] Multiple
    }
}
"#,
    )]);
    let i18n = FluentI18n::new(catalog, &["en"]);
    assert_eq!(
        i18n.message("greeting").arg("name", "Lin").to_string(),
        "Dear, Lin!"
    );
    let copied = i18n.message("greeting").arg("name", "علي").to_string();
    assert_eq!(copied, "Dear, علي!");
    assert!(!copied.contains('\u{2068}') && !copied.contains('\u{2069}'));
    assert_eq!(
        i18n.message("count").arg("n", 1_u32).to_string(),
        "One item"
    );
    assert_eq!(
        i18n.message("count").arg("n", 2_i64).to_string(),
        "2.00 items"
    );
    assert_eq!(
        i18n.message("nested")
            .arg("kind", "compact")
            .arg("n", 1_f64)
            .to_string(),
        "One item"
    );
    assert_eq!(
        i18n.message("nested")
            .arg("kind", "large")
            .arg("n", 3_u8)
            .to_string(),
        "Multiple"
    );
    let mut args = FluentArgs::new();
    args.set("n", 2.5_f64);
    assert_eq!(
        i18n.format("app", "count", Some(&args)).value(),
        "2.50 items"
    );
}

#[test]
fn fallback_is_per_value_attribute_and_namespace() {
    let catalog = partial(&[
        (
            "app",
            "en",
            "title = Source\n    .label = Source label\nmissing = Source missing\n",
        ),
        ("menu", "en", "save = Save\n"),
        ("app", "fr", "title = Actuel\n    .only = Seulement\n"),
    ]);
    assert!(
        catalog
            .diagnostics()
            .iter()
            .any(|error| error.kind() == FluentDiagnosticKind::MissingTranslation)
    );
    let i18n = FluentI18n::new(catalog, &["fr"]);
    let title = i18n.format("app", "title", None);
    assert_eq!(title.value(), "Actuel");
    assert!(!title.used_fallback());
    for (namespace, key, value) in [
        ("app", "title.label", "Source label"),
        ("app", "missing", "Source missing"),
        ("menu", "save", "Save"),
    ] {
        let formatted = i18n.format(namespace, key, None);
        assert_eq!(formatted.value(), value);
        assert_eq!(formatted.locale(), "en");
        assert!(formatted.used_fallback());
        assert!(formatted.diagnostics().is_empty());
    }
    assert_eq!(i18n.format("app", "title.only", None).value(), "Seulement");
    let absent = i18n.format("app", "unknown.attr", None);
    assert_eq!(absent.value(), "unknown.attr");
    assert_eq!(
        absent.diagnostics()[0].kind(),
        FluentDiagnosticKind::MissingMessage
    );
}

#[test]
fn formatting_errors_are_visible_and_do_not_trigger_source_fallback() {
    let catalog = partial(&[
        ("app", "en", "hello = Source\n"),
        (
            "app",
            "fr",
            "hello = Bonjour { $person }\nbad = { UNKNOWN() }\n",
        ),
    ]);
    let i18n = FluentI18n::new(catalog, &["fr"]);
    let formatted = i18n.format("app", "hello", None);
    assert!(formatted.value().starts_with("Bonjour"));
    assert_eq!(formatted.locale(), "fr");
    assert!(!formatted.used_fallback());
    assert_eq!(
        formatted.diagnostics()[0].kind(),
        FluentDiagnosticKind::Format
    );
    assert_eq!(formatted.diagnostics()[0].locale(), "fr");
    assert_eq!(formatted.diagnostics()[0].namespace(), "app");
    assert_eq!(formatted.diagnostics()[0].key(), Some("hello"));
    assert!(!formatted.diagnostics()[0].resource().is_empty());
    assert_eq!(
        i18n.format("app", "bad", None).diagnostics()[0].kind(),
        FluentDiagnosticKind::Format
    );
}

#[test]
fn parser_diagnostics_keep_file_and_unicode_position_and_partial_entries() {
    let mut translations = Translations::new();
    assert!(
        translations
            .add_named(
                "app",
                "en",
                "broken.ftl",
                "good = 中文\nbad = 中文 { ??? }\nafter = After\n"
            )
            .is_ok()
    );
    let errors = translations.check();
    let syntax = match errors
        .iter()
        .find(|error| error.kind() == FluentDiagnosticKind::Syntax)
    {
        Some(error) => error,
        None => unreachable!("the Fluent parser must reject invalid expression tokens"),
    };
    assert_eq!(syntax.resource(), "broken.ftl");
    assert_eq!(syntax.locale(), "en");
    assert_eq!(syntax.namespace(), "app");
    assert_eq!(syntax.byte_offset(), Some(29));
    assert_eq!(syntax.line(), Some(2));
    assert_eq!(syntax.column(), Some(12));
    assert!(translations.clone().build().is_err());
    let catalog = match translations.build_with_diagnostics() {
        Ok(catalog) => catalog,
        Err(errors) => unreachable!("valid source entries must survive parser errors: {errors:?}"),
    };
    let i18n = FluentI18n::new(catalog, &[]);
    assert_eq!(i18n.message("good").to_string(), "中文");
    assert_eq!(i18n.message("after").to_string(), "After");
}

#[test]
fn signature_checks_references_and_term_local_scope() {
    let mut translations = Translations::new();
    assert!(translations.add("en", "-term = { $local }\nbase = { $name }\nhello = { base } { -term(local: \"source\") }\n    .label = { $label }\n").is_ok());
    assert!(translations.add("fr", "-term = { $different_local }\nbase = { $other }\nhello = { base } { -term(different_local: \"fr\") }\n    .label = { $label }\n").is_ok());
    let errors = translations.check();
    let variable_keys: Vec<_> = errors
        .iter()
        .filter(|error| error.kind() == FluentDiagnosticKind::Variables)
        .filter_map(|error| error.key())
        .collect();
    assert_eq!(variable_keys, ["base", "hello"]);
    assert!(
        !errors
            .iter()
            .any(|error| error.detail().contains("different_local")
                || error.detail().contains("source variables {\"local\"}"))
    );
    assert!(translations.build().is_err());
}

#[test]
fn reference_cycles_missing_references_and_source_parity_are_diagnosed() {
    let mut translations = Translations::new();
    assert!(
        translations
            .add(
                "en",
                "a = { b }\nb = { a }\nmissing = { nowhere }\nattr = Value\n    .label = Label\n"
            )
            .is_ok()
    );
    assert!(
        translations
            .add("fr", "a = Un\nextra = Extra\nattr = Valeur\n")
            .is_ok()
    );
    let errors = translations.check();
    for kind in [
        FluentDiagnosticKind::ReferenceCycle,
        FluentDiagnosticKind::MissingReference,
        FluentDiagnosticKind::MissingTranslation,
        FluentDiagnosticKind::ExtraTranslation,
    ] {
        assert!(
            errors.iter().any(|error| error.kind() == kind),
            "missing diagnostic {kind:?}"
        );
    }
    let attribute = match errors.iter().find(|error| {
        error.kind() == FluentDiagnosticKind::MissingTranslation
            && error.key() == Some("attr.label")
    }) {
        Some(error) => error,
        None => unreachable!("source attributes must be checked separately"),
    };
    assert_eq!(attribute.locale(), "fr");
    assert_eq!(attribute.resource(), "");
}

#[test]
fn resource_overrides_use_the_real_complete_entry_semantics() {
    let catalog = partial(&[
        ("app", "en", "title = Old\n    .label = Old attribute\n"),
        ("app", "EN", "title = New\n"),
    ]);
    assert!(
        catalog
            .diagnostics()
            .iter()
            .any(|error| error.kind() == FluentDiagnosticKind::Duplicate)
    );
    let i18n = FluentI18n::new(catalog, &[]);
    assert_eq!(i18n.message("title").to_string(), "New");
    assert_eq!(
        i18n.format("app", "title.label", None).diagnostics()[0].kind(),
        FluentDiagnosticKind::MissingMessage
    );

    let term = FluentI18n::new(
        partial(&[
            ("app", "en", "title = Old\n    .label = Old attribute\n"),
            ("app", "en", "-title = New term\nreferenced = { -title }\n"),
        ]),
        &[],
    );
    assert_eq!(term.message("title").to_string(), "title");
    assert_eq!(term.message("title.label").to_string(), "title.label");
    assert_eq!(term.message("referenced").to_string(), "New term");

    let message = FluentI18n::new(
        partial(&[
            ("app", "en", "-title = Old term\nreferenced = { -title }\n"),
            (
                "app",
                "en",
                "title = New message\n    .label = New attribute\n",
            ),
        ]),
        &[],
    );
    assert_eq!(message.message("title").to_string(), "New message");
    assert_eq!(message.message("title.label").to_string(), "New attribute");
    assert!(
        message
            .message("referenced")
            .format()
            .diagnostics()
            .iter()
            .any(|error| error.kind() == FluentDiagnosticKind::Format)
    );
}

#[test]
fn invalid_inputs_are_rejected_and_strict_build_requires_source_patterns() {
    assert!(Translations::new().build().is_err());
    assert!(Translations::new().build_with_diagnostics().is_err());
    let mut translations = Translations::new();
    assert_eq!(
        translations
            .add("invalid!", "title = Value\n")
            .err()
            .map(|error| error.kind()),
        Some(FluentDiagnosticKind::InvalidLocale)
    );
    assert_eq!(
        translations
            .add_namespaced("", "en", "title = Value\n")
            .err()
            .map(|error| error.kind()),
        Some(FluentDiagnosticKind::InvalidResource)
    );
    assert!(translations.add("en", "# Only comments\n").is_ok());
    assert!(translations.add("fr", "title = Value\n").is_ok());
    assert!(translations.build().is_err());
}

#[test]
fn partial_empty_or_wholly_invalid_source_keeps_diagnostics_and_id_display() {
    assert!(Translations::new().build_with_diagnostics().is_err());
    for text in ["", "# Only comments\n", "broken = {\n"] {
        let mut translations = Translations::new();
        assert!(
            translations
                .add_named("app", "EN", "source.ftl", text)
                .is_ok()
        );
        assert!(translations.clone().build().is_err());
        let catalog = match translations.build_with_diagnostics() {
            Ok(catalog) => catalog,
            Err(errors) => unreachable!("normalized source locale remains observable: {errors:?}"),
        };
        assert_eq!(catalog.languages().collect::<Vec<_>>(), ["en"]);
        assert!(
            catalog
                .diagnostics()
                .iter()
                .any(|error| error.kind() == FluentDiagnosticKind::MissingSource)
        );
        if text.starts_with("broken") {
            assert!(
                catalog
                    .diagnostics()
                    .iter()
                    .any(|error| error.kind() == FluentDiagnosticKind::Syntax
                        && error.resource() == "source.ftl")
            );
        }
        let i18n = FluentI18n::new(catalog, &[]);
        assert_eq!(i18n.language(), "en");
        assert_eq!(i18n.message("title.label").to_string(), "title.label");
        assert_eq!(
            i18n.format("app", "title.label", None).diagnostics()[0].kind(),
            FluentDiagnosticKind::MissingMessage
        );
        assert!(i18n.set_locale(&["EN"]));
        assert_eq!(i18n.revision(), 0);
    }
    let i18n = FluentI18n::new(
        partial(&[("app", "en", ""), ("app", "fr", "title = Français\n")]),
        &["fr"],
    );
    assert_eq!(i18n.message("title").to_string(), "Français");
    assert!(i18n.set_locale(&["en"]));
    assert_eq!(i18n.message("title").to_string(), "title");
}

#[test]
fn normalized_lookup_priority_and_unmatched_changes_preserve_revision() {
    let catalog = strict(&[
        ("app", "en-US", "title = English\n"),
        ("app", "zh-Hans", "title = 简体\n"),
        ("app", "zh-Hant", "title = 繁體\n"),
        ("app", "fr", "title = Français\n"),
    ]);
    // CPUI's default langneg 0.13.1 uses its small mock likely-subtag table.
    // zh-TW does not acquire Hant; the final range match keeps available order.
    let regional = FluentI18n::new(catalog.clone(), &["zh-TW"]);
    assert_eq!(regional.language(), "zh-Hans");
    let i18n = FluentI18n::new(catalog.clone(), &["invalid!", "zh-Hant-TW", "fr"]);
    assert_eq!(i18n.language(), "zh-Hant");
    assert_eq!(i18n.revision(), 0);
    assert!(i18n.set_locale(&["ZH-hant"]));
    assert_eq!(i18n.revision(), 0);
    assert!(!i18n.set_locale(&["invalid!", "de-DE"]));
    assert_eq!(i18n.language(), "zh-Hant");
    assert_eq!(i18n.revision(), 0);
    assert!(i18n.set_locale(&["fr-CA", "en-US"]));
    assert_eq!(i18n.language(), "fr");
    assert_eq!(i18n.revision(), 1);
    let source = FluentI18n::new(catalog, &["de"]);
    assert_eq!(source.language(), "en-US");
    assert_eq!(source.revision(), 0);
}

#[test]
fn replacement_is_atomic_equal_inputs_are_idle_and_messages_observe_changes() {
    let old = strict(&[
        ("app", "en", "title = English\n"),
        ("app", "fr", "title = Français\n"),
    ]);
    let i18n = FluentI18n::new(old.clone(), &["fr"]);
    let message = i18n.message("title");
    let clone = i18n.clone();
    assert!(!i18n.replace_catalog(old));
    assert_eq!(i18n.revision(), 0);
    let replacement = strict(&[
        ("app", "EN", "title = English\n"),
        ("app", "fr", "title = Modifié\n"),
    ]);
    assert!(i18n.replace_catalog(replacement.clone()));
    assert_eq!(clone.language(), "fr");
    assert_eq!(clone.revision(), 1);
    assert_eq!(message.to_string(), "Modifié");
    assert!(!i18n.replace_catalog(replacement));
    assert_eq!(i18n.revision(), 1);
    let mut invalid = Translations::new();
    assert!(invalid.add("en", "broken = {\n").is_ok());
    assert!(invalid.build().is_err());
    assert_eq!(message.to_string(), "Modifié");
    assert_eq!(clone.revision(), 1);
    assert!(i18n.replace_catalog(strict(&[("app", "en", "title = Source only\n")])));
    assert_eq!(clone.language(), "en");
    assert_eq!(clone.revision(), 2);
    assert_eq!(message.to_string(), "Source only");
}

#[test]
fn source_file_metadata_change_refreshes_diagnostics_without_ui_revision() {
    let old = strict(&[("app", "en", "title = { $name }\n")]);
    let i18n = FluentI18n::new(old, &[]);
    let mut replacement = Translations::new();
    assert!(
        replacement
            .add_named("app", "EN", "renamed.ftl", "title = { $name }\n")
            .is_ok()
    );
    let replacement = match replacement.build() {
        Ok(catalog) => catalog,
        Err(errors) => unreachable!("valid replacement: {errors:?}"),
    };
    assert!(!i18n.replace_catalog(replacement));
    assert_eq!(i18n.revision(), 0);
    assert_eq!(
        i18n.format("app", "title", None).diagnostics()[0].resource(),
        "renamed.ftl"
    );
}

#[test]
fn cloned_handles_are_send_sync_and_worker_changes_are_visible() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<FluentCatalog>();
    assert_send_sync::<FluentI18n>();
    let i18n = FluentI18n::new(
        strict(&[
            ("app", "en", "title = English\n"),
            ("app", "fr", "title = Français\n"),
        ]),
        &["en"],
    );
    let worker = i18n.clone();
    let joined = std::thread::spawn(move || worker.set_locale(&["fr"])).join();
    assert_eq!(joined.ok(), Some(true));
    assert_eq!(i18n.revision(), 1);
    assert_eq!(i18n.message("title").to_string(), "Français");
}

#[test]
fn long_shared_reference_chain_has_iterative_memoized_catalog_checks() {
    use std::fmt::Write;
    const LENGTH: usize = 8192;
    let mut text = String::new();
    for index in 0..LENGTH {
        assert!(writeln!(&mut text, "m{index} = {{ m{} }}", index + 1).is_ok());
    }
    assert!(writeln!(&mut text, "m{LENGTH} = {{ $name }}").is_ok());
    // Many roots share the complete chain: each graph node/scope is checked
    // once, rather than traversing each suffix recursively for every message.
    let catalog = strict(&[("app", "en", &text), ("app", "fr", &text)]);
    assert!(catalog.diagnostics().is_empty());
    let i18n = FluentI18n::new(catalog, &["fr"]);
    assert_eq!(
        i18n.message(format!("m{LENGTH}"))
            .arg("name", "Lin")
            .to_string(),
        "Lin"
    );
    // Formatting a long chain uses the official runtime's own placeable limit;
    // the static checker must not invent a recursion limit or hide that error.
    let formatted = i18n.message("m0").arg("name", "Lin").format();
    assert!(
        formatted
            .diagnostics()
            .iter()
            .any(|error| error.kind() == FluentDiagnosticKind::Format
                && error.detail().to_lowercase().contains("placeable"))
    );
}
