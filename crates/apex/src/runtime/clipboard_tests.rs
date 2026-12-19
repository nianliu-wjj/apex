use std::path::PathBuf;

use anyhow::Context as _;
use apex::text::TextSystem;

use super::*;
use crate::runtime::{Element, PhysicalSize, Scene};

#[derive(Default)]
struct TestClipboard {
    value: String,
    fail_write: bool,
    reads: usize,
    writes: usize,
}

impl Clipboard for TestClipboard {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        self.reads += 1;
        Ok(self.value.clone())
    }

    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.writes += 1;
        if self.fail_write {
            return Err(ClipboardError::ClipboardOccupied);
        }
        self.value = text.into();
        Ok(())
    }

    fn write_html(&mut self, _: &str, _: Option<&str>) -> Result<(), ClipboardError> {
        Err(ClipboardError::ClipboardNotSupported)
    }

    fn read_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError> {
        Err(ClipboardError::ClipboardNotSupported)
    }
}

#[test]
fn cut_keeps_selection_until_write_succeeds_and_copy_does_not_change_model() -> anyhow::Result<()> {
    let mut ui = editor()?;
    let mut clipboard = TestClipboard {
        fail_write: true,
        ..TestClipboard::default()
    };
    assert!(matches!(
        ClipboardEdit::Cut.apply(&mut ui, &mut clipboard),
        Err(ClipboardError::ClipboardOccupied)
    ));
    assert_eq!(ui.selected_text(), Some("你👍🏽"));
    clipboard.fail_write = false;
    assert!(!ClipboardEdit::Copy.apply(&mut ui, &mut clipboard)?);
    assert_eq!(ui.selected_text(), Some("你👍🏽"));
    assert!(ClipboardEdit::Cut.apply(&mut ui, &mut clipboard)?);
    let field = ui.focused().context("focused field")?;
    assert_eq!(ui.input_value(field), Some(""));
    assert_eq!(clipboard.value, "你👍🏽");
    assert!(ClipboardEdit::Paste.apply(&mut ui, &mut clipboard)?);
    assert_eq!(ui.input_value(field), Some("你👍🏽"));
    assert!(ui.edit_text(TextCommand::Undo));
    assert_eq!(ui.input_value(field), Some(""));
    Ok(())
}

#[test]
fn paste_validates_the_edit_and_clipboard_is_not_accessed_during_ime_or_blur() -> anyhow::Result<()>
{
    let mut ui = editor()?;
    let mut clipboard = TestClipboard {
        value: "a\nb".into(),
        ..TestClipboard::default()
    };
    assert!(!ClipboardEdit::Paste.apply(&mut ui, &mut clipboard)?);
    assert_eq!(ui.selected_text(), Some("你👍🏽"));
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "ni",
        cursor: None
    }));
    assert!(!ClipboardEdit::Copy.apply(&mut ui, &mut clipboard)?);
    assert!(!ClipboardEdit::Paste.apply(&mut ui, &mut clipboard)?);
    ui.window_focus(false);
    assert!(!ClipboardEdit::Cut.apply(&mut ui, &mut clipboard)?);
    assert!(!ClipboardEdit::Paste.apply(&mut ui, &mut clipboard)?);
    assert_eq!((clipboard.reads, clipboard.writes), (1, 0));
    let field = ui.focused().context("retained focus")?;
    assert_eq!(ui.input_value(field), Some("你👍🏽"));
    Ok(())
}

fn editor() -> anyhow::Result<Ui> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, Element::text_input("Name", "你👍🏽", |_| {}))?;
    ui.sync(&mut scene, PhysicalSize::new(150, 45), 1.0)?;
    assert!(ui.focus_next(false));
    assert!(ui.edit_text(TextCommand::SelectAll));
    Ok(ui)
}

#[test]
fn password_allows_paste_but_never_copy_or_cut_even_while_revealed() -> anyhow::Result<()> {
    use crate::runtime::{
        UiConfig,
        widgets::{PasswordBoxModel, password_box_view},
    };
    use std::{cell::RefCell, rc::Rc};

    let model = Rc::new(RefCell::new(PasswordBoxModel::default()));
    assert!(model.borrow_mut().set_value("private"));
    let mut clipboard = TestClipboard {
        value: "\u{4f60}\u{1f600}".into(),
        ..Default::default()
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    for revealed in [false, true] {
        model.borrow_mut().set_revealed(revealed);
        let view = password_box_view(
            &model.borrow(),
            "Password",
            &UiConfig::default(),
            {
                let model = model.clone();
                move |value| {
                    assert!(model.borrow_mut().set_value(value));
                }
            },
            |_| {},
            |_| {},
        );
        ui.set_view(&mut scene, view)?;
        ui.sync(&mut scene, PhysicalSize::new(420, 100), 1.0)?;
        let field = ui
            .view()
            .and_then(|root| ui.children(root))
            .context("password field")?[0];
        ui.focus(Some(field));
        ui.edit_text(TextCommand::SelectAll);
        assert!(!ClipboardEdit::Copy.apply(&mut ui, &mut clipboard)?);
        assert!(!ClipboardEdit::Cut.apply(&mut ui, &mut clipboard)?);
        assert_eq!(model.borrow().value(), "private");
        assert_eq!(ui.input_value(field), None);
        assert_eq!(ui.selected_text(), None);
    }
    assert!(ClipboardEdit::Paste.apply(&mut ui, &mut clipboard)?);
    assert_eq!(model.borrow().value(), clipboard.value);
    assert_eq!((clipboard.reads, clipboard.writes), (1, 0));
    Ok(())
}
