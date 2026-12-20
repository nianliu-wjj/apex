//! Selection, history limits, IME cancellation, and viewport invalid inputs.
use apex::editor::{
    ChangeSet, EditorState, EditorViewport, ImeComposition, Selection, SelectionRange, Transaction,
};

#[test]
fn selections_ime_and_nonhistory_transactions() -> Result<(), Box<dyn std::error::Error>> {
    let reverse = SelectionRange::new(5, 1);
    assert_eq!(
        (
            reverse.anchor(),
            reverse.head(),
            reverse.from(),
            reverse.to()
        ),
        (5, 1, 1, 5)
    );
    assert!(!reverse.is_empty());
    assert!(Selection::multi(vec![], 10).primary().is_empty());
    let selection = Selection::multi(vec![SelectionRange::caret(2), SelectionRange::caret(0)], 9);
    assert_eq!(selection.primary().head(), 2);
    let ime = ImeComposition::new(2, "中", 99);
    assert_eq!(
        (ime.anchor_byte(), ime.preedit(), ime.cursor_in_preedit()),
        (2, "中", 3)
    );
    let state = EditorState::new("abc").set_ime_preedit("中", 3);
    assert!(state.ime().is_some());
    assert!(state.set_ime_preedit("", 0).ime().is_none());
    let next = state.apply(
        Transaction::new(ChangeSet::empty(3))
            .with_selection(selection)
            .record_history(false),
    )?;
    assert_eq!(next.selection().ranges().len(), 2);
    assert!(next.ime().is_none());
    assert!(next.undo()?.is_none());
    assert!(next.redo()?.is_none());
    assert!(
        EditorState::new("a")
            .with_selection(Selection::single(SelectionRange::caret(9)))
            .insert_at_cursors("x")
            .is_err()
    );
    Ok(())
}

#[test]
fn undo_capacity_and_redo_invalidation() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = EditorState::default();
    for _ in 0..257 {
        state = state.insert_at_cursors("a")?;
    }
    for _ in 0..256 {
        state = state.undo()?.ok_or("expected undo")?;
    }
    assert_eq!(state.doc().to_string_owned(), "a");
    assert!(state.undo()?.is_none());
    state = state.redo()?.ok_or("expected redo")?;
    state = state.insert_at_cursors("b")?;
    assert!(state.redo()?.is_none());
    assert!(state.revision() > 257);
    Ok(())
}

#[test]
fn viewport_clamps_and_anchors_measurements() -> Result<(), Box<dyn std::error::Error>> {
    assert!(EditorViewport::new(10, f64::NAN, 0).is_err());
    let mut viewport = EditorViewport::new(10, 10.0, 0)?;
    for y in [f64::NAN, f64::INFINITY, -1.0] {
        viewport.set_scroll_y(y, 20.0);
        assert_eq!(viewport.scroll_y(), 0.0);
    }
    viewport.set_scroll_y(999.0, 20.0);
    assert_eq!(viewport.scroll_y(), 80.0);
    viewport.measure_line(0, 20.0)?;
    assert_eq!(viewport.scroll_y(), 90.0);
    let visible = viewport.visible_lines(20.0);
    assert_eq!(viewport.top_gap(&visible), 90.0);
    assert_eq!(viewport.top_gap(&(99..100)), 0.0);
    assert!(viewport.measure_line(99, 10.0).is_err());
    assert!(viewport.measure_line(0, -1.0).is_err());
    Ok(())
}
