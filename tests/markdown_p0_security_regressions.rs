//! P0 security & correctness regression tests for GFM HTML XSS sanitization.

extern crate apex as apex_base;
use apex_base::markdown::{GfmBlock, parse_gfm_blocks};

#[test]
fn gfm_html_sanitizer_strips_event_handlers_javascript_uris_and_dangerous_tags() {
    let md = "\
<img src=\"x\" onerror=\"alert(1)\" onclick='evil()' onload=hack()>\n\
<a href=\"javascript:alert(2)\" title=\"ok\">link</a>\n\
<iframe src=\"https://evil.test\"></iframe><object data=\"x\"></object><embed src=\"y\">\n\
<script>alert(3)</script><p>safe</p>";

    let blocks = parse_gfm_blocks(md);
    assert_eq!(blocks.len(), 4);
    for block in &blocks {
        if let GfmBlock::SanitizedHtml(html) = block {
            let lower = html.to_ascii_lowercase();
            assert!(!lower.contains("onerror"), "leaked onerror: {html}");
            assert!(!lower.contains("onclick"), "leaked onclick: {html}");
            assert!(!lower.contains("onload"), "leaked onload: {html}");
            assert!(
                !lower.contains("javascript:"),
                "leaked javascript URI: {html}"
            );
            assert!(!lower.contains("<script"), "leaked script: {html}");
            assert!(!lower.contains("<iframe"), "leaked iframe: {html}");
            assert!(!lower.contains("<object"), "leaked object: {html}");
            assert!(!lower.contains("<embed"), "leaked embed: {html}");
        }
    }
    // 确认安全文本与安全属性保留。
    assert!(matches!(&blocks[1], GfmBlock::SanitizedHtml(h) if h.contains("title=\"ok\"")));
    assert!(matches!(&blocks[3], GfmBlock::SanitizedHtml(h) if h == "<p>safe</p>"));
}
