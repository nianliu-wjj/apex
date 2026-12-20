//! Incremental document boundaries and safe presentation input.

extern crate apex as apex_base;
use apex_base::markdown::{
    IncrementalDocument, layout_flowchart, parse_flowchart, parse_markdown, sanitize_html_label,
    sanitize_url,
};

#[test]
fn replacing_one_block_with_two_moves_following_lines_without_reparsing_them()
-> Result<(), &'static str> {
    let mut document = IncrementalDocument::from_source("# Title\n\nOriginal\n\nLast paragraph\n");
    let header = document.block_at_line(0).ok_or("header")?.block_id();
    let last = document.block_at_line(4).ok_or("last")?.block_id();
    assert!(document.block_at_line(99).is_none());
    assert_eq!(
        document.patch_lines(2, 3, "New first\n\nNew second\n"),
        1..3
    );
    assert_eq!(
        document.block_at_line(0).map(|block| block.block_id()),
        Some(header)
    );
    assert_eq!(
        document.blocks().last().map(|block| block.block_id()),
        Some(last)
    );
    assert!(
        document
            .blocks()
            .last()
            .is_some_and(|block| block.start_line() > 4)
    );
    let reparsed = parse_markdown(&document.serialize_markdown());
    assert_eq!(
        reparsed.iter().collect::<Vec<_>>(),
        document
            .blocks()
            .iter()
            .map(|b| b.block())
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn safe_url_forms_and_plain_label_markup_are_handled_independently() {
    for safe in [
        "http://example.test",
        "mailto:docs@example.test",
        "#anchor",
        "/img/icon.svg",
        "./images/icon.svg",
        "../images/icon.svg",
        "images/icon.svg",
    ] {
        assert_eq!(sanitize_url(&format!(" {safe} ")).as_deref(), Some(safe));
    }
    for rejected in ["", " \t\n", "ftp://example.test", "data:text/plain,x"] {
        assert_eq!(sanitize_url(rejected), None);
    }
    assert_eq!(
        sanitize_html_label("  <b>Title</b><style>unused</style><i> text</i>  "),
        "Title text"
    );
    assert!(layout_flowchart(&parse_flowchart("flowchart TD\n"), 8.0, 16.0).is_empty());
}
