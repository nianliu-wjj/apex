//! Focus traversal, trap restoration, text selection and OS composition cancellation.

use apex_components::{Element, TextCommand, Ui};
use apex_core::{PhysicalSize, Point};
use apex_scene::Scene;
use apex_text::TextSystem;

#[test]
fn focus_traps_skip_disabled_controls_and_restore_previous_focus()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::button("outside", || {}).key("outside"),
            Element::column([
                Element::button("disabled", || {})
                    .disabled(true)
                    .key("disabled"),
                Element::button("inside", || {}).key("inside"),
            ])
            .key("modal"),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(400, 200), 1.0)?;
    let outside = ui.find_by_key("outside").ok_or("outside")?;
    let inside = ui.find_by_key("inside").ok_or("inside")?;
    let modal = ui.find_by_key("modal").ok_or("modal")?;
    let disabled = ui.find_by_key("disabled").ok_or("disabled")?;
    assert!(!ui.pop_focus_trap());
    assert!(!ui.focus(Some(disabled)));
    assert!(ui.focus(Some(outside)));
    assert!(ui.push_focus_trap(modal));
    assert_eq!(ui.focused(), Some(inside));
    assert!(!ui.push_focus_trap(modal));
    assert!(!ui.focus(Some(outside)));
    assert!(!ui.focus_at(Some(Point::new(390.0, 190.0)), false)?);
    assert!(!ui.focus_next(true));
    assert!(ui.pop_focus_trap());
    assert_eq!(ui.focused(), Some(outside));
    assert_eq!(ui.focus_trap(), None);
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(inside));
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(outside));
    Ok(())
}

#[test]
fn window_focus_cancels_composition_and_input_queries_reject_non_fields()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::text_input("Name", "中文", |_| {}).key("input"),
            Element::button("other", || {}).key("button"),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(400, 200), 1.0)?;
    let input = ui.find_by_key("input").ok_or("input")?;
    let button = ui.find_by_key("button").ok_or("button")?;
    assert!(!ui.set_input_value(button, "value"));
    assert_eq!(ui.input_value(button), None);
    assert_eq!(ui.input_selection(button), None);
    assert_eq!(ui.input_character_geometry(button), None);
    assert!(ui.focus(Some(input)));
    assert!(ui.accepts_text());
    assert!(ui.edit_text(TextCommand::SelectAll));
    assert_eq!(ui.selected_text(), Some("中文"));
    assert_eq!(ui.input_selection(input), Some((0, 6)));
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "a",
        cursor: Some((0, 1))
    }));
    assert!(ui.is_composing());
    assert!(ui.window_focus(false));
    assert!(!ui.is_composing());
    assert!(!ui.window_focus(false));
    assert!(ui.window_focus(true));
    assert!(ui.set_input_value(input, "new"));
    assert_eq!(ui.input_value(input), Some("new"));
    assert!(!ui.set_input_value(input, "bad\n"));
    assert!(ui.focus(Some(button)));
    assert!(!ui.accepts_text());
    assert!(!ui.edit_text(TextCommand::Insert("ignored")));
    assert_eq!(ui.selected_text(), None);
    assert_eq!(ui.ime_area(), None);
    Ok(())
}
