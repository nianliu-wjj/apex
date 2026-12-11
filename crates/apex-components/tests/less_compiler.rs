//! Behavioral tests for Less source parsing and its CSS output.

use apex_components::css::{ColorScheme, LessCompiler, LessError, MediaEnv, StyleNode, StyleSheet};
use apex_core::Color;

#[test]
fn compact_rules_shadow_variables_only_in_their_own_scope() -> anyhow::Result<()> {
    let mut compiler = LessCompiler::new();
    compiler.set_modify_var("tone", "#abcdef");
    let output = compiler.compile(
        "theme.less",
        "section { color: @tone; button { color: @alias; @tone: #223344; @tone: #445566; }
         label { color: @tone; } } @alias: @tone; @tone: #111111; footer { color: @tone }",
    )?;
    let sheet = StyleSheet::parse(output.css())?;
    let section = StyleNode::new("section");
    let env = MediaEnv::default();
    let root_ink = Color::rgb(0xab, 0xcd, 0xef);
    for (tag, ancestors, expected) in [
        ("section", &[][..], root_ink),
        ("button", &[&section][..], Color::rgb(0x44, 0x55, 0x66)),
        ("label", &[&section][..], root_ink),
        ("footer", &[][..], root_ink),
    ] {
        let style = sheet.compute_style(&StyleNode::new(tag), ancestors, None, &env, None, 0.0);
        assert_eq!(style.color(), Some(expected.into()), "{tag}");
    }
    Ok(())
}

#[test]
fn nested_media_keeps_selector_context_and_local_variables() -> anyhow::Result<()> {
    let output = LessCompiler::new().compile(
        "media.less",
        "button { @space: 4px; padding: @space; @media (min-width: 900px) {
             @space: 16px; padding: @space; &:hover { padding: 24px; }
         } }",
    )?;
    let sheet = StyleSheet::parse(output.css())?;
    for (width, hover, expected) in [
        (800.0, true, 4.0),
        (900.0, false, 16.0),
        (900.0, true, 24.0),
    ] {
        let node = StyleNode::new("button").with_hover(hover);
        let env = MediaEnv::with_all(width, 720.0, 1.0, ColorScheme::Light, false);
        assert_eq!(
            sheet
                .compute_style(&node, &[], None, &env, None, 0.0)
                .padding(),
            Some(expected)
        );
    }
    Ok(())
}

#[test]
fn comments_and_css_literals_do_not_split_declarations_or_drift_source_maps() -> anyhow::Result<()>
{
    let output = LessCompiler::new().compile(
        "literals.less",
        "/* 注释 { } */\nbutton { // }\n  content: \"a; } // /* b\";\n  image: url(https://example.invalid/a;b);\n  padding: 4px; }",
    )?;
    assert_eq!(
        output.css(),
        "button {\n  content: \"a; } // /* b\";\n  image: url(https://example.invalid/a;b);\n  padding: 4px;\n}\n",
    );
    assert_eq!(
        output
            .source_map()
            .iter()
            .map(|item| (item.generated_line(), item.source_line()))
            .collect::<Vec<_>>(),
        [(1, 2), (2, 3), (3, 4), (4, 5)],
    );
    Ok(())
}

#[test]
fn invalid_less_reports_the_original_position() {
    let compiler = LessCompiler::new();
    assert_eq!(
        compiler
            .compile("bad.less", "/* 注释 */\nbutton { color: @missing; }")
            .err(),
        Some(LessError::UndefinedVariable {
            file: "bad.less".into(),
            line: 2,
            column: 17,
            name: "missing".into()
        }),
    );
    for source in [
        "button { color: red;",
        "button { width: calc(1px; }",
        "/* unclosed",
        "}",
    ] {
        assert!(
            matches!(
                compiler.compile("bad.less", source),
                Err(LessError::Syntax { .. })
            ),
            "{source}"
        );
    }
}

#[test]
fn standalone_at_rule_does_not_turn_into_a_descendant_selector() -> anyhow::Result<()> {
    let output = LessCompiler::new().compile(
        "animation.less",
        "button { @move: 50%; @keyframes slide { from { left: 0; } to { left: @move; } } }",
    )?;
    assert_eq!(
        output.css(),
        "@keyframes slide {\n  from {\n    left: 0;\n  }\n  to {\n    left: 50%;\n  }\n}\n"
    );
    Ok(())
}

#[test]
fn parent_selectors_match_frozen_lessjs_output() -> anyhow::Result<()> {
    let source = include_str!("../../../evidence/parity/less/parent-selectors.less");
    let reference = include_str!("../../../evidence/parity/less/parent-selectors.lessjs.css");
    let output = LessCompiler::new().compile("parent-selectors.less", source)?;
    assert_eq!(
        output.css(),
        reference
            .replace("\r\n", "\n")
            .replace(",\n  ", ", ")
            .replace(",\n", ", ")
    );
    Ok(())
}

#[test]
fn variable_interpolation_matches_frozen_lessjs_output() -> anyhow::Result<()> {
    let source = include_str!("../../../evidence/parity/less/interpolation.less");
    let reference = include_str!("../../../evidence/parity/less/interpolation.lessjs.css");
    let output = LessCompiler::new().compile("interpolation.less", source)?;
    assert_eq!(
        output.css(),
        reference.replace("\r\n", "\n").replace(",\n", ", ")
    );
    assert_eq!(
        output
            .source_map()
            .iter()
            .find(|item| item.generated_line() == 2)
            .map(|item| (item.source_file(), item.source_line())),
        Some(("interpolation.less", 13)),
    );
    Ok(())
}

#[test]
fn variable_interpolation_preserves_diagnostics_and_limits() {
    let compiler = LessCompiler::new();
    for (source, line, column) in [
        (".x-@{name} { @name: private; padding: 2px; }", 1, 4),
        (".x {\n  content: \"按钮 @{name}\";\n}", 2, 16),
    ] {
        assert_eq!(
            compiler.compile("bad.less", source).err(),
            Some(LessError::UndefinedVariable {
                file: "bad.less".into(),
                line,
                column,
                name: "name".into(),
            })
        );
    }
    assert!(matches!(
        compiler.compile("cycle.less", r#"@name: "@{name}"; .x { content: @name; }"#),
        Err(LessError::CircularVariable { name, .. }) if name == "name"
    ));
    assert!(matches!(
        compiler.compile("bad.less", "@n: 4px; .x { border-width: @{n}; }"),
        Err(LessError::Syntax { .. })
    ));
    let mut source = String::from("@v0: a;\n");
    for i in 1..=21 {
        use std::fmt::Write as _;
        let n = i - 1;
        let _ = writeln!(source, "@v{i}: ~\"@{{v{n}}}@{{v{n}}}\";");
    }
    source.push_str(".@{v21} { padding: 1px; }");
    assert!(matches!(
        compiler.compile("large.less", &source),
        Err(LessError::Syntax { message, .. }) if message == "interpolated text is too large"
    ));
}

#[test]
fn rejects_excessive_repeated_parent_products() {
    let compiler = LessCompiler::new();
    for repeats in [20, 64] {
        let source = format!(
            ".a,.b {{\n  {}& {{ color: red; }}\n}}",
            "& + ".repeat(repeats)
        );
        let result = compiler.compile("parent-limit.less", &source);
        assert_eq!(
            result.err(),
            Some(LessError::Syntax {
                file: "parent-limit.less".into(),
                line: 2,
                column: 3,
                message: "expanded selector is too large".into(),
            })
        );
    }
}

#[test]
fn unsupported_mixed_functional_parent_reports_its_position() {
    let result =
        LessCompiler::new().compile("functional.less", ".a, .b {\n  &:not(&) { color: red; }\n}");
    assert_eq!(
        result.err(),
        Some(LessError::Syntax {
            file: "functional.less".into(),
            line: 2,
            column: 3,
            message: "multiple parent alternatives inside a complex selector function".into(),
        })
    );
}

#[test]
fn rejects_excessive_selector_expansion() {
    let source = format!("{}color: red;{}", ".one,.two {".repeat(30), "}".repeat(30));
    let result = LessCompiler::new().compile("nested.less", &source);
    assert!(
        matches!(result, Err(LessError::Syntax { message, .. }) if message == "expanded selector is too large")
    );
}

#[test]
fn invalid_non_ascii_hex_in_a_color_function_does_not_panic() -> anyhow::Result<()> {
    let output = LessCompiler::new().compile("hex.less", "button { color: tint(#aéxyz, 20%); }")?;
    assert!(output.css().contains("tint(#aéxyz, 20%)"));
    Ok(())
}

#[test]
fn color_functions_match_frozen_lessjs_output() -> anyhow::Result<()> {
    let source = include_str!("../../../evidence/parity/less/color-functions.less");
    let reference = include_str!("../../../evidence/parity/less/color-functions.lessjs.css");
    let output = LessCompiler::new().compile("color-functions.less", source)?;
    assert_eq!(output.css(), reference.replace("\r\n", "\n"));
    assert_eq!(
        output
            .source_map()
            .iter()
            .find(|item| item.generated_line() == 2)
            .map(|item| (item.source_file(), item.source_line())),
        Some(("color-functions.less", 5)),
    );
    Ok(())
}

#[test]
fn nested_color_functions_preserve_variable_diagnostics_and_expansion_limits() {
    let compiler = LessCompiler::new();
    let source = ".x { color: tint(mix(#fff, @missing), 20%); }";
    assert_eq!(
        compiler.compile("colors.less", source).err(),
        Some(LessError::UndefinedVariable {
            file: "colors.less".into(),
            line: 1,
            column: source.find("@missing").unwrap_or(0) + 1,
            name: "missing".into(),
        }),
    );
    assert!(matches!(
        compiler.compile("cycle.less", "@a: tint(@b, 50%); @b: @a; .x { color: mix(@a, #fff); }"),
        Err(LessError::CircularVariable { name, .. }) if name == "a"
    ));
    let deep = format!(
        ".x {{ color: {}#fff{}; }}",
        "tint(".repeat(128),
        ", 50%)".repeat(128)
    );
    assert!(matches!(
        compiler.compile("deep.less", &deep),
        Err(LessError::Syntax { message, .. }) if message == "value expansion is too deep"
    ));
    let large = format!(".x {{ color: mix(#fff, {}); }}", "x".repeat(1024 * 1024));
    assert!(matches!(
        compiler.compile("large.less", &large),
        Err(LessError::Syntax { message, .. }) if message == "color expression is too large"
    ));
}
