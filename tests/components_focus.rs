//! Focus traversal, trap restoration, text selection and OS composition cancellation.

use apex::components::{Element, TextCommand, Ui};
use apex::core::{PhysicalSize, Point};
use apex::scene::Scene;
use apex::text::TextSystem;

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
    assert_eq!(ui.selected_text(), None);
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

#[test]
fn removing_nested_traps_restores_the_surviving_scope_then_original_focus()
-> Result<(), Box<dyn std::error::Error>> {
    let view = |modal, nested| {
        let mut children = vec![Element::button("outside", || {}).key("outside")];
        if modal {
            let mut controls = vec![Element::button("outer", || {}).key("outer")];
            if nested {
                controls.push(
                    Element::column([Element::button("inner", || {}).key("inner")]).key("nested"),
                );
            }
            children.push(Element::column(controls).key("modal"));
        }
        Element::column(children)
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, view(true, true))?;
    ui.sync(&mut scene, PhysicalSize::new(400, 200), 1.0)?;
    let outside = ui.find_by_key("outside").ok_or("outside")?;
    let outer = ui.find_by_key("outer").ok_or("outer")?;
    let inner = ui.find_by_key("inner").ok_or("inner")?;
    let modal = ui.find_by_key("modal").ok_or("modal")?;
    let nested = ui.find_by_key("nested").ok_or("nested")?;
    assert!(ui.focus(Some(outside)));
    assert!(ui.push_focus_trap(modal));
    assert_eq!(ui.focused(), Some(outer));
    assert!(ui.push_focus_trap(nested));
    assert_eq!(ui.focused(), Some(inner));
    ui.set_view(&mut scene, view(true, false))?;
    ui.sync(&mut scene, PhysicalSize::new(400, 200), 1.0)?;
    assert_eq!(ui.focus_trap(), Some(modal));
    assert_eq!(ui.focused(), Some(outer));
    ui.set_view(&mut scene, view(false, false))?;
    ui.sync(&mut scene, PhysicalSize::new(400, 200), 1.0)?;
    assert_eq!(ui.focus_trap(), None);
    assert_eq!(ui.focused(), Some(outside));
    assert!(!ui.push_focus_trap(nested));
    Ok(())
}

#[test]
fn ime_candidate_anchor_is_projected_clipped_and_hidden_when_window_loses_focus()
-> Result<(), Box<dyn std::error::Error>> {
    let mut text = TextSystem::without_system_fonts();
    text.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, text)?;
    ui.set_view(
        &mut scene,
        Element::text_input("input", "long value that must horizontally scroll", |_| {})
            .width(100.0)
            .height(30.0)
            .key("input"),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(100, 30), 1.0)?;
    let input = ui.find_by_key("input").ok_or("input")?;
    assert!(ui.focus(Some(input)));
    ui.sync(&mut scene, PhysicalSize::new(100, 30), 1.0)?;
    let anchor = ui.ime_area().ok_or("candidate anchor")?;
    let visible = ui.visible_bounds(input).ok_or("visible input")?;
    assert_eq!(anchor.intersect(visible), Some(anchor));
    assert!(ui.window_focus(false));
    assert_eq!(ui.ime_area(), None);
    assert!(ui.window_focus(true));
    ui.sync(&mut scene, PhysicalSize::new(100, 30), 1.0)?;
    assert!(ui.ime_area().is_some());
    assert!(ui.set_visual_translation(input, [150.0, 0.0]));
    ui.sync(&mut scene, PhysicalSize::new(100, 30), 1.0)?;
    assert_eq!(ui.visible_bounds(input), None);
    assert_eq!(ui.ime_area(), None);
    Ok(())
}
