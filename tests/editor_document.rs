//! Document coordinates, reversible change sets, and language helpers.

use apex::editor::{
    Change, ChangeSet, EditorError, LineEnding, MapAssoc, Rope, find_all, highlight_rust,
    normalize_to_lf, replace_all_changeset, restore_line_ending,
};

#[test]
fn edits_compose_and_invert_without_losing_utf8_or_touching_the_original() -> Result<(), EditorError>
{
    let original = Rope::from_str("a\u{754c}bc");
    let first = ChangeSet::new(original.len_bytes(), vec![Change::new(1, 4, "XY")?])?;
    let mid = first.apply(&original)?;
    assert_eq!(mid.to_string_owned(), "aXYbc");
    let second = ChangeSet::new(
        mid.len_bytes(),
        vec![Change::new(2, 2, "\u{e9}")?, Change::new(4, 5, "!")?],
    )?;
    assert_eq!(second.map_pos(2, MapAssoc::Before), 2);
    assert_eq!(second.map_pos(2, MapAssoc::After), 4);
    assert_eq!(first.map_pos(3, MapAssoc::Before), 1);
    assert_eq!(first.map_pos(3, MapAssoc::After), 3);
    assert_eq!(first.map_pos(6, MapAssoc::After), 5);
    let combined = first.compose(&second, &original)?;
    let final_doc = combined.apply(&original)?;
    assert_eq!(final_doc.to_string_owned(), "aX\u{e9}Yb!");
    assert_eq!(
        final_doc.to_string_owned(),
        second.apply(&mid)?.to_string_owned()
    );
    assert_eq!(
        combined
            .invert(&original)?
            .apply(&final_doc)?
            .to_string_owned(),
        original.to_string_owned()
    );
    assert_eq!(
        first.compose(&ChangeSet::empty(mid.len_bytes()), &original)?,
        first
    );
    assert_eq!(
        ChangeSet::empty(original.len_bytes()).compose(&first, &original)?,
        first
    );
    assert!(matches!(
        first.compose(&ChangeSet::empty(0), &original),
        Err(EditorError::InvalidOffset { .. })
    ));
    assert!(matches!(
        first.apply(&mid),
        Err(EditorError::InvalidOffset { .. })
    ));
    assert!(matches!(
        first.invert(&mid),
        Err(EditorError::InvalidOffset { .. })
    ));
    assert!(matches!(
        Change::new(4, 1, ""),
        Err(EditorError::InvalidRange { .. })
    ));
    assert!(matches!(
        ChangeSet::new(3, vec![Change::new(2, 4, "")?]),
        Err(EditorError::InvalidRange { .. })
    ));
    assert!(matches!(
        ChangeSet::new(4, vec![Change::new(1, 3, "")?, Change::new(2, 3, "")?]),
        Err(EditorError::OverlappingChanges)
    ));
    Ok(())
}

#[test]
fn line_endings_search_and_replacements_preserve_byte_ranges() -> Result<(), EditorError> {
    let raw = "\u{754c} Ax aX\r\nax\r\n";
    let (lf, ending) = normalize_to_lf(raw);
    let doc = Rope::from_str(&lf);
    assert_eq!(ending, LineEnding::CrLf);
    assert_eq!(restore_line_ending(&lf, ending), raw);
    assert_eq!(normalize_to_lf(&lf), (lf.clone(), LineEnding::Lf));
    assert_eq!(restore_line_ending(&lf, LineEnding::Lf), lf);
    assert_eq!(doc.line_to_byte(1)?, 10);
    assert_eq!(doc.byte_to_line(10)?, 1);
    assert_eq!(doc.len_lines(), 3);
    assert!(!doc.is_char_boundary(1));
    assert!(matches!(
        doc.replace(1..3, "x"),
        Err(EditorError::InvalidRange { .. })
    ));
    assert!(matches!(
        doc.line_text(3),
        Err(EditorError::LineOutOfBounds { .. })
    ));
    let ranges: Vec<_> = find_all(&doc, "ax", false)
        .into_iter()
        .map(|m| m.start()..m.end())
        .collect();
    assert_eq!(ranges, [4..6, 7..9, 10..12]);
    assert_eq!(find_all(&doc, "ax", true).len(), 1);
    assert!(find_all(&doc, "", false).is_empty());
    let edits = replace_all_changeset(&doc, "ax", "\u{e9}", false)?;
    let replaced = edits.apply(&doc)?;
    assert_eq!(
        replaced.to_string_owned(),
        "\u{754c} \u{e9} \u{e9}\n\u{e9}\n"
    );
    assert_eq!(edits.invert(&doc)?.apply(&replaced)?.to_string_owned(), lf);
    Ok(())
}

#[test]
fn syntax_decorations_match_exact_tokens_not_substrings() {
    let text = "let letter = 42; // fn\n/* if */ \"let\"";
    let highlights = highlight_rust(text);
    let spans: Vec<_> = highlights
        .items()
        .iter()
        .map(|item| (&text[item.start()..item.end()], item.tag()))
        .collect();
    assert_eq!(
        spans,
        [
            ("let", "keyword"),
            ("42", "number"),
            ("// fn", "comment"),
            ("/* if */", "comment"),
            ("\"let\"", "string")
        ]
    );
}
