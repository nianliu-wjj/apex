//! Integration tests verifying million-line Rope opening/scrolling/editing, ChangeSet mapping,
//! multi-cursor edits, undo/redo, DecorationSet mapping, and IME isolation.

use std::time::{Duration, Instant};

use apex::editor::{
    Change, ChangeSet, Decoration, DecorationKind, DecorationSet, EditorState, EditorViewport,
    Selection, SelectionRange, Transaction,
};

#[test]
fn million_line_document_opens_scrolls_and_edits_fast() -> Result<(), Box<dyn std::error::Error>> {
    // Build a real 1,000,000-line UTF-8 document.
    let line = "fn apex_row() { let x = 42; }\n";
    let mut big = String::with_capacity(line.len() * 1_000_000);
    for _ in 0..1_000_000 {
        big.push_str(line);
    }

    let start = Instant::now();
    let state = EditorState::new(&big);
    assert_eq!(state.doc().len_lines(), 1_000_001);

    // Edit near line 500,000 using copy-on-write chunks.
    let mid_byte = state.doc().line_to_byte(500_000)?;
    let tx = Transaction::new(ChangeSet::new(
        state.doc().len_bytes(),
        vec![Change::new(mid_byte, mid_byte, "// edited\n")?],
    )?);
    let edited = state.apply(tx)?;
    assert_eq!(edited.doc().len_lines(), 1_000_002);
    assert_eq!(edited.doc().line_text(500_000)?, "// edited");

    // Virtualize viewport across 1,000,002 lines with O(log n) visibility & anchoring.
    let mut viewport = EditorViewport::new(edited.doc().len_lines(), 20.0, 4)?;
    viewport.set_scroll_y(10_000_000.0, 600.0);
    let visible = viewport.visible_lines(600.0);
    assert!(visible.len() <= 40);
    assert!(visible.start >= 499_990);
    viewport.measure_line(10, 80.0)?;
    assert!((viewport.scroll_y() - 10_000_060.0).abs() < 0.01);

    // Undo restores exact original line count.
    let undone = edited.undo()?.ok_or("expected undo state")?;
    assert_eq!(undone.doc().len_lines(), 1_000_001);
    assert!(start.elapsed() < Duration::from_secs(15));
    Ok(())
}

#[test]
fn multi_cursor_decorations_compose_and_ime_preedit_stay_consistent()
-> Result<(), Box<dyn std::error::Error>> {
    let base = EditorState::new("alpha beta gamma")
        .with_decorations(DecorationSet::from_items(vec![Decoration::new(
            6,
            10,
            DecorationKind::Syntax,
            "keyword",
        )]))
        .with_selection(Selection::multi(
            vec![SelectionRange::caret(0), SelectionRange::caret(11)],
            0,
        ));

    // IME preedit does not alter committed document text.
    let composing = base.set_ime_preedit("你好", 6);
    assert_eq!(composing.doc().to_string_owned(), "alpha beta gamma");
    assert_eq!(composing.ime().map(|i| i.preedit()), Some("你好"));

    // Multi-cursor insertion maps both cursors and the "beta" decoration forward.
    let inserted = composing.insert_at_cursors(">")?;
    assert_eq!(inserted.doc().to_string_owned(), ">alpha beta >gamma");
    assert!(inserted.ime().is_none());
    let dec = &inserted.decorations().items()[0];
    assert_eq!((dec.start(), dec.end()), (7, 11));
    assert_eq!(
        inserted.doc().slice_to_string(dec.start()..dec.end())?,
        "beta"
    );

    // Undo + Redo roundtrip.
    let undone = inserted.undo()?.ok_or("undo")?;
    assert_eq!(undone.doc().to_string_owned(), "alpha beta gamma");
    let redone = undone.redo()?.ok_or("redo")?;
    assert_eq!(redone.doc().to_string_owned(), ">alpha beta >gamma");

    // Compose two sequential ChangeSets.
    let cs1 = ChangeSet::new(base.doc().len_bytes(), vec![Change::new(0, 5, "ALPHA")?])?;
    let cs2 = ChangeSet::new(cs1.new_len(), vec![Change::new(5, 5, "!")?])?;
    let composed = cs1.compose(&cs2, base.doc())?;
    assert_eq!(
        composed.apply(base.doc())?.to_string_owned(),
        "ALPHA! beta gamma"
    );
    Ok(())
}

#[test]
fn search_replace_crlf_preservation_rust_highlighting_and_lsp_hooks_work()
-> Result<(), Box<dyn std::error::Error>> {
    use apex::editor::{
        DiagnosticSeverity, LanguageClient, LineEnding, LspDiagnostic, LspHover,
        detect_line_ending, diagnostics_to_decorations, find_all, highlight_rust, normalize_to_lf,
        replace_all_changeset, restore_line_ending,
    };

    // 1. CRLF 检测、归一化编辑与保存还原。
    let raw = "fn main() {\r\n    let value = 42;\r\n}\r\n";
    assert_eq!(detect_line_ending(raw), LineEnding::CrLf);
    let (normalized, ending) = normalize_to_lf(raw);
    assert_eq!(ending, LineEnding::CrLf);
    assert!(!normalized.contains('\r'));
    assert_eq!(restore_line_ending(&normalized, ending), raw);

    // 2. 原子查找替换 ChangeSet + 撤销。
    let state = EditorState::new(&normalized);
    let hits = find_all(state.doc(), "value", true);
    assert_eq!(hits.len(), 1);
    let cs = replace_all_changeset(state.doc(), "value", "total", true)?;
    let replaced = state.apply(Transaction::new(cs))?;
    assert!(replaced.doc().to_string_owned().contains("let total = 42;"));
    let restored = replaced.undo()?.ok_or("expected undo")?;
    assert_eq!(restored.doc().to_string_owned(), normalized);

    // 3. Rust 语法高亮装饰。
    let hl = highlight_rust(&normalized);
    assert!(hl.items().iter().any(|d| d.tag() == "keyword"));
    assert!(hl.items().iter().any(|d| d.tag() == "number"));

    // 4. LSP 诊断与悬停回调转 DecorationSet。
    struct MockLsp;
    impl LanguageClient for MockLsp {
        fn diagnostics(&self, _version: u64, _doc: &apex::editor::Rope) -> Vec<LspDiagnostic> {
            vec![LspDiagnostic::new(
                0,
                2,
                DiagnosticSeverity::Warning,
                "unused fn",
            )]
        }

        fn hover(&self, _doc: &apex::editor::Rope, byte_offset: usize) -> Option<LspHover> {
            Some(LspHover::new(byte_offset..byte_offset + 2, "fn main()"))
        }
    }

    let lsp = MockLsp;
    let diags = lsp.diagnostics(state.revision(), state.doc());
    let decos = diagnostics_to_decorations(&diags);
    assert_eq!(decos.items().len(), 1);
    assert_eq!(decos.items()[0].kind(), DecorationKind::DiagnosticWarning);
    assert_eq!(
        lsp.hover(state.doc(), 0).map(|h| h.contents().to_owned()),
        Some(String::from("fn main()"))
    );
    Ok(())
}
