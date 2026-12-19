//! P0 regression tests for `IconRegistry::register_sanitized_svg` XSS/character-set validation.

use apex::components::IconRegistry;

#[test]
fn svg_sanitizer_rejects_javascript_uris_and_disallowed_path_chars() {
    let mut reg = IconRegistry::with_builtins();
    assert!(
        reg.register_sanitized_svg(
            "bad-js",
            r#"<svg><a href="javascript:alert(1)"><path d="M0 0 L10 10 Z"/></a></svg>"#
        )
        .is_err()
    );
    assert!(
        reg.register_sanitized_svg(
            "bad-path",
            r#"<svg><path onclick="evil()" d="M0 0; alert(1)"/></svg>"#
        )
        .is_err()
    );
    assert!(
        reg.register_sanitized_svg(
            "safe-icon",
            r#"<svg><script>alert(1)</script><path onclick="ignored()" d="M2 12 L22 12"/></svg>"#
        )
        .is_ok()
    );
}
