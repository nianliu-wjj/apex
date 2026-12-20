//! UTF-8 rope boundaries, chunk transitions, and persistent edits.
use apex::editor::{EditorError, Rope};

#[test]
fn empty_and_utf8_ranges_are_validated() -> Result<(), EditorError> {
    let empty = Rope::default();
    assert!(empty.is_empty());
    assert_eq!(empty.len_lines(), 1);
    assert_eq!(empty.line_text(0)?, "");
    assert_eq!(empty.replace(0..0, "中")?.to_string_owned(), "中");
    let doc = Rope::from_str("a中\nb");
    for offset in [0, 1, 4, 5, 6] {
        assert!(doc.is_char_boundary(offset));
    }
    for offset in [2, 3, 7] {
        assert!(!doc.is_char_boundary(offset));
    }
    assert_eq!(doc.byte_to_line(6)?, 1);
    assert!(doc.byte_to_line(7).is_err());
    assert!(doc.line_to_byte(2).is_err());
    for range in [std::ops::Range { start: 3, end: 2 }, 0..7, 2..4, 1..3] {
        assert!(doc.slice_to_string(range.clone()).is_err());
        assert!(doc.replace(range, "x").is_err());
    }
    assert_eq!(doc.slice_to_string(1..1)?, "");
    assert_ne!(doc, Rope::from_str("abcdef"));
    assert_ne!(doc, Rope::from_str("a中\nc"));
    Ok(())
}

#[test]
fn chunk_crossing_edits_match_string_and_preserve_snapshot() -> Result<(), EditorError> {
    let text = format!(
        "{}中\n{}\n{}",
        "a".repeat(4095),
        "b".repeat(5000),
        "c".repeat(9000)
    );
    let doc = Rope::from_str(&text);
    assert_eq!(doc.line_to_byte(1)?, 4099);
    assert_eq!(doc.line_text(1)?, "b".repeat(5000));
    for (range, replacement) in [
        (0..0, "前"),
        (4095..9000, "中间"),
        (text.len()..text.len(), "后"),
        (0..text.len(), ""),
        (1..2, &"界".repeat(4000)),
    ] {
        let mut expected = text.clone();
        expected.replace_range(range.clone(), replacement);
        assert_eq!(doc.replace(range, replacement)?.to_string_owned(), expected);
        assert_eq!(doc.to_string_owned(), text);
    }
    Ok(())
}

#[test]
fn unicode_clusters_cross_rope_chunk_boundaries() {
    for (prefix, cluster) in [(4095, "e\u{301}"), (4091, "👩‍💻"), (4092, "🇨🇳")] {
        let text = format!("{}{cluster}界", "x".repeat(prefix));
        let doc = Rope::from_str(&text);
        let end = prefix + cluster.len();
        assert_eq!(doc.adjacent_grapheme(prefix, false), Some(end), "{cluster}");
        assert_eq!(doc.adjacent_grapheme(end, true), Some(prefix), "{cluster}");
        assert_eq!(doc.floor_grapheme_boundary(end), Some(end));
        for (byte, _) in cluster.char_indices() {
            assert_eq!(doc.floor_grapheme_boundary(prefix + byte), Some(prefix));
        }
        assert_eq!(doc.adjacent_grapheme(0, true), None);
        assert_eq!(doc.adjacent_grapheme(text.len(), false), None);
        let span = prefix - 1..text.len();
        let count = 2 + cluster.chars().count();
        assert_eq!(doc.char_count(span.clone()), Some(count));
        assert_eq!(doc.byte_at_char(span.clone(), count - 1), Some(end));
        assert_eq!(doc.byte_at_char(span, usize::MAX), Some(text.len()));
    }
}
