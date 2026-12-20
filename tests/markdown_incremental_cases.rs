//! Dirty block replacement, retained IDs, syntax marker visibility, and append/delete.

extern crate apex as apex_base;
use apex_base::markdown::IncrementalDocument;

#[test]
fn line_mapping_and_empty_append_delete_keep_valid_documents()
-> Result<(), Box<dyn std::error::Error>> {
    let mut empty = IncrementalDocument::default();
    assert_eq!(empty.serialize_markdown(), "");
    assert_eq!(empty.patch_lines(0, 0, "# Title"), 0..1);
    let block = &empty.blocks()[0];
    assert_eq!(
        (block.start_line(), block.end_line(), block.raw()),
        (0, 1, "# Title")
    );
    assert!(!format!("{:?}", block.block()).is_empty());
    assert!(empty.block_at_line(99).is_none());
    let mut doc = IncrementalDocument::from_source(
        "# Title\n\n**bold**\n\n```rust\n\ncode\n```\n\n$$\n\nx\n$$",
    );
    assert_eq!(doc.blocks().len(), 4);
    let first = doc.blocks()[0].block_id();
    let last = doc.blocks()[3].block_id();
    let markers = doc.active_syntax_decorations(2);
    assert!(
        markers
            .iter()
            .any(|m| m.marker() == "**" && m.line() == 2 && m.revealed())
    );
    assert!(markers.iter().any(|m| m.marker() == "# " && !m.revealed()));
    assert!(markers.iter().any(|m| m.marker() == "```"));
    doc.patch_lines(2, 3, "plain\nsecond");
    assert_eq!(doc.blocks()[0].block_id(), first);
    assert_eq!(doc.blocks()[3].block_id(), last);
    assert_eq!(doc.blocks()[3].start_line(), 10);
    doc.patch_lines(0, 1, "");
    assert!(!doc.serialize_markdown().contains("# Title"));
    doc.patch_lines(99, 99, "appended");
    assert!(doc.serialize_markdown().ends_with("appended"));
    Ok(())
}
