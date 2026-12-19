//! Retained implementation tests grouped by the business module they exercise.

mod edit {
    use crate::components::TextCommand;
    use crate::components::edit::{Edit, Field, valid_text};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn editor(value: &str, changes: Rc<RefCell<Vec<String>>>) -> Edit {
        Edit::new(Field::new(Rc::from(value), move |value| {
            changes.borrow_mut().push(value);
        }))
    }

    #[test]
    fn password_mask_maps_graphemes_and_never_shapes_preedit_plaintext() {
        let mut edit = editor("e\u{301}\u{1f469}\u{200d}\u{1f4bb}", Rc::default());
        edit.field.obscured = Some(true);
        let display = edit.display();
        assert_eq!(display.text, "**");
        assert_eq!(display.source_byte(0), 0);
        assert_eq!(display.source_byte(1), 3);
        assert_eq!(display.source_byte(2), edit.field.value.len());
        assert_eq!(display.visual_byte(3), 1);
        assert_eq!(display.visual_byte(1), 1);
        assert!(edit.apply(TextCommand::SelectAll));
        assert!(edit.apply(TextCommand::Preedit {
            text: "\u{4f60}\u{597d}",
            cursor: Some((3, 3))
        }));
        assert_eq!(edit.display().text, "**");
        assert_eq!(
            edit.displayed_cursor()
                .map(|byte| edit.display().visual_byte(byte)),
            Some(1)
        );
        assert!(edit.apply(TextCommand::Commit("\u{4f60}")));
        assert_eq!(&*edit.field.value, "\u{4f60}");
        assert_eq!(edit.display().text, "*");
        assert!(edit.apply(TextCommand::SelectAll));
        let mut revealed = Field::new(Rc::clone(&edit.field.value), |_| {});
        revealed.obscured = Some(false);
        assert!(edit.sync_field(revealed));
        assert_eq!(edit.selection(), 0..3);
        assert_eq!(edit.display().text, "\u{4f60}");
        assert!(edit.apply(TextCommand::Backspace));
        let mut masked = Field::new(Rc::clone(&edit.field.value), |_| {});
        masked.obscured = Some(true);
        assert!(edit.sync_field(masked));
        assert_eq!(edit.display().text, "");
        let limit = apex::text::MAX_TEXT_BYTES;
        assert!(!edit.apply(TextCommand::Insert(&"a".repeat(limit + 1))));
        assert!(edit.apply(TextCommand::Insert(&"a".repeat(limit))));
        assert_eq!(edit.display().text.len(), limit);
        assert!(!edit.apply(TextCommand::Insert("!")));
    }

    #[test]
    fn grapheme_navigation_selection_deletion_and_history() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let mut edit = editor("a中e\u{301}", Rc::clone(&changes));
        assert_eq!(edit.caret_byte(), 7);
        assert!(edit.apply(TextCommand::Previous(false)));
        assert_eq!(edit.caret_byte(), 4);
        assert!(edit.apply(TextCommand::Previous(true)));
        assert_eq!(edit.selection(), 1..4);
        assert!(edit.apply(TextCommand::Next(false)));
        assert_eq!(edit.selection(), 4..4);
        assert!(edit.apply(TextCommand::Start(false)));
        assert!(!edit.apply(TextCommand::Backspace));
        assert!(edit.apply(TextCommand::Delete));
        assert_eq!(&*edit.field.value, "中e\u{301}");
        assert!(edit.apply(TextCommand::End(false)));
        assert!(edit.apply(TextCommand::Backspace));
        assert_eq!(&*edit.field.value, "中");
        assert!(edit.apply(TextCommand::Undo));
        assert_eq!(&*edit.field.value, "中e\u{301}");
        assert!(edit.apply(TextCommand::Redo));
        assert!(edit.apply(TextCommand::SelectAll));
        assert!(edit.apply(TextCommand::Insert("new")));
        assert_eq!(&*edit.field.value, "new");
        assert!(!edit.apply(TextCommand::Redo));
        assert!(!changes.borrow().is_empty());
    }

    #[test]
    fn composition_gates_edits_validates_cursor_and_commits_atomically() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let mut edit = editor("ab", Rc::clone(&changes));
        assert!(edit.apply(TextCommand::SelectAll));
        let preedit = TextCommand::Preedit {
            text: "中文",
            cursor: Some((6, 3)),
        };
        assert!(edit.apply(preedit));
        assert!(!edit.apply(preedit));
        assert_eq!(edit.display().text, "中文");
        assert_eq!(edit.displayed_cursor(), Some(6));
        assert_eq!(edit.decoration_range(), 0..6);
        assert!(edit.composing());
        assert!(!edit.apply(TextCommand::Insert("blocked")));
        assert!(!edit.set_value("blocked"));
        assert!(changes.borrow().is_empty());
        assert!(edit.apply(TextCommand::Preedit {
            text: "中文",
            cursor: Some((1, 2))
        }));
        assert_eq!(edit.displayed_cursor(), None);
        assert!(edit.apply(TextCommand::Commit("中")));
        assert_eq!(&*edit.field.value, "中");
        assert_eq!(changes.borrow().as_slice(), ["中"]);
        assert!(!edit.composing());
        assert_eq!(edit.displayed_cursor(), Some(3));
        assert!(!edit.apply(TextCommand::CancelComposition));
        assert!(!edit.apply(TextCommand::Preedit {
            text: "\n",
            cursor: None
        }));
        assert!(edit.apply(TextCommand::Preedit {
            text: "a",
            cursor: None
        }));
        assert!(edit.apply(TextCommand::Preedit {
            text: "",
            cursor: None
        }));
    }

    #[test]
    fn controlled_refresh_resets_history_and_preserves_utf8_boundaries() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let mut edit = editor("abcd", Rc::clone(&changes));
        assert!(edit.place_caret(1, false));
        assert!(edit.apply(TextCommand::Insert("x")));
        assert!(!edit.sync_field(Field::new(Rc::clone(&edit.field.value), |_| {})));
        assert!(edit.sync_field(Field::new(Rc::from("中文"), |_| {})));
        assert_eq!(edit.anchor_byte(), 3);
        assert_eq!(edit.caret_byte(), 3);
        assert!(!edit.apply(TextCommand::Undo));
        assert!(!edit.set_value("中文"));
        assert!(!edit.set_value("bad\nvalue"));
        assert!(edit.set_value("valid"));
        assert_eq!(&*edit.field.value, "valid");
        assert!(!edit.apply(TextCommand::Insert("")));
    }

    #[test]
    fn text_validation_and_history_limits_reject_invalid_or_overlong_values() {
        for value in ["\0", "\n", "\r", "\t", "\u{2028}", "\u{2029}"] {
            assert!(!valid_text(value, 100));
        }
        assert!(valid_text("中文", 6));
        assert!(!valid_text("中文", 5));
        let mut edit = editor("", Rc::new(RefCell::new(Vec::new())));
        for _ in 0..40 {
            assert!(edit.apply(TextCommand::Insert("a")));
        }
        for _ in 0..32 {
            assert!(edit.apply(TextCommand::Undo));
        }
        assert!(!edit.apply(TextCommand::Undo));
        assert_eq!(edit.field.value.len(), 8);
    }

    #[test]
    fn selected_backspace_and_previous_collapse_preserve_single_change_notifications() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let mut edit = editor("abcd", Rc::clone(&changes));
        assert!(edit.place_caret(1, false));
        assert!(edit.place_caret(3, true));
        assert!(edit.apply(TextCommand::Previous(false)));
        assert_eq!(edit.selection(), 1..1);
        assert!(edit.place_caret(3, true));
        assert!(edit.apply(TextCommand::Backspace));
        assert_eq!(&*edit.field.value, "ad");
        assert_eq!(changes.borrow().as_slice(), ["ad"]);
        assert!(edit.apply(TextCommand::SelectAll));
        assert!(edit.apply(TextCommand::Insert("ad")));
        assert_eq!(edit.selection(), 2..2);
        assert_eq!(changes.borrow().as_slice(), ["ad"]);
    }

    #[test]
    fn oversized_grapheme_geometry_uses_scalar_slots_and_preserves_committed_ime_cache()
    -> Result<(), Box<dyn std::error::Error>> {
        let value = format!("a{}", "\u{301}".repeat(130));
        let mut text = apex::text::TextSystem::without_system_fonts();
        text.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
        let shaped = text.shape(&value, apex::text::TextStyle::default(), None)?;
        let mut edit = editor(&value, Rc::new(RefCell::new(Vec::new())));
        assert!(edit.character_geometry().is_none());
        edit.update_character_geometry(&shaped);
        let (positions, widths) = edit.character_geometry().ok_or("geometry")?;
        assert_eq!(positions.len(), 131);
        assert_eq!(widths.len(), 131);
        assert!(positions.iter().all(|x| x.is_finite()));
        assert!(
            widths
                .iter()
                .all(|width| width.is_finite() && *width >= 0.0)
        );
        let committed = (positions.to_vec(), widths.to_vec());
        assert!(edit.apply(TextCommand::Preedit {
            text: "replacement",
            cursor: None,
        }));
        let overlay = text.shape("replacement", apex::text::TextStyle::default(), None)?;
        edit.update_character_geometry(&overlay);
        assert_eq!(
            edit.character_geometry(),
            Some((committed.0.as_slice(), committed.1.as_slice()))
        );
        assert!(edit.apply(TextCommand::Commit("z")));
        assert!(edit.character_geometry().is_none());
        Ok(())
    }

    #[test]
    fn geometry_without_glyph_rectangles_retains_finite_zero_width_slots()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut text = apex::text::TextSystem::without_system_fonts();
        let shaped = text.shape("", apex::text::TextStyle::default(), None)?;
        let mut edit = editor("abc", Rc::new(RefCell::new(Vec::new())));
        edit.update_character_geometry(&shaped);
        let (positions, widths) = edit.character_geometry().ok_or("geometry")?;
        assert_eq!(positions, [0.0; 3]);
        assert_eq!(widths, [0.0; 3]);
        Ok(())
    }
}

mod element {
    use crate::components::theme::ColorSource;
    use crate::components::{ColorToken, Direction, Element, Material, TextDecoration, Theme};
    use apex::core::{Color, Rgba};

    #[test]
    fn authoring_properties_preserve_values_and_background_material_exclusivity() {
        let color = Rgba::new(Color::rgb(1, 2, 3), 4);
        let element = Element::fixed_text("label", 20.0, 10.0)
            .direction(Direction::Rtl)
            .scrollbar(true)
            .keyboard_scroll(true)
            .key("id")
            .disabled(true)
            .quiet_button(true)
            .foreground(color)
            .foreground_token(ColorToken::Text)
            .background(color)
            .material(Material::Acrylic)
            .background_token(ColorToken::Surface)
            .theme(Theme::DARK)
            .radius(3.0)
            .clip(true)
            .font_family("serif")
            .text_decoration(TextDecoration::Underline)
            .tabular_numbers(true)
            .font_size(18.0)
            .styled(|element| element.padding(2.0).gap(3.0));
        assert_eq!(element.key.as_deref(), Some("id"));
        assert!(
            element.disabled
                && element.paint.fixed_text
                && element.paint.clip
                && element.tabular_numbers
        );
        assert_eq!(element.paint.material, None);
        assert!(matches!(
            element.paint.background,
            Some(ColorSource::Token(ColorToken::Surface))
        ));
        assert_eq!(element.explicit_direction, Some(Direction::Rtl));
        assert_eq!(element.theme, Some(Theme::DARK));
        assert_eq!(element.font_family.as_deref(), Some("serif"));
        assert_eq!(element.font_size, 18.0);
        assert_eq!(element.paint.radius, 3.0);
    }

    #[test]
    fn invalid_dimensions_are_sanitized_without_losing_children() {
        for dimension in [-1.0, f32::NAN, f32::INFINITY] {
            let element = Element::text("value")
                .width(dimension)
                .height(dimension)
                .gap(dimension)
                .padding(dimension)
                .radius(dimension);
            assert_eq!(element.paint.radius, 0.0);
            assert_eq!(
                element.style,
                Element::text("value")
                    .width(0.0)
                    .height(0.0)
                    .gap(0.0)
                    .padding(0.0)
                    .style
            );
        }
        assert_eq!(Element::row([Element::text("a")]).children.len(), 1);
        assert_eq!(
            Element::stack([Element::text("a"), Element::text("b")])
                .children
                .len(),
            2
        );
        assert_eq!(
            Element::scroll([Element::text("a")]).children[0]
                .children
                .len(),
            1
        );
    }
}

mod tree {
    use crate::components::tree::{compute_scrollbar_geometry, validate};
    use crate::components::{Direction, Element, Ui, UiError};
    use apex::core::{PhysicalSize, Rect};
    use apex::scene::Scene;
    use apex::text::TextSystem;

    #[test]
    fn validates_depth_duplicate_keys_and_text_controls_before_mounting() {
        assert!(matches!(
            validate(
                &Element::row([
                    Element::text("a").key("same"),
                    Element::text("b").key("same")
                ]),
                0
            ),
            Err(UiError::DuplicateKey(_))
        ));
        assert!(matches!(
            validate(&Element::text_input("name", "bad\n", |_| {}), 0),
            Err(UiError::TextInputValue)
        ));
        assert!(
            validate(
                &Element::row([
                    Element::column([Element::text("a").key("same")]),
                    Element::column([Element::text("b").key("same")])
                ]),
                0
            )
            .is_ok()
        );
        assert!(matches!(
            validate(&Element::text("a"), 129),
            Err(UiError::MaxDepth)
        ));
    }

    #[test]
    fn scrollbar_geometry_rejects_non_scrolling_content() -> Result<(), Box<dyn std::error::Error>>
    {
        let viewport = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).ok_or("viewport")?;
        assert!(compute_scrollbar_geometry(viewport, 100.0, 0.0).is_none());
        Ok(())
    }

    #[test]
    fn scrollbar_tracks_proportional_offsets_and_translates_drag_in_both_directions()
    -> Result<(), Box<dyn std::error::Error>> {
        let viewport = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).ok_or("viewport")?;
        let geometry = compute_scrollbar_geometry(viewport, 50.0, 100.0).ok_or("scrollbar")?;
        assert_eq!(geometry.track().edges(), [92.0, 2.0, 98.0, 98.0]);
        assert_eq!(geometry.thumb().edges(), [92.0, 26.0, 98.0, 74.0]);
        assert_eq!(geometry.offset_delta_for_drag(24.0), 50.0);
        assert_eq!(geometry.offset_delta_for_drag(-24.0), -50.0);
        assert_eq!(geometry.offset_delta_for_drag(f32::NAN), 0.0);
        let start = compute_scrollbar_geometry(viewport, -100.0, 100.0).ok_or("start")?;
        let end = compute_scrollbar_geometry(viewport, 200.0, 100.0).ok_or("end")?;
        assert_eq!(start.thumb().edges()[1], 2.0);
        assert_eq!(end.thumb().edges()[3], 98.0);
        Ok(())
    }

    #[test]
    fn tiny_or_invalid_scrollbars_are_rejected_and_full_track_thumb_cannot_drag()
    -> Result<(), Box<dyn std::error::Error>> {
        let viewport = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).ok_or("viewport")?;
        for max in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(compute_scrollbar_geometry(viewport, 0.0, max).is_none());
        }
        for (width, height) in [(7.0, 100.0), (100.0, 7.0)] {
            let small = Rect::from_xywh(0.0, 0.0, width, height).ok_or("small viewport")?;
            assert!(compute_scrollbar_geometry(small, 0.0, 100.0).is_none());
        }
        let small = Rect::from_xywh(0.0, 0.0, 8.0, 8.0).ok_or("small viewport")?;
        let geometry = compute_scrollbar_geometry(small, 100.0, 1000.0).ok_or("scrollbar")?;
        assert_eq!(geometry.track(), geometry.thumb());
        assert_eq!(geometry.offset_delta_for_drag(100.0), 0.0);
        Ok(())
    }

    #[test]
    fn direction_changes_reach_retained_virtual_rows_and_respect_explicit_overrides()
    -> Result<(), Box<dyn std::error::Error>> {
        let list = |direction| {
            Element::virtual_list(1, 40.0, |_| {
                Element::row([
                    Element::text("inherited").key("inherited"),
                    Element::column([Element::text("explicit child").key("explicit-child")])
                        .direction(Direction::Ltr)
                        .key("explicit"),
                ])
                .key("content")
            })
            .map(|view| view.key("list").direction(direction).height(60.0))
        };
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(&mut scene, list(Direction::Ltr)?)?;
        ui.sync(&mut scene, PhysicalSize::new(400, 100), 1.0)?;
        let inherited = ui.find_by_key("inherited").ok_or("inherited")?;
        let explicit = ui.find_by_key("explicit").ok_or("explicit")?;
        let explicit_child = ui.find_by_key("explicit-child").ok_or("explicit child")?;
        ui.set_view(&mut scene, list(Direction::Rtl)?)?;
        assert_eq!(
            ui.nodes
                .get(&inherited)
                .ok_or("inherited node")?
                .effective_direction,
            Direction::Rtl
        );
        assert_eq!(
            ui.nodes
                .get(&explicit)
                .ok_or("explicit node")?
                .effective_direction,
            Direction::Ltr
        );
        assert_eq!(
            ui.nodes
                .get(&explicit_child)
                .ok_or("explicit child node")?
                .effective_direction,
            Direction::Ltr
        );
        ui.sync(&mut scene, PhysicalSize::new(400, 100), 1.0)?;
        assert_eq!(ui.find_by_key("inherited"), Some(inherited));
        Ok(())
    }
}

mod props {
    use crate::components::{Element, Event, Slot};
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn cloned_event_and_slot_keep_captured_parent_state() {
        let value = Rc::new(Cell::new(0));
        let event = Event::new({
            let value = Rc::clone(&value);
            move |next| value.set(next)
        });
        event.clone().emit(42);
        assert_eq!(value.get(), 42);
        let slot = Slot::new(|label: &str| Element::text(label.to_owned()));
        assert_eq!(slot.clone().render("child").label.as_deref(), Some("child"));
    }
}

mod component {
    use crate::components::{
        ComponentFailure, ConfigOverrides, ConfigProvider, Element, IntoView, Theme, Ui, UiError,
    };
    use apex::reactive::Reactive;
    use apex::scene::Scene;
    use apex::text::TextSystem;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    fn settle(ui: &mut Ui, scene: &mut Scene, graph: &Reactive) -> Result<(), UiError> {
        loop {
            graph.flush(64);
            if !ui.apply_component_updates(scene)? {
                return Ok(());
            }
        }
    }

    #[test]
    fn into_view_keeps_success_and_typed_failures() {
        assert!(Element::text("ok").into_view().is_ok());
        assert!(Ok::<_, UiError>(Element::text("ok")).into_view().is_ok());
        assert!(matches!(
            Err::<Element, _>(UiError::MaxDepth).into_view(),
            Err(UiError::MaxDepth)
        ));
    }

    #[test]
    #[allow(
        clippy::panic,
        reason = "exercise the error boundary's panic isolation"
    )]
    fn error_boundaries_keep_success_and_capture_errors_and_all_panic_payloads()
    -> Result<(), UiError> {
        for case in 0..5 {
            let failures = Rc::new(RefCell::new(Vec::<ComponentFailure>::new()));
            let fallback = Rc::clone(&failures);
            let view = Element::error_boundary(
                move |_| -> Result<Element, UiError> {
                    match case {
                        0 => Ok(Element::text("success")),
                        1 => Err(UiError::MaxDepth),
                        2 => std::panic::panic_any("string panic"),
                        3 => std::panic::panic_any(String::from("owned panic")),
                        _ => std::panic::panic_any(42_u32),
                    }
                },
                move |failure| {
                    fallback.borrow_mut().push(failure.clone());
                    Element::text("fallback")
                },
            );
            let graph = Reactive::default();
            let mut scene = Scene::default();
            let mut ui = Ui::with_reactive(&mut scene, TextSystem::new(), graph.clone())?;
            ui.set_view(&mut scene, view)?;
            settle(&mut ui, &mut scene, &graph)?;
            if case == 0 {
                assert!(failures.borrow().is_empty());
            } else {
                let failures = failures.borrow();
                assert_eq!(failures.len(), 1);
                assert_eq!(failures[0].is_panic(), case >= 2);
                assert!(!failures[0].message().is_empty());
                if case == 4 {
                    assert!(failures[0].message().contains("without a string"));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn lifecycle_hooks_and_retained_computed_state_follow_successful_renders() -> Result<(), UiError>
    {
        let graph = Reactive::default();
        let trigger = graph.signal(0_u32);
        let mounts = Rc::new(Cell::new(0));
        let updates = Rc::new(Cell::new(0));
        let cleanups = Rc::new(Cell::new(0));
        let view = Element::component({
            let mounts = Rc::clone(&mounts);
            let updates = Rc::clone(&updates);
            let cleanups = Rc::clone(&cleanups);
            let trigger = trigger.clone();
            move |mut cx| -> Result<Element, UiError> {
                let value = cx.use_signal(5_u32)?;
                let derived = cx.use_computed(move || value.get() * 2)?;
                let count = trigger.get();
                cx.on_mount({
                    let mounts = Rc::clone(&mounts);
                    move || mounts.set(mounts.get() + 1)
                });
                cx.on_update({
                    let updates = Rc::clone(&updates);
                    move || updates.set(updates.get() + 1)
                });
                cx.on_unmount({
                    let cleanups = Rc::clone(&cleanups);
                    move || cleanups.set(cleanups.get() + 1)
                });
                Ok(Element::text(format!("{}:{count}", derived.get()?)))
            }
        });
        let mut scene = Scene::default();
        let mut ui = Ui::with_reactive(&mut scene, TextSystem::new(), graph.clone())?;
        ui.set_view(&mut scene, view)?;
        settle(&mut ui, &mut scene, &graph)?;
        assert_eq!(mounts.get(), 1);
        assert_eq!(updates.get(), 0);
        trigger.set(1);
        graph.flush(16);
        settle(&mut ui, &mut scene, &graph)?;
        assert_eq!(mounts.get(), 1);
        assert_eq!(updates.get(), 1);
        ui.unmount(&mut scene)?;
        assert_eq!(cleanups.get(), 1);
        Ok(())
    }

    #[test]
    fn changed_hook_type_is_reported_without_replacing_valid_view() -> Result<(), UiError> {
        let graph = Reactive::default();
        let trigger = graph.signal(false);
        let view = Element::component({
            let trigger = trigger.clone();
            move |mut cx| -> Result<Element, UiError> {
                if trigger.get() {
                    let _ = cx.use_signal("wrong type")?;
                } else {
                    let _ = cx.use_signal(1_u32)?;
                }
                Ok(Element::text("valid"))
            }
        });
        let mut scene = Scene::default();
        let mut ui = Ui::with_reactive(&mut scene, TextSystem::new(), graph.clone())?;
        ui.set_view(&mut scene, view)?;
        settle(&mut ui, &mut scene, &graph)?;
        trigger.set(true);
        graph.flush(16);
        assert!(matches!(
            ui.apply_component_updates(&mut scene),
            Err(UiError::HookOrder(0))
        ));
        Ok(())
    }

    #[test]
    fn adding_or_removing_hooks_after_first_render_is_rejected() -> Result<(), UiError> {
        for (adding, expected_slot) in [(false, 0), (true, 1)] {
            let graph = Reactive::default();
            let trigger = graph.signal(false);
            let view = Element::component({
                let trigger = trigger.clone();
                move |mut cx| -> Result<Element, UiError> {
                    let changed = trigger.get();
                    if adding || !changed {
                        let _ = cx.use_signal(1_u32)?;
                    }
                    if adding && changed {
                        let _ = cx.use_signal(2_u32)?;
                    }
                    Ok(Element::text("valid"))
                }
            });
            let mut scene = Scene::default();
            let mut ui = Ui::with_reactive(&mut scene, TextSystem::new(), graph.clone())?;
            ui.set_view(&mut scene, view)?;
            settle(&mut ui, &mut scene, &graph)?;
            trigger.set(true);
            graph.flush(16);
            assert!(
                matches!(ui.apply_component_updates(&mut scene), Err(UiError::HookOrder(slot)) if slot == expected_slot)
            );
        }
        Ok(())
    }

    #[test]
    fn config_provider_resolves_default_local_and_ancestor_values() -> Result<(), UiError> {
        let observed = Rc::new(RefCell::new(Vec::new()));
        let view = Element::component({
            let observed = Rc::clone(&observed);
            move |mut cx| {
                observed
                    .borrow_mut()
                    .push(ConfigProvider::current(&cx).theme());
                ConfigProvider::provide(&mut cx, &ConfigOverrides::new().theme(Theme::DARK));
                let observed = Rc::clone(&observed);
                Element::component(move |mut cx| {
                    observed
                        .borrow_mut()
                        .push(ConfigProvider::current(&cx).theme());
                    ConfigProvider::provide(&mut cx, &ConfigOverrides::new().theme(Theme::LIGHT));
                    observed
                        .borrow_mut()
                        .push(ConfigProvider::current(&cx).theme());
                    Element::text("child")
                })
            }
        });
        let graph = Reactive::default();
        let mut scene = Scene::default();
        let mut ui = Ui::with_reactive(&mut scene, TextSystem::new(), graph.clone())?;
        ui.set_view(&mut scene, view)?;
        settle(&mut ui, &mut scene, &graph)?;
        assert_eq!(
            observed.borrow().as_slice(),
            [Theme::LIGHT, Theme::DARK, Theme::LIGHT]
        );
        Ok(())
    }
}

mod primitives {
    use crate::components::{
        FocusRingSpec, PressOutcome, PressableState, RovingFocus, RovingOrientation,
        contrast_ratio, meets_wcag_aa, meets_wcag_aaa,
    };
    use apex::core::Color;
    use std::time::{Duration, Instant};

    #[test]
    fn long_press_fires_once_at_exact_threshold_and_reset_cancels() {
        let now = Instant::now();
        let mut state = PressableState::default();
        assert!(!state.check_long_press(now));
        state.on_pointer_enter();
        assert!(state.is_hovered());
        state.on_pointer_down(now);
        assert!(state.check_long_press(now + Duration::from_millis(500)));
        assert!(!state.check_long_press(now + Duration::from_millis(501)));
        assert_eq!(
            state.on_pointer_up(now + Duration::from_millis(501)),
            PressOutcome::LongPressed
        );
        state.on_pointer_down(now);
        state.on_pointer_leave();
        assert!(!state.is_hovered());
        assert_eq!(state.on_pointer_up(now), PressOutcome::Cancelled);
    }

    #[test]
    fn empty_and_non_wrapping_roving_groups_keep_valid_tab_stops() {
        let mut empty = RovingFocus::new(0, RovingOrientation::Vertical, true);
        assert_eq!(empty.orientation(), RovingOrientation::Vertical);
        assert!(!empty.is_tab_stop(0));
        assert_eq!(empty.move_prev(), 0);
        assert_eq!(empty.move_next(), 0);
        assert_eq!(empty.move_last(), 0);
        let mut group = RovingFocus::new(2, RovingOrientation::Horizontal, false);
        assert_eq!(group.move_prev(), 0);
        assert_eq!(group.move_next(), 1);
        assert_eq!(group.move_next(), 1);
        assert_eq!(group.move_prev(), 0);
        let color = Color::rgb(1, 2, 3);
        let ring = FocusRingSpec::new(color, -1.0, -1.0, -1.0);
        assert_eq!(ring.color(), color);
        assert_eq!(ring.width(), 1.0);
        assert_eq!(ring.offset(), 0.0);
        assert_eq!(ring.radius(), 0.0);
        let white = Color::rgb(255, 255, 255);
        let black = Color::rgb(0, 0, 0);
        assert_eq!(contrast_ratio(white, black), contrast_ratio(black, white));
        assert_eq!(contrast_ratio(white, white), 1.0);
        assert!(meets_wcag_aa(white, black, true) && meets_wcag_aaa(white, black, true));
        assert!(!meets_wcag_aaa(white, white, false));
    }
}

mod theme {
    use crate::components::{
        Material, MaterialBackend, MaterialFidelity, SystemPreferences, Theme, ThemeMetrics,
    };

    #[test]
    fn materials_honor_reduced_transparency_for_every_intent() {
        for material in [
            Material::Solid,
            Material::Mica,
            Material::Acrylic,
            Material::Smoke,
        ] {
            for reduced in [false, true] {
                let treatment = material.resolve(reduced);
                assert_eq!(*treatment.requested(), material);
                assert_eq!(
                    *treatment.effective(),
                    if reduced { Material::Solid } else { material }
                );
                assert_eq!(*treatment.backend(), MaterialBackend::Scene);
                assert_eq!(
                    *treatment.fidelity(),
                    if reduced || material == Material::Solid {
                        MaterialFidelity::Solid
                    } else {
                        MaterialFidelity::PaintedMaterial
                    }
                );
                let _fill = treatment.fill(Theme::LIGHT);
            }
        }
    }

    #[test]
    fn metrics_and_system_preferences_preserve_authored_settings() {
        let metrics = ThemeMetrics::default()
            .with_font_size_md(17.0)
            .with_radius_md(8.0)
            .with_spacing_md(10.0);
        assert_eq!(metrics.font_size_md(), 17.0);
        assert_eq!(metrics.radius_md(), 8.0);
        assert_eq!(metrics.spacing_md(), 10.0);
        assert!(metrics.font_size_sm() < metrics.font_size_lg());
        assert!(metrics.spacing_sm() < metrics.spacing_lg());
        assert!(metrics.radius_sm() < metrics.radius_lg());
        assert!(metrics.line_height() > 1.0);
        let preferences = SystemPreferences::new(Theme::DARK, true, true);
        assert_eq!(preferences.theme(), Theme::DARK);
        assert!(preferences.reduced_motion() && preferences.reduced_transparency());
        assert_eq!(SystemPreferences::default().theme(), Theme::LIGHT);
    }
}

mod widgets {
    use crate::components::Density;
    use crate::components::widgets::{BaseState, ResolvedRecipe, Variant, WidgetSize};
    use crate::components::{ColorToken, Theme, UiConfig};

    #[test]
    fn recipes_apply_disabled_invalid_press_hover_selected_priority() {
        let config = UiConfig::default();
        for variant in [
            Variant::Primary,
            Variant::Secondary,
            Variant::Ghost,
            Variant::Success,
            Variant::Warning,
            Variant::Danger,
        ] {
            let disabled = ResolvedRecipe::resolve(
                &config,
                variant,
                BaseState::new()
                    .with_disabled(true)
                    .with_invalid(true)
                    .with_pressed(true),
            );
            assert_eq!(
                disabled.background(),
                Theme::LIGHT.color(ColorToken::Disabled).into()
            );
            assert_eq!(
                disabled.foreground(),
                Theme::LIGHT.color(ColorToken::OnDisabled).into()
            );
            let loading =
                ResolvedRecipe::resolve(&config, variant, BaseState::new().with_loading(true));
            assert_eq!(loading, disabled);
            let invalid =
                ResolvedRecipe::resolve(&config, variant, BaseState::new().with_invalid(true));
            assert_eq!(
                invalid.background(),
                Theme::LIGHT.color(ColorToken::Danger).into()
            );
            assert_eq!(invalid.radius(), config.tokens().radius_md());
        }
        let hovered = ResolvedRecipe::resolve(
            &config,
            Variant::Primary,
            BaseState::new().with_hovered(true).with_selected(true),
        );
        assert_eq!(
            hovered.background(),
            Theme::LIGHT.color(ColorToken::Hover).into()
        );
        let pressed = ResolvedRecipe::resolve(
            &config,
            Variant::Primary,
            BaseState::new().with_pressed(true).with_hovered(true),
        );
        assert_eq!(
            pressed.background(),
            Theme::LIGHT.color(ColorToken::Pressed).into()
        );
        let selected = ResolvedRecipe::resolve(
            &config,
            Variant::Primary,
            BaseState::new().with_selected(true),
        );
        assert_eq!(
            selected.background(),
            Theme::LIGHT.color(ColorToken::Selected).into()
        );
        assert_eq!(
            selected.foreground(),
            Theme::LIGHT.color(ColorToken::OnSelected).into()
        );
        assert!(BaseState::new().with_focused(true).is_focused());
        assert_eq!(WidgetSize::Lg.padding(Density::Comfortable), 12.0);
        assert_eq!(WidgetSize::Sm.font_size(), 13.0);
        assert_eq!(WidgetSize::Md.font_size(), 15.0);
        assert_eq!(WidgetSize::Lg.font_size(), 18.0);
    }
}
