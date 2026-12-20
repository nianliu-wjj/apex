//! P0 security & correctness regression tests for `RichHtmlCodec` escaping, `IndentEngine::tabs`,
//! and Markdown `#` / `` ``` `` keyword lexing.

use apex::editor::{IndentEngine, RichHtmlCodec, SyntaxRegistry};

#[test]
fn rich_html_codec_escapes_html_entities_and_roundtrips_safely() {
    let input = ["<script>alert(1)</script> & \"quotes\"", "a < b && c > d"];
    let html = RichHtmlCodec::paragraphs_to_html(&input);
    assert!(!html.contains("<script>"));
    assert!(html.contains("&lt;script&gt;"));
    assert!(html.contains("&amp;"));
    let restored = RichHtmlCodec::html_to_paragraphs(&html);
    assert_eq!(
        restored,
        vec![
            String::from("<script>alert(1)</script> & \"quotes\""),
            String::from("a < b && c > d"),
        ]
    );
}

#[test]
fn indent_engine_supports_tabs_and_markdown_keywords_lex_cleanly()
-> Result<(), Box<dyn std::error::Error>> {
    let tab_indent = IndentEngine::tabs(4);
    assert_eq!(tab_indent.auto_indent_after_newline("fn main() {"), "\t");

    let reg = SyntaxRegistry::with_extended_builtins();
    let (lines, done) = reg.highlight_budgeted("markdown", &["## Title", "```rust"], 0, 100)?;
    assert!(done);
    assert!(lines[0].iter().any(|t| t.kind() == "keyword"));
    assert!(lines[1].iter().any(|t| t.kind() == "keyword"));
    Ok(())
}
