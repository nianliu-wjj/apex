//! Snapshot record validation, escape handling and all live color overrides.

use apex::runtime::{
    AppSnapshot, Color, ColorToken, Theme, WindowSnapshot, parse_hot_theme_overrides,
};

#[test]
fn snapshot_roundtrips_all_fields_and_replaces_duplicate_store_keys()
-> Result<(), Box<dyn std::error::Error>> {
    let mut snapshot = AppSnapshot::new();
    let escaped = "中文\\\t\n\r";
    snapshot.push_window(WindowSnapshot::new(
        escaped,
        escaped,
        u32::MAX,
        0,
        i32::MIN,
        i32::MAX,
    ));
    snapshot.insert_store(escaped, "old");
    snapshot.insert_store(escaped, escaped);
    snapshot.push_route(escaped);
    assert_eq!(snapshot.version(), 1);
    let decoded = AppSnapshot::decode(&snapshot.encode())?;
    assert_eq!(decoded, snapshot);
    let window = &decoded.windows()[0];
    assert_eq!((window.id(), window.title()), (escaped, escaped));
    assert_eq!(
        (window.width(), window.height(), window.x(), window.y()),
        (u32::MAX, 0, i32::MIN, i32::MAX)
    );
    assert_eq!(
        decoded.stores().get(escaped).map(String::as_str),
        Some(escaped)
    );
    assert_eq!(decoded.routes(), [escaped]);
    Ok(())
}

#[test]
fn malformed_headers_record_shapes_and_numeric_fields_are_rejected() {
    for raw in ["", "BAD 1", "APEX_SNAPSHOT x", "APEX_SNAPSHOT -1"] {
        assert!(AppSnapshot::decode(raw).is_err(), "{raw:?}");
    }
    for record in [
        "UNKNOWN",
        "WIN\ta\tb\t1",
        "STORE\ta",
        "ROUTE\ta\tb",
        "WIN\ta\tb\tx\t2\t3\t4",
        "WIN\ta\tb\t1\tx\t3\t4",
        "WIN\ta\tb\t1\t2\tx\t4",
        "WIN\ta\tb\t1\t2\t3\tx",
        "WIN\ta\tb\t-1\t2\t3\t4",
        "WIN\ta\tb\t1\t2\t2147483648\t4",
    ] {
        assert!(
            AppSnapshot::decode(&format!("APEX_SNAPSHOT 1\n{record}")).is_err(),
            "{record}"
        );
    }
}

#[test]
fn unknown_and_trailing_escapes_are_preserved_and_blank_lines_ignored()
-> Result<(), Box<dyn std::error::Error>> {
    let decoded =
        AppSnapshot::decode("APEX_SNAPSHOT 7\n \nSTORE\tkey\t\\q\\\nROUTE\t\\t\\n\\r\\\\\n")?;
    assert_eq!(decoded.version(), 7);
    assert_eq!(
        decoded.stores().get("key").map(String::as_str),
        Some("\\q\\")
    );
    assert_eq!(decoded.routes(), ["\t\n\r\\"]);
    Ok(())
}

#[test]
fn every_color_token_accepts_case_whitespace_and_optional_hash()
-> Result<(), Box<dyn std::error::Error>> {
    for (name, token) in [
        ("canvas", ColorToken::Canvas),
        ("surface", ColorToken::Surface),
        ("text", ColorToken::Text),
        ("action", ColorToken::Action),
        ("hover", ColorToken::Hover),
        ("pressed", ColorToken::Pressed),
        ("on_action", ColorToken::OnAction),
        ("disabled", ColorToken::Disabled),
        ("on_disabled", ColorToken::OnDisabled),
        ("focus", ColorToken::Focus),
        ("selection", ColorToken::Selection),
    ] {
        let theme = parse_hot_theme_overrides(
            Theme::LIGHT,
            &format!("# comment\n\n {} = 01aBff \n", name.to_ascii_uppercase()),
        )?;
        assert_eq!(theme.color(token), Color::rgb(1, 171, 255));
    }
    assert_eq!(parse_hot_theme_overrides(Theme::DARK, "")?, Theme::DARK);
    Ok(())
}

#[test]
fn invalid_theme_declarations_and_each_hex_channel_return_errors() {
    for spec in [
        "text",
        "unknown=#ffffff",
        "text=#123",
        "text=xx0000",
        "text=00xx00",
        "text=0000xx",
        "text=#好abc",
        "text=ééé",
    ] {
        assert!(
            parse_hot_theme_overrides(Theme::LIGHT, spec).is_err(),
            "{spec}"
        );
    }
}
