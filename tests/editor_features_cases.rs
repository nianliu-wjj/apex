//! Search byte offsets, line endings, lexer recovery, and all diagnostic severities.
use apex::editor::*;

#[test]
fn unicode_search_and_line_endings_roundtrip() -> Result<(), EditorError> {
    for text in ["", "a\nb", "a\r\nb"] {
        let (lf, ending) = normalize_to_lf(text);
        assert_eq!(restore_line_ending(&lf, ending), text);
    }
    let doc = Rope::from_str("中AbC abc中");
    assert!(find_all(&doc, "", false).is_empty());
    let hits = find_all(&doc, "ABC", false);
    assert_eq!(
        hits.iter()
            .map(|h| (h.start(), h.end()))
            .collect::<Vec<_>>(),
        vec![(3, 6), (7, 10)]
    );
    assert_eq!(find_all(&doc, "中", true).len(), 2);
    assert!(find_all(&doc, "missing", true).is_empty());
    let changes = replace_all_changeset(&doc, "abc", "X", false)?;
    assert_eq!(changes.apply(&doc)?.to_string_owned(), "中X X中");
    Ok(())
}

#[test]
fn lexer_recovers_and_diagnostics_keep_metadata() {
    let source = "let x = 12_3; /* closed */ // line\n \"a\\\"b\" name \"unfinished";
    let spans = highlight_rust(source);
    for tag in ["keyword", "number", "comment", "string"] {
        assert!(spans.items().iter().any(|d| d.tag() == tag));
    }
    assert_eq!(highlight_rust("/* unfinished").items()[0].end(), 13);
    assert!(highlight_rust("").items().is_empty());
    let diagnostics: Vec<_> = [
        DiagnosticSeverity::Error,
        DiagnosticSeverity::Warning,
        DiagnosticSeverity::Info,
    ]
    .into_iter()
    .map(|severity| LspDiagnostic::new(4, 1, severity, "message"))
    .collect();
    for diagnostic in &diagnostics {
        assert_eq!(
            (diagnostic.start(), diagnostic.end(), diagnostic.message()),
            (1, 4, "message")
        );
    }
    assert_eq!(diagnostics[0].severity(), DiagnosticSeverity::Error);
    let set = diagnostics_to_decorations(&diagnostics);
    assert_eq!(
        set.items().iter().map(|d| d.kind()).collect::<Vec<_>>(),
        vec![
            DecorationKind::DiagnosticError,
            DecorationKind::DiagnosticWarning,
            DecorationKind::Annotation
        ]
    );
    let hover = LspHover::new(1..4, "docs");
    assert_eq!(hover.range(), &(1..4));
    assert_eq!(hover.contents(), "docs");
    let errors = [
        EditorError::InvalidOffset {
            offset: 2,
            doc_len: 1,
        },
        EditorError::InvalidRange {
            start: 2,
            end: 1,
            doc_len: 1,
        },
        EditorError::OverlappingChanges,
        EditorError::LineOutOfBounds {
            line: 2,
            line_count: 1,
        },
    ];
    for error in errors {
        assert!(!error.to_string().is_empty());
    }
}
