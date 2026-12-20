//! Controlled edits, retained focus and composition projection without OS event injection.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::Context;
use apex::runtime::{
    Color, Element, HeadlessWindow, PhysicalSize, Point, Reactive, Role, TextCommand, UiError,
    ViewHost, view,
};

#[test]
fn ime_overlay_is_visible_but_not_committed_until_one_change() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let value = graph.signal(String::from("A👍🏽Z"));
    let changes = Rc::new(Cell::new(0));
    let disabled = graph.signal(true);
    let mut host = ViewHost::new(graph, {
        let (value, changes, disabled) = (value.clone(), Rc::clone(&changes), disabled.clone());
        move || {
            let output = value.clone();
            let changes = Rc::clone(&changes);
            view! {
                Column(gap: 5) {
                    TextInput(key: "name", width: 74, value: value.get(), on_change: move |changed| {
                        output.set(changed);
                        changes.set(changes.get() + 1);
                    }) { "Name" }
                    Button(key: "save", disabled: disabled.get(), on_click: || {}) { "Save" }
                }
            }
        }
    });
    let size = PhysicalSize::new(180, 130);
    let mut window = HeadlessWindow::new(size, Color::rgb(230, 235, 241));
    window.set_scale_factor(1.5)?;
    let sync = |host: &mut ViewHost, window: &mut HeadlessWindow| {
        window.update_scene(|scene| host.sync(scene, size, 1.5))
    };
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let ui = host.ui_mut().context("mounted UI")?;
    assert!(ui.focus_next(false));
    let field = ui.focused().context("focused text field")?;
    assert_eq!(ui.role(field), Some(Role::TextInput));
    assert_eq!(ui.label(field), Some("Name"));
    assert!(!ui.focus_next(false), "disabled button was focusable");
    assert!(
        ui.edit_text(TextCommand::Previous(false)),
        "move before final Z"
    );
    assert!(
        ui.edit_text(TextCommand::Previous(true)),
        "select one full emoji grapheme"
    );
    let layouts = *ui.stats().layouts();
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let selected = window.pixels().to_vec();
    let ui = host.ui_mut().context("focused UI")?;
    assert!(ui.ime_area().is_some());
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "ni",
        cursor: Some((2, 2))
    }));
    assert!(ui.is_composing());
    assert!(!ui.edit_text(TextCommand::Insert("ignored")));
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    assert_ne!(window.pixels(), selected);
    assert_eq!(changes.get(), 0);
    assert_eq!(value.get(), "A👍🏽Z");
    let ui = host.ui_mut().context("composing UI")?;
    assert_eq!(ui.input_value(field), Some("A👍🏽Z"));
    assert!(ui.edit_text(TextCommand::CancelComposition));
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    assert_eq!(window.pixels(), selected);
    let ui = host.ui_mut().context("focus after cancellation")?;
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "你",
        cursor: Some((3, 3))
    }));
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "",
        cursor: None
    }));
    assert!(ui.edit_text(TextCommand::Commit("你")));
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let ui = host.ui_mut().context("committed UI")?;
    assert_eq!(ui.focused(), Some(field));
    assert_eq!(ui.input_value(field), Some("A你Z"));
    assert_eq!(value.get(), "A你Z");
    assert_eq!(changes.get(), 1);
    assert_eq!(*ui.stats().layouts(), layouts, "text edits caused layout");
    assert!(ui.edit_text(TextCommand::Undo));
    assert_eq!(value.get(), "A👍🏽Z");
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    assert_eq!(
        window.pixels(),
        selected,
        "undo restored the selected grapheme"
    );
    let ui = host.ui_mut().context("UI after undo")?;
    assert!(
        !ui.edit_text(TextCommand::Undo),
        "preedit never entered history"
    );
    assert!(ui.edit_text(TextCommand::Redo));
    assert_eq!(value.get(), "A你Z");
    assert_eq!(changes.get(), 3);
    sync(&mut host, &mut window)?;
    assert!(window.render()?);
    let ui = host.ui_mut().context("UI after redo")?;
    assert!(!ui.edit_text(TextCommand::Insert("invalid\nvalue")));
    assert!(!ui.edit_text(TextCommand::Insert(&"a".repeat(16385))));
    sync(&mut host, &mut window)?;
    assert!(!window.render()?);
    disabled.set(false);
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("form with button enabled")?;
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused().and_then(|id| ui.role(id)), Some(Role::Button));
    assert!(ui.focus_next(true));
    assert_eq!(ui.focused(), Some(field));
    assert!(ui.focus_at(Some(Point::new(1.0, 12.0)), false)?);
    assert!(ui.edit_text(TextCommand::Delete));
    assert_eq!(value.get(), "你Z");
    Ok(())
}

#[test]
fn invalid_authored_text_leaves_mounted_ui_unmodified() -> anyhow::Result<()> {
    let mut scene = apex::runtime::Scene::default();
    let mut ui = apex::runtime::Ui::new(&mut scene, apex::text::TextSystem::new())?;
    ui.set_view(&mut scene, Element::text("Keep"))?;
    let before = scene.revision();
    let view = ui.view().context("mounted label")?;
    let invalid = Element::text_input("Name", "first\nsecond", |_| {});
    assert!(matches!(
        ui.set_view(&mut scene, invalid),
        Err(UiError::TextInputValue)
    ));
    assert_eq!(ui.view(), Some(view));
    assert_eq!(scene.revision(), before);
    Ok(())
}

#[test]
fn overflow_caret_stays_visible_and_focus_removal_cancels_composition() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let visible = graph.signal(true);
    let value = graph.signal("abcdef".repeat(16));
    let mut host = ViewHost::new(graph, {
        let (visible, value) = (visible.clone(), value.clone());
        move || {
            let output = value.clone();
            view! {
                Column {
                    if visible.get() {
                        TextInput(width: 85, value: value.get(), on_change: move |changed| output.set(changed)) { "Long name" }
                    }
                }
            }
        }
    });
    let size = PhysicalSize::new(140, 80);
    let mut window = HeadlessWindow::new(size, Color::rgb(240, 240, 240));
    let sync = |host: &mut ViewHost, window: &mut HeadlessWindow| {
        window.update_scene(|scene| host.sync(scene, size, 1.0))
    };
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("mounted UI")?;
    assert!(ui.focus_next(false));
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("focused long field")?;
    let end = ui.ime_area().context("visible caret at end")?;
    assert!(ui.edit_text(TextCommand::Start(false)));
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("scrolled to start")?;
    let start = ui.ime_area().context("visible caret at start")?;
    assert!(end.edges()[0] - start.edges()[0] > 25.0);
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "…",
        cursor: Some((3, 3))
    }));
    visible.set(false);
    sync(&mut host, &mut window)?;
    let ui = host.ui_mut().context("field removed")?;
    assert!(ui.focused().is_none());
    assert!(ui.ime_area().is_none());
    assert!(!ui.edit_text(TextCommand::Commit("late")));
    assert_eq!(value.get(), "abcdef".repeat(16));
    Ok(())
}

#[test]
fn undo_history_is_bounded_and_divergence_discards_redo() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let value = graph.signal(String::new());
    let mut host = ViewHost::new(graph, {
        let value = value.clone();
        move || {
            let output = value.clone();
            Element::text_input("History", value.get(), move |edit| output.set(edit))
        }
    });
    let mut scene = apex::runtime::Scene::default();
    let size = PhysicalSize::new(180, 48);
    host.sync(&mut scene, size, 1.0)?;
    let ui = host.ui_mut().context("mounted editor")?;
    assert!(ui.focus_next(false));
    for _ in 0..36 {
        assert!(ui.edit_text(TextCommand::Insert("啊")));
    }
    for _ in 0..32 {
        assert!(ui.edit_text(TextCommand::Undo));
    }
    assert_eq!(value.get(), "啊".repeat(4));
    assert!(!ui.edit_text(TextCommand::Undo));
    assert!(ui.edit_text(TextCommand::Insert("b")));
    assert!(!ui.edit_text(TextCommand::Redo));
    assert!(ui.edit_text(TextCommand::Undo));
    value.set("external".into());
    host.sync(&mut scene, size, 1.0)?;
    let ui = host.ui_mut().context("externally updated editor")?;
    assert!(!ui.edit_text(TextCommand::Undo));
    assert!(!ui.edit_text(TextCommand::Redo));
    assert_eq!(value.get(), "external");
    Ok(())
}

#[test]
fn password_software_projection_masks_equal_grapheme_counts_and_preserves_rtl() -> anyhow::Result<()>
{
    use apex::runtime::{
        ConfigOverrides, Direction, Ui, UiConfig,
        widgets::{PasswordBoxModel, password_box_view},
    };
    use apex::text::TextSystem;

    let size = PhysicalSize::new(460, 105);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let mut ui = window.update_scene(|scene| Ui::new(scene, TextSystem::new()))?;
    let config = UiConfig::merge(
        &UiConfig::default(),
        &ConfigOverrides::default().direction(Direction::Rtl),
    );
    let mut model = PasswordBoxModel::default();
    let render = |window: &mut HeadlessWindow,
                  ui: &mut Ui,
                  model: &PasswordBoxModel|
     -> anyhow::Result<Vec<u32>> {
        let view = password_box_view(model, "Password", &config, |_| {}, |_| {}, |_| {});
        window.update_scene(|scene| {
            ui.set_view(scene, view)?;
            ui.sync(scene, size, 1.0)
        })?;
        window.render()?;
        Ok(window.pixels().to_vec())
    };
    assert!(model.set_value("ab"));
    let masked = render(&mut window, &mut ui, &model)?;
    let &[field, toggle] = ui
        .view()
        .and_then(|root| ui.children(root))
        .context("password children")?
    else {
        anyhow::bail!("expected a field and a reveal toggle");
    };
    let x = |id| {
        ui.bounds(id)
            .map(|bounds| bounds.edges()[0])
            .context("mounted password control bounds")
    };
    assert!(x(field)? > x(toggle)?);
    assert!(model.set_value("e\u{301}\u{1f469}\u{200d}\u{1f4bb}"));
    assert_eq!(render(&mut window, &mut ui, &model)?, masked);
    let value = model.value().to_owned();
    assert!(!model.set_value("newline\n"));
    assert!(!model.set_value("a".repeat(apex::text::MAX_TEXT_BYTES + 1)));
    assert_eq!(model.value(), value);
    model.set_revealed(true);
    assert_ne!(render(&mut window, &mut ui, &model)?, masked);
    model.set_revealed(false);
    assert_eq!(render(&mut window, &mut ui, &model)?, masked);
    assert!(ui.focus(Some(field)));
    let focused = render(&mut window, &mut ui, &model)?;
    assert!(ui.set_caps_lock(Some(true)));
    assert_ne!(render(&mut window, &mut ui, &model)?, focused);
    model = model.disabled(true);
    render(&mut window, &mut ui, &model)?;
    assert!(!ui.can_focus(field));
    assert!(!ui.can_activate(toggle));
    assert!(!ui.accepts_text());
    Ok(())
}
