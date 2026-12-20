//! URL, HTML, SVG, and canonical asset path trust boundaries.

extern crate apex as apex_base;
use apex_base::markdown::*;
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn url_html_and_svg_sanitizers_handle_obfuscation_and_incomplete_markup() {
    for bad in [
        "",
        " JAVASCRIPT:alert(1)",
        "java\nscript:bad",
        "vbscript:x",
        "data:text/html,x",
        "ftp://example.test",
    ] {
        assert!(sanitize_url(bad).is_none());
    }
    for good in [
        "https://example.test",
        "http://example.test",
        "mailto:a@b",
        "#part",
        "/image",
        "./image",
        "../image",
        "image.png",
    ] {
        assert_eq!(sanitize_url(good).as_deref(), Some(good));
    }
    assert_eq!(
        sanitize_html_label(" <SCRIPT>bad</SCRIPT><style>bad</style><b>safe</b> "),
        "safe"
    );
    assert_eq!(sanitize_html_label("safe<script>unfinished"), "safe");
    let sanitized = sanitize_svg(
        "<svg onload='bad' onclick=bad><script>bad</script><foreignObject>bad</foreignObject><a href='JavaScript:bad'>safe</a></svg>",
    );
    assert!(!sanitized.to_ascii_lowercase().contains("script"));
    assert!(!sanitized.contains("onload"));
    assert!(!sanitized.contains("onclick"));
    assert!(!sanitized.contains("foreignObject"));
    assert!(sanitized.contains("safe"));
    assert_eq!(
        sanitize_svg("<svg one value='kept'>"),
        "<svg one value='kept'>"
    );
    assert_eq!(sanitize_svg("<svg onclick=\"unterminated"), "<svg");
}

#[test]
fn asset_paths_must_exist_inside_canonical_workspace() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!(
        "apex-markdown-paths-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir_all(root.join("workspace"))?;
    fs::write(root.join("workspace/image"), b"image")?;
    fs::write(root.join("outside"), b"outside")?;
    assert!(
        validate_local_asset_path(&root.join("workspace"), &root.join("workspace/image")).is_ok()
    );
    for (workspace, asset) in [
        (root.join("missing"), root.join("outside")),
        (root.join("workspace"), root.join("missing")),
        (root.join("workspace"), root.join("outside")),
    ] {
        assert!(
            !validate_local_asset_path(&workspace, &asset)
                .err()
                .ok_or("expected failure")?
                .to_string()
                .is_empty()
        );
    }
    fs::remove_dir_all(root)?;
    Ok(())
}
