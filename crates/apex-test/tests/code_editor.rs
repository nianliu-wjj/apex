//! Functional editing in the real headless renderer (not a reviewed golden baseline).

use apex::components::widgets::CodeEditor;
use apex::components::{Role, TextCommand};
use apex::core::{Color, PhysicalSize, Point};
use apex::reactive::Reactive;
use apex_test::Harness;

type TestResult = Result<(), Box<dyn std::error::Error>>;
const SIZE: PhysicalSize = PhysicalSize::new(300, 140);
const WHITE: Color = Color::rgb(255, 255, 255);

#[test]
fn code_editor_empty_document_renders_gutter_caret_and_edits_graphemes() -> TestResult {
    let editor = CodeEditor::new("");
    let model = editor.clone();
    let mut harness = Harness::new(SIZE, 1.0, WHITE, Reactive::default(), move || {
        model.view("Source", false).height(132.0)
    })?;
    let query = harness.query()?;
    let id = query.find_by_role(Role::CodeEditor).ok_or("editor")?;
    assert_eq!(query.find_by_label("Source"), Some(id));
    assert!(query.find_by_role(Role::Presentation).is_some());
    assert_eq!((*editor.status().line(), *editor.status().column()), (1, 1));
    let unfocused = harness.pixels().to_vec();
    assert!(harness.click(Point::new(49.0, 11.0))?);
    assert_ne!(harness.pixels(), unfocused);
    assert!(harness.edit_text(TextCommand::Insert("a👩‍💻"))?);
    assert!(harness.edit_text(TextCommand::Submit)?);
    assert!(harness.edit_text(TextCommand::Commit("界"))?);
    assert_eq!(editor.text(), "a👩‍💻\n界");
    assert_eq!((*editor.status().line(), *editor.status().column()), (2, 2));
    for _ in 0..3 {
        assert!(harness.edit_text(TextCommand::Backspace)?);
    }
    assert_eq!(editor.text(), "a");
    assert_eq!((*editor.status().line(), *editor.status().column()), (1, 2));
    Ok(())
}

#[test]
fn code_editor_crlf_selection_and_ime_commit_are_atomic() -> TestResult {
    let editor = CodeEditor::new("a\r\nb\r\n");
    let model = editor.clone();
    let mut harness = Harness::new(SIZE, 1.0, WHITE, Reactive::default(), move || {
        model.view("Source", false).height(132.0)
    })?;
    assert!(harness.click(Point::new(49.0, 11.0))?);
    harness.edit_text(TextCommand::Start(false))?;
    assert_eq!(*editor.status().head(), 0);
    assert!(harness.edit_text(TextCommand::End(true))?);
    let before = editor.status();
    let committed_pixels = harness.pixels().to_vec();
    assert!(harness.edit_text(TextCommand::Preedit {
        text: "かな",
        cursor: Some((0, "か".len())),
    })?);
    assert_ne!(harness.pixels(), committed_pixels);
    assert_eq!(editor.text(), "a\r\nb\r\n");
    assert_eq!(editor.status(), before);
    assert!(!harness.edit_text(TextCommand::Backspace)?);
    assert!(harness.edit_text(TextCommand::CancelComposition)?);
    assert_eq!(harness.pixels(), committed_pixels);
    assert!(harness.edit_text(TextCommand::Preedit {
        text: "kana",
        cursor: None,
    })?);
    assert!(harness.edit_text(TextCommand::Commit("仮名\n"))?);
    assert_eq!(editor.text(), "仮名\r\n\r\nb\r\n");
    assert_eq!((*editor.status().line(), *editor.status().column()), (2, 1));
    assert!(harness.edit_text(TextCommand::Undo)?);
    assert_eq!(editor.text(), "a\r\nb\r\n");
    assert_eq!(editor.status(), before);
    assert!(harness.edit_text(TextCommand::Redo)?);
    assert_eq!(editor.text(), "仮名\r\n\r\nb\r\n");
    Ok(())
}
