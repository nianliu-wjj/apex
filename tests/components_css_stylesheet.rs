//! CSS value parsing, fallback variables, cascade source order and syntax failures.

use apex::components::css::{CssValue, MediaEnv, StyleNode, StyleSheet};
use apex::core::{Color, Rgba};

#[test]
fn colors_lengths_keywords_and_custom_variable_fallbacks_are_resolved()
-> Result<(), Box<dyn std::error::Error>> {
    let sheet = StyleSheet::parse(
        "/* comment */ root { --size: 2rem; --ink: #123; color: red; font-family: 'serif'; direction: rtl; } button { width: var(--size); height: var(--missing, 10px); padding: 2; color: var(--ink); background: #11223344; gap: 3px; border-radius: 4px; font-size: 15px; unknown: keyword; invalid-entry; : empty; }",
    )?;
    let env = MediaEnv::default();
    let root = StyleNode::new("root");
    let parent = sheet.compute_style(&root, &[], None, &env, None, 0.0);
    let style = sheet.compute_style(
        &StyleNode::new("button"),
        &[&root],
        None,
        &env,
        Some(&parent),
        0.0,
    );
    assert_eq!(style.width(), Some(32.0));
    assert_eq!(style.height(), Some(10.0));
    assert_eq!(style.padding(), Some(2.0));
    assert_eq!(style.color(), Some(Color::rgb(0x11, 0x22, 0x33).into()));
    assert_eq!(
        style.background_color(),
        Some(Rgba::new(Color::rgb(0x11, 0x22, 0x33), 0x44))
    );
    assert_eq!(style.gap(), Some(3.0));
    assert_eq!(style.border_radius(), Some(4.0));
    assert_eq!(style.font_size(), Some(15.0));
    assert_eq!(
        style.property("unknown"),
        Some(&CssValue::Keyword("keyword".into()))
    );
    let _view = style.apply_to(apex::components::Element::text("styled"));
    Ok(())
}

#[test]
fn all_color_formats_and_invalid_utf8_hex_are_handled_without_panicking()
-> Result<(), Box<dyn std::error::Error>> {
    for (raw, expected) in [
        ("#abc", Rgba::new(Color::rgb(0xaa, 0xbb, 0xcc), 255)),
        ("#010203", Rgba::new(Color::rgb(1, 2, 3), 255)),
        ("rgb(1, 2, 3)", Rgba::new(Color::rgb(1, 2, 3), 255)),
        ("rgba(1,2,3,0.5)", Rgba::new(Color::rgb(1, 2, 3), 128)),
        ("transparent", Rgba::new(Color::rgb(0, 0, 0), 0)),
        ("white", Color::rgb(255, 255, 255).into()),
        ("black", Color::rgb(0, 0, 0).into()),
        ("red", Color::rgb(255, 0, 0).into()),
        ("green", Color::rgb(0, 128, 0).into()),
        ("blue", Color::rgb(0, 0, 255).into()),
    ] {
        let sheet = StyleSheet::parse(&format!("button {{ color: {raw}; }}"))?;
        let style = sheet.compute_style(
            &StyleNode::new("button"),
            &[],
            None,
            &MediaEnv::default(),
            None,
            0.0,
        );
        assert_eq!(style.color(), Some(expected), "{raw}");
    }
    for raw in [
        "#中abc",
        "#a中bc",
        "#ab中c",
        "#abc中",
        "#中abcde",
        "#gggggg",
        "#ggg",
        "#1234",
        "rgb(999,0,0)",
        "rgba(0,0,0,bad)",
        "rgb(1,2)",
    ] {
        let sheet = StyleSheet::parse(&format!("button {{ color: {raw}; }}"))?;
        assert_eq!(
            sheet
                .compute_style(
                    &StyleNode::new("button"),
                    &[],
                    None,
                    &MediaEnv::default(),
                    None,
                    0.0
                )
                .color(),
            None,
            "{raw}"
        );
    }
    Ok(())
}

#[test]
fn source_order_and_important_win_and_unresolved_variables_remain_raw()
-> Result<(), Box<dyn std::error::Error>> {
    let sheet = StyleSheet::parse(
        "button { width: 1px; height: 2px !important; } button { width: 3px; height: 4px; color: var(--missing); }",
    )?;
    let style = sheet.compute_style(
        &StyleNode::new("button"),
        &[],
        None,
        &MediaEnv::default(),
        None,
        0.0,
    );
    assert_eq!(style.width(), Some(3.0));
    assert_eq!(style.height(), Some(2.0));
    assert_eq!(
        style.property("color"),
        Some(&CssValue::Keyword("var(--missing)".into()))
    );
    assert!(StyleSheet::parse("")?.rules().is_empty());
    Ok(())
}

#[test]
fn malformed_blocks_keyframe_offsets_and_media_queries_are_rejected() {
    for css in [
        "button",
        "button { color: red;",
        "@keyframes { from { width: 1px; } }",
        "@keyframes pulse { bad { width: 1px; } }",
        "@keyframes pulse { bad% { width: 1px; } }",
        "@media (unknown: yes) { button {} }",
    ] {
        assert!(StyleSheet::parse(css).is_err(), "{css}");
    }
}

#[test]
fn line_height_preserves_inherited_multipliers_but_resolves_relative_lengths_on_the_parent()
-> Result<(), Box<dyn std::error::Error>> {
    use apex::components::TextLineHeight;
    let env = MediaEnv::default();
    let root = StyleNode::new("root");
    for (declaration, expected) in [
        ("1.5", TextLineHeight::relative(1.5)),
        ("1.5em", TextLineHeight::absolute(24.0)),
        ("150%", TextLineHeight::absolute(24.0)),
        ("24px", TextLineHeight::absolute(24.0)),
        ("1.5rem", TextLineHeight::absolute(24.0)),
        ("NORMAL", TextLineHeight::Normal),
        ("var(--height)", TextLineHeight::relative(1.5)),
    ] {
        let sheet = StyleSheet::parse(&format!(
            "root {{ --height: 1.5; line-height: {declaration}; font-size: 16px; line-height: -1 !important; }}
             child {{ font-size: 32px; }}
             reset {{ line-height: initial; }}
             invalid {{ line-height: 2; line-height: var(--missing); }}"
        ))?;
        let parent = sheet.compute_style(&root, &[], None, &env, None, 0.0);
        let child = |tag| {
            sheet.compute_style(
                &StyleNode::new(tag),
                &[&root],
                None,
                &env,
                Some(&parent),
                0.0,
            )
        };
        assert_eq!(parent.line_height(), Some(expected), "{declaration}");
        assert_eq!(
            child("child").line_height(),
            Some(expected),
            "{declaration}"
        );
        assert_eq!(
            child("invalid").line_height(),
            Some(expected),
            "{declaration}"
        );
        assert_eq!(child("reset").line_height(), Some(TextLineHeight::Normal));
    }
    Ok(())
}

#[test]
fn font_weight_resolves_relative_to_parent_and_ignores_invalid_declarations()
-> Result<(), Box<dyn std::error::Error>> {
    let env = MediaEnv::default();
    let root = StyleNode::new("root");
    for (weight, bolder, lighter) in [
        (99.5, 400.0, 99.5),
        (100.0, 400.0, 100.0),
        (349.5, 400.0, 100.0),
        (350.0, 700.0, 100.0),
        (549.5, 700.0, 100.0),
        (550.0, 900.0, 400.0),
        (749.5, 900.0, 400.0),
        (750.0, 900.0, 700.0),
        (900.0, 900.0, 700.0),
        (950.0, 950.0, 700.0),
    ] {
        let sheet = StyleSheet::parse(&format!(
            "root {{ --weight: {weight}; font-weight: var(--weight); font-weight: 1001 !important; }}
             heavier {{ font-weight: 700; font-weight: bolder; font-weight: 600px !important; }}
             lighter {{ font-weight: var(--missing, LiGhTeR); }}
             unset {{ font-weight: unset; }}
             invalid {{ font-weight: 700; font-weight: var(--missing); }}
             reset {{ font-weight: initial; }}
             strong {{ font-weight: BoLd; }}"
        ))?;
        let parent = sheet.compute_style(&root, &[], None, &env, None, 0.0);
        assert_eq!(parent.font_weight(), Some(weight));
        for (tag, expected) in [
            ("child", weight),
            ("heavier", bolder),
            ("lighter", lighter),
            ("unset", weight),
            ("invalid", weight),
            ("reset", 400.0),
            ("strong", 700.0),
        ] {
            let computed = sheet.compute_style(
                &StyleNode::new(tag),
                &[&root],
                None,
                &env,
                Some(&parent),
                0.0,
            );
            assert_eq!(
                computed.font_weight(),
                Some(expected),
                "{tag}, parent={weight}"
            );
        }
    }
    Ok(())
}
