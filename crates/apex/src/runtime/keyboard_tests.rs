use std::cell::Cell;
use std::rc::Rc;

use anyhow::Context as _;
use apex::text::TextSystem;

use crate::runtime::{ActionId, ActionInfo, Element, KeyContext, KeymapError, PhysicalSize, Scene};

use super::*;

const EDIT: ActionId = ActionId::new("test.edit");
const CONTENT: ActionId = ActionId::new("test.content");

fn action(id: ActionId) -> ActionInfo {
    ActionInfo::with_all(id, "Run", "Tests resolution", "Test")
}

fn char_stroke(text: &str) -> Stroke {
    Stroke {
        chord: KeyChord::new(Key::Character(text.into()), ModifiersState::empty()),
        text: Some(text.to_owned()),
        repeat: false,
    }
}

fn named_stroke(key: NamedKey, modifiers: ModifiersState, repeat: bool) -> Stroke {
    Stroke {
        chord: KeyChord::new(Key::Named(key), modifiers),
        text: None,
        repeat,
    }
}

fn sequence(a: &str, b: &str) -> [KeyChord; 2] {
    [char_stroke(a).chord, char_stroke(b).chord]
}

fn fields() -> anyhow::Result<(Ui, NodeId, NodeId)> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::text_input("One", "", |_| {}),
            Element::text_input("Two", "", |_| {}),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0)?;
    let &[a, b] = ui
        .view()
        .and_then(|root| ui.children(root))
        .context("fields")?
    else {
        anyhow::bail!("expected two fields");
    };
    assert!(ui.focus(Some(a)));
    Ok((ui, a, b))
}

#[test]
fn conflicts_are_rejected_without_breaking_disjoint_contexts() -> anyhow::Result<()> {
    let mut map = Keymap::default();
    let mut hits = Vec::new();
    for id in [EDIT, CONTENT] {
        let count = Rc::new(Cell::new(0));
        hits.push(Rc::clone(&count));
        map.register(action(id), move |_| count.set(count.get() + 1))?;
    }
    assert_eq!(
        map.register(action(EDIT), |_| {}),
        Err(KeymapError::DuplicateAction(EDIT))
    );
    assert_eq!(
        map.bind(KeyContext::Window, [], EDIT),
        Err(KeymapError::EmptySequence)
    );
    let missing = ActionId::new("missing");
    assert_eq!(
        map.bind(KeyContext::Window, sequence("x", "y"), missing),
        Err(KeymapError::UnknownAction(missing))
    );
    map.bind(KeyContext::TextInput, sequence("J", "k"), EDIT)?;
    map.bind(KeyContext::Content, sequence("j", "k"), CONTENT)?;
    map.bind(KeyContext::TextInput, sequence("j", "l"), EDIT)?;
    let conflict = Err(KeymapError::Conflict {
        action: CONTENT,
        existing: EDIT,
    });
    assert_eq!(
        map.bind(KeyContext::Window, [char_stroke("j").chord], CONTENT),
        conflict
    );
    assert_eq!(
        map.bind(KeyContext::Modal, sequence("j", "k"), CONTENT),
        conflict
    );
    assert_eq!(
        map.actions().map(|a| *a.id()).collect::<Vec<_>>(),
        [CONTENT, EDIT]
    );

    let now = Instant::now();
    let (mut ui, a, _) = fields()?;
    let mut input = Keyboard::new(map);
    assert!(!input.press(&mut ui, char_stroke("j"), now));
    assert_eq!(input.deadline(&ui), Some(now + WAIT));
    assert!(input.press(&mut ui, char_stroke("k"), now));
    assert_eq!(input.deadline(&ui), None);
    assert_eq!(ui.input_value(a), Some(""));
    assert_eq!(hits[0].get(), 1);
    assert_eq!(hits[1].get(), 0);
    assert!(ui.focus(None));
    assert!(!input.press(&mut ui, char_stroke("j"), now));
    assert!(input.press(&mut ui, char_stroke("k"), now));
    assert_eq!(hits[0].get(), 1);
    assert_eq!(hits[1].get(), 1);
    Ok(())
}

#[test]
fn timeout_and_mismatch_replay_in_order_with_original_modifiers_and_text() -> anyhow::Result<()> {
    let mut map = Keymap::default();
    map.register(action(EDIT), |_| {})?;
    map.bind(KeyContext::TextInput, sequence("j", "k"), EDIT)?;
    let mut input = Keyboard::new(map);
    let (mut ui, a, _) = fields()?;
    let now = Instant::now();
    assert!(!input.press(&mut ui, char_stroke("j"), now));
    assert!(!input.timeout(&mut ui, now + WAIT - Duration::from_millis(1)));
    assert_eq!(ui.input_value(a), Some(""));
    assert!(input.timeout(&mut ui, now + WAIT));
    assert!(!input.timeout(&mut ui, now + WAIT));
    assert_eq!(ui.input_value(a), Some("j"));
    assert!(!input.press(&mut ui, char_stroke("j"), now + WAIT));
    let mut repeated = char_stroke("j");
    repeated.repeat = true;
    assert!(!input.press(&mut ui, repeated, now + WAIT));
    let mut altgr = char_stroke("é");
    altgr.chord = KeyChord::new(
        Key::Character("é".into()),
        ModifiersState::CONTROL | ModifiersState::ALT,
    );
    assert!(input.press(&mut ui, altgr, now + WAIT));
    assert_eq!(ui.input_value(a), Some("jjé"));
    assert!(!input.press(&mut ui, char_stroke("j"), now + WAIT));
    assert!(input.press(&mut ui, char_stroke("X"), now + WAIT));
    assert_eq!(ui.input_value(a), Some("jjéjX"));
    Ok(())
}

#[test]
fn sequence_cannot_cross_focus_or_act_during_ime() -> anyhow::Result<()> {
    let mut map = Keymap::default();
    let hits = Rc::new(Cell::new(0));
    map.register(action(EDIT), {
        let hits = Rc::clone(&hits);
        move |_| hits.set(hits.get() + 1)
    })?;
    map.bind(KeyContext::Window, sequence("j", "k"), EDIT)?;
    let mut input = Keyboard::new(map);
    let (mut ui, a, b) = fields()?;
    let now = Instant::now();
    assert!(!input.press(&mut ui, char_stroke("j"), now));
    assert!(ui.focus(Some(b)));
    assert!(!input.timeout(&mut ui, now + WAIT));
    assert_eq!(ui.input_value(a), Some(""));
    assert_eq!(ui.input_value(b), Some(""));
    assert!(!input.press(&mut ui, char_stroke("j"), now + WAIT));
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "あ",
        cursor: None
    }));
    assert!(!input.press(&mut ui, char_stroke("k"), now + WAIT));
    assert!(!input.keymap.invoke(EDIT, &mut ui));
    assert_eq!(input.deadline(&ui), None);
    assert!(ui.edit_text(TextCommand::Commit("あ")));
    assert_eq!(ui.input_value(b), Some("あ"));
    assert_eq!(hits.get(), 0);
    Ok(())
}

#[test]
fn virtual_viewport_scrolls_from_keyboard_and_assistive_focus() -> anyhow::Result<()> {
    use crate::runtime::accesskit::{Action, ActionRequest, Role, TreeId};

    let size = PhysicalSize::new(270, 225);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::virtual_list(100_000, 20.0, |row| Element::text(row.to_string()))?
                .height(80.0),
            Element::text_input("Field", "abc", |_| {}),
            Element::column([Element::button("Modal action", || {})]),
        ]),
    )?;
    ui.sync(&mut scene, size, 1.5)?;
    let [list, field, modal] = *<&[_; 3]>::try_from(
        ui.children(ui.view().context("root")?)
            .context("children")?,
    )?;
    let mut kb = Keyboard::new(Keymap::default());
    let now = Instant::now();
    let mut press = |ui: &mut Ui, key, modifiers, repeat| {
        kb.press(
            ui,
            Stroke {
                chord: KeyChord::new(Key::Named(key), modifiers),
                repeat,
                text: None,
            },
            now,
        )
    };
    let plain = ModifiersState::empty();
    let mut access = crate::runtime::Accessibility::default();
    let snapshot = access.update(&ui, "Keyboard", 1.5).context("tree")?;
    let (list_access, node) = snapshot
        .nodes
        .into_iter()
        .find(|(_, node)| node.role() == Role::List)
        .context("list action")?;
    assert!(node.supports_action(Action::Focus));
    assert!(access.perform(
        &mut ui,
        ActionRequest {
            action: Action::Focus,
            target_tree: TreeId::ROOT,
            target_node: list_access,
            data: None
        }
    ));
    assert_eq!(ui.focused(), Some(list));
    assert!(ui.focus(None));
    assert!(ui.focus_at(Some(crate::runtime::Point::new(4.0, 22.0)), false)?);
    assert_eq!(ui.focused(), Some(list));
    assert!(ui.focus(None));
    assert!(press(&mut ui, NamedKey::Tab, plain, false));
    assert_eq!(ui.focused(), Some(list));
    assert!(press(&mut ui, NamedKey::PageDown, plain, false));
    assert_eq!(
        ui.scroll_position(list).map(|(offset, _)| offset),
        Some(80.0)
    );
    assert!(press(&mut ui, NamedKey::ArrowDown, plain, true));
    assert_eq!(
        ui.scroll_position(list).map(|(offset, _)| offset),
        Some(116.0)
    );
    assert!(!press(&mut ui, NamedKey::ArrowLeft, plain, false));
    assert!(!press(&mut ui, NamedKey::ArrowRight, plain, false));
    assert!(press(&mut ui, NamedKey::ArrowUp, plain, false));
    assert_eq!(
        ui.scroll_position(list).map(|(offset, _)| offset),
        Some(80.0)
    );
    assert!(press(&mut ui, NamedKey::PageUp, plain, false));
    assert_eq!(
        ui.scroll_position(list).map(|(offset, _)| offset),
        Some(0.0)
    );
    assert!(!press(&mut ui, NamedKey::PageUp, plain, false));
    assert!(!press(
        &mut ui,
        NamedKey::Home,
        ModifiersState::SHIFT,
        false
    ));
    assert!(press(&mut ui, NamedKey::End, plain, false));
    assert!(!press(&mut ui, NamedKey::End, plain, true));
    ui.sync(&mut scene, size, 1.5)?;
    let last = ui
        .children(list)
        .context("mounted rows")?
        .last()
        .context("last row")?;
    assert_eq!(ui.list_item_position(*last), Some((100_000, 100_000)));
    assert_eq!(ui.focused(), Some(list));
    assert!(press(&mut ui, NamedKey::Tab, plain, false));
    assert_eq!(ui.focused(), Some(field));
    press(&mut ui, NamedKey::Home, plain, false);
    assert_eq!(ui.scroll_position(list), Some((1_999_920.0, 1_999_920.0)));
    assert!(ui.focus(Some(list)));
    assert!(ui.push_focus_trap(modal));
    assert!(!press(&mut ui, NamedKey::Home, plain, false));
    assert!(!access.perform(
        &mut ui,
        ActionRequest {
            action: Action::Focus,
            target_tree: TreeId::ROOT,
            target_node: list_access,
            data: None
        }
    ));
    assert!(ui.pop_focus_trap());
    assert_eq!(ui.focused(), Some(list));
    assert!(press(&mut ui, NamedKey::Home, plain, false));
    assert_eq!(
        ui.scroll_position(list).map(|(offset, _)| offset),
        Some(0.0)
    );
    Ok(())
}

#[test]
fn tree_arrows_take_precedence_over_scroll_fallback() -> anyhow::Result<()> {
    use crate::runtime::{Reactive, TreeEntry, ViewHost, VirtualTree};

    let graph = Reactive::default();
    let model = VirtualTree::new(
        &graph,
        vec![
            TreeEntry::new("root", "Folder", 0),
            TreeEntry::new("leaf", "Leaf", 1),
        ],
    )?;
    let mut host = ViewHost::new(graph, move || {
        let model = model.clone();
        Element::component(move |_| Ok(model.view(24.0)?.height(60.0)))
    });
    let size = PhysicalSize::new(200, 100);
    let mut scene = Scene::default();
    let mut keyboard = Keyboard::new(Keymap::default());
    for key in [
        NamedKey::Tab,
        NamedKey::ArrowDown,
        NamedKey::ArrowRight,
        NamedKey::ArrowRight,
    ] {
        host.sync(&mut scene, size, 1.0)?;
        let ui = host.ui_mut().context("tree UI")?;
        let stroke = Stroke {
            chord: KeyChord::new(Key::Named(key), ModifiersState::empty()),
            text: None,
            repeat: false,
        };
        assert!(keyboard.press(ui, stroke, Instant::now()), "{key:?}");
    }
    let ui = host.ui().context("focused tree")?;
    assert_eq!(ui.focused().and_then(|id| ui.label(id)), Some("Leaf"));
    for (key, expected) in [
        (NamedKey::ArrowUp, "Folder"),
        (NamedKey::ArrowDown, "Leaf"),
        (NamedKey::ArrowLeft, "Folder"),
        (NamedKey::End, "Leaf"),
        (NamedKey::Home, "Folder"),
    ] {
        host.sync(&mut scene, size, 1.0)?;
        let ui = host.ui_mut().context("tree UI")?;
        assert!(
            keyboard.press(
                ui,
                named_stroke(key, ModifiersState::empty(), false),
                Instant::now()
            ),
            "{key:?}"
        );
        assert_eq!(ui.focused().and_then(|id| ui.label(id)), Some(expected));
    }
    Ok(())
}

#[test]
fn section_list_keys_reveal_the_focused_row_and_leave_on_tab() -> anyhow::Result<()> {
    use crate::runtime::{ListSection, Reactive, SectionList, ViewHost};

    let graph = Reactive::default();
    let model = SectionList::new(
        &graph,
        vec![
            ListSection::new("a", "Alpha", 300),
            ListSection::new("empty", "Empty", 0),
        ],
    )?;
    let mut host = ViewHost::new(graph, {
        let model = model.clone();
        move || {
            let model = model.clone();
            Element::component(move |_| {
                Ok(Element::column([
                    model
                        .view(20.0, true, |_, row| format!("Row {row}"), |_| {})?
                        .height(80.0),
                    Element::button("After", || {}),
                ]))
            })
        }
    });
    let size = PhysicalSize::new(200, 140);
    let mut scene = Scene::default();
    let mut keyboard = Keyboard::new(Keymap::default());
    host.sync(&mut scene, size, 1.0)?;
    for (key, shift, expected, collapsed) in [
        (NamedKey::Tab, false, None, false),
        (NamedKey::ArrowDown, false, Some("Alpha"), false),
        (NamedKey::Enter, false, Some("Alpha"), true),
        (NamedKey::ArrowRight, false, Some("Alpha"), false),
        (NamedKey::ArrowRight, false, Some("Row 0"), false),
        (NamedKey::End, false, Some("Empty"), false),
        (NamedKey::ArrowUp, false, Some("Row 299"), false),
        (NamedKey::ArrowLeft, false, Some("Alpha"), false),
        (NamedKey::ArrowLeft, false, Some("Alpha"), true),
        (NamedKey::Tab, false, Some("After"), true),
        (NamedKey::Tab, true, None, true),
        (NamedKey::Home, false, Some("Alpha"), true),
    ] {
        let ui = host.ui_mut().context("section list")?;
        let modifiers = if shift {
            ModifiersState::SHIFT
        } else {
            ModifiersState::empty()
        };
        assert!(
            keyboard.press(ui, named_stroke(key, modifiers, false), Instant::now()),
            "{key:?} (shift={shift}) to {expected:?}"
        );
        host.sync(&mut scene, size, 1.0)?;
        let ui = host.ui().context("synced section list")?;
        let focused = ui.focused().context("focused element")?;
        assert_eq!(ui.label(focused), expected, "{key:?}");
        assert!(ui.visible_bounds(focused).is_some());
        if expected.is_none() {
            assert_eq!(ui.role(focused), Some(crate::runtime::Role::VirtualList));
        }
        assert_eq!(model.is_collapsed("a"), collapsed, "{key:?}");
    }
    Ok(())
}

#[test]
fn modifier_dead_escape_and_repeat_keys_preserve_command_sequence_rules() -> anyhow::Result<()> {
    let hits = Rc::new(Cell::new(0));
    let mut map = Keymap::default();
    map.register(action(EDIT), {
        let hits = Rc::clone(&hits);
        move |_| hits.set(hits.get() + 1)
    })?;
    map.bind(
        KeyContext::TextInput,
        [
            char_stroke("j").chord,
            char_stroke("k").chord,
            char_stroke("l").chord,
        ],
        EDIT,
    )?;
    map.bind(KeyContext::TextInput, [char_stroke("q").chord], EDIT)?;
    let mut input = Keyboard::new(map);
    let (mut ui, field, _) = fields()?;
    let now = Instant::now();
    for key in [
        NamedKey::Shift,
        NamedKey::Control,
        NamedKey::Alt,
        NamedKey::AltGraph,
        NamedKey::Super,
        NamedKey::Meta,
        NamedKey::Hyper,
    ] {
        assert!(!input.press(
            &mut ui,
            named_stroke(key, ModifiersState::empty(), false),
            now
        ));
        assert_eq!(input.deadline(&ui), None);
    }
    for key in ["j", "q"] {
        let mut repeated = char_stroke(key);
        repeated.repeat = true;
        assert!(!input.press(&mut ui, repeated, now));
        assert_eq!(input.deadline(&ui), None);
    }
    assert!(!input.press(&mut ui, char_stroke("j"), now));
    assert!(!input.press(&mut ui, char_stroke("k"), now + Duration::from_millis(1)));
    assert_eq!(
        input.deadline(&ui),
        Some(now + Duration::from_millis(1) + WAIT)
    );
    assert!(!input.press(
        &mut ui,
        named_stroke(NamedKey::Escape, ModifiersState::empty(), false),
        now
    ));
    assert_eq!(input.deadline(&ui), None);
    assert_eq!(ui.input_value(field), Some(""));
    assert!(!input.press(&mut ui, char_stroke("j"), now));
    assert!(!input.press(&mut ui, char_stroke("k"), now));
    assert!(input.press(&mut ui, char_stroke("l"), now));
    assert_eq!(hits.get(), 1);
    assert!(!input.press(&mut ui, char_stroke("j"), now));
    assert!(input.press(
        &mut ui,
        Stroke {
            chord: KeyChord::new(Key::Dead(Some('´')), ModifiersState::empty()),
            text: None,
            repeat: false,
        },
        now
    ));
    assert_eq!(ui.input_value(field), Some("j"));
    assert_eq!(input.deadline(&ui), None);
    assert!(input.press(
        &mut ui,
        Stroke {
            chord: KeyChord::new(Key::Dead(Some('é')), ModifiersState::empty()),
            text: Some("é".into()),
            repeat: false,
        },
        now
    ));
    assert_eq!(ui.input_value(field), Some("jé"));
    Ok(())
}

#[test]
fn editing_keys_shortcuts_and_composition_update_values_without_spurious_clipboard_access()
-> anyhow::Result<()> {
    let (mut ui, field, _) = fields()?;
    let mut input = Keyboard::new(Keymap::default());
    let now = Instant::now();
    let plain = ModifiersState::empty();
    let shortcut = if cfg!(target_os = "macos") {
        ModifiersState::SUPER
    } else {
        ModifiersState::CONTROL
    };
    assert!(input.press(&mut ui, char_stroke("abcd"), now));
    for key in [
        NamedKey::Home,
        NamedKey::ArrowRight,
        NamedKey::Delete,
        NamedKey::End,
        NamedKey::Backspace,
    ] {
        assert!(input.press(&mut ui, named_stroke(key, plain, false), now));
    }
    assert_eq!(ui.input_value(field), Some("ac"));
    assert!(input.press(
        &mut ui,
        named_stroke(NamedKey::ArrowLeft, ModifiersState::SHIFT, false),
        now
    ));
    assert!(input.press(
        &mut ui,
        named_stroke(NamedKey::Home, ModifiersState::SHIFT, false),
        now
    ));
    assert!(input.press(&mut ui, named_stroke(NamedKey::End, plain, false), now));
    for key in ["c", "x", "v"] {
        let mut stroke = char_stroke(key);
        stroke.chord = KeyChord::new(Key::Character(key.into()), shortcut);
        stroke.repeat = key == "v";
        assert!(!input.press(&mut ui, stroke, now));
    }
    assert!(input.clipboard.is_none());
    let mut command = |ui: &mut Ui, key: &str, modifiers| {
        let mut stroke = char_stroke(key);
        stroke.chord = KeyChord::new(Key::Character(key.into()), modifiers);
        input.press(ui, stroke, now)
    };
    assert!(command(&mut ui, "a", shortcut));
    assert!(command(&mut ui, "X", plain));
    assert_eq!(ui.input_value(field), Some("X"));
    assert!(command(&mut ui, "z", shortcut));
    assert_eq!(ui.input_value(field), Some("ac"));
    assert!(command(&mut ui, "z", shortcut | ModifiersState::SHIFT));
    assert_eq!(ui.input_value(field), Some("X"));
    #[cfg(not(target_os = "macos"))]
    {
        assert!(command(&mut ui, "z", shortcut));
        assert!(command(&mut ui, "y", shortcut));
        assert_eq!(ui.input_value(field), Some("X"));
    }
    assert!(!command(&mut ui, "b", ModifiersState::SUPER));
    assert!(!command(&mut ui, "b", ModifiersState::CONTROL));
    assert!(!input.press(&mut ui, named_stroke(NamedKey::Enter, plain, false), now));
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "中文",
        cursor: None
    }));
    assert!(!input.press(&mut ui, char_stroke("ignored"), now));
    assert!(input.press(&mut ui, named_stroke(NamedKey::Escape, plain, false), now));
    assert!(!ui.is_composing());
    assert_eq!(ui.input_value(field), Some("X"));
    Ok(())
}

#[test]
fn pointer_focus_and_keyboard_visible_focus_paint_different_states() -> anyhow::Result<()> {
    use apex::core::{Color, Point};
    use apex::scene::{Fill, Primitive};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::button("Focus", || {})
            .classes("focus:bg-[#7f0000] focus-visible:bg-[#007f00]")
            .width(100.0)
            .height(40.0),
    )?;
    let mut color = |ui: &mut Ui| -> anyhow::Result<Fill> {
        ui.sync(&mut scene, PhysicalSize::new(120, 80), 1.0)?;
        scene
            .paint_items()
            .iter()
            .find_map(|item| match item.draw() {
                Primitive::Quad(quad) if quad.bounds().size() == [100.0, 40.0] => {
                    Some(quad.fill().clone())
                }
                _ => None,
            })
            .context("button background")
    };
    let normal = color(&mut ui)?;
    let pointer = Fill::Solid(Color::rgb(127, 0, 0).into());
    let keyboard = Fill::Solid(Color::rgb(0, 127, 0).into());
    let point = Some(Point::new(20.0, 20.0));
    assert!(ui.focus_at(point, false)?);
    assert_eq!(ui.focused(), ui.view());
    assert_eq!(color(&mut ui)?, pointer);
    let now = Instant::now();
    let mut input = Keyboard::new(Keymap::default());
    assert!(!input.press(
        &mut ui,
        named_stroke(NamedKey::Control, ModifiersState::CONTROL, false),
        now
    ));
    assert_eq!(color(&mut ui)?, pointer);
    assert!(input.press(
        &mut ui,
        named_stroke(NamedKey::Tab, ModifiersState::empty(), false),
        now
    ));
    assert_eq!(ui.focused(), ui.view());
    assert_eq!(color(&mut ui)?, keyboard);
    assert!(ui.window_focus(false));
    assert_eq!(color(&mut ui)?, normal);
    assert!(ui.window_focus(true));
    assert_eq!(color(&mut ui)?, keyboard);
    assert!(ui.focus_at(point, false)?);
    assert_eq!(color(&mut ui)?, pointer);
    assert!(!ui.focus_at(point, false)?);
    Ok(())
}

#[test]
fn button_activation_ignores_repeat_and_tab_moves_in_both_directions() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let clicks = Rc::new(Cell::new(0));
    ui.set_view(
        &mut scene,
        Element::column([
            Element::button("One", {
                let clicks = Rc::clone(&clicks);
                move || clicks.set(clicks.get() + 1)
            })
            .key("one"),
            Element::button("Two", || {}).key("two"),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0)?;
    let one = ui.find_by_key("one").context("one")?;
    let two = ui.find_by_key("two").context("two")?;
    let mut input = Keyboard::new(Keymap::default());
    let now = Instant::now();
    let plain = ModifiersState::empty();
    assert!(!input.press(&mut ui, char_stroke("x"), now));
    assert!(input.press(&mut ui, named_stroke(NamedKey::Tab, plain, false), now));
    assert_eq!(ui.focused(), Some(one));
    for key in [NamedKey::Enter, NamedKey::Space] {
        assert!(!input.press(&mut ui, named_stroke(key, plain, true), now));
        assert!(input.press(&mut ui, named_stroke(key, plain, false), now));
    }
    assert_eq!(clicks.get(), 2);
    assert!(input.press(&mut ui, named_stroke(NamedKey::Tab, plain, false), now));
    assert_eq!(ui.focused(), Some(two));
    assert!(input.press(
        &mut ui,
        named_stroke(NamedKey::Tab, ModifiersState::SHIFT, false),
        now
    ));
    assert_eq!(ui.focused(), Some(one));
    assert!(!input.press(&mut ui, char_stroke("x"), now));
    Ok(())
}

#[test]
fn browser_button_enter_repeats_and_space_waits_for_release() -> anyhow::Result<()> {
    use crate::runtime::{Color, Fill, Primitive};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let size = PhysicalSize::new(200, 100);
    let count = Rc::new(Cell::new(0));
    let view = |disabled| {
        Element::column([
            Element::browser_button("One", {
                let count = count.clone();
                move || count.set(count.get() + 1)
            })
            .key("one")
            .width(100.0)
            .height(40.0)
            .classes("bg-black active:bg-[#00007f]")
            .disabled(disabled),
            Element::button("Two", || {}).key("two"),
        ])
    };
    ui.set_view(&mut scene, view(false))?;
    let mut paint = |ui: &mut Ui| {
        ui.sync(&mut scene, size, 1.0)?;
        scene
            .paint_items()
            .iter()
            .find_map(|item| match item.draw() {
                Primitive::Quad(quad) if quad.bounds().size() == [100.0, 40.0] => {
                    Some(quad.fill().clone())
                }
                _ => None,
            })
            .context("button background")
    };
    let one = ui.find_by_key("one").context("one")?;
    let two = ui.find_by_key("two").context("two")?;
    let normal = paint(&mut ui)?;
    let active = Fill::Solid(Color::rgb(0, 0, 127).into());
    assert_ne!(active, normal);
    assert!(ui.focus(Some(one)));
    let now = Instant::now();
    let plain = ModifiersState::empty();
    let mut input = Keyboard::new(Keymap::default());
    assert!(input.press(&mut ui, named_stroke(NamedKey::Space, plain, false), now));
    assert!(!input.press(&mut ui, named_stroke(NamedKey::Space, plain, true), now));
    assert_eq!(count.get(), 0);
    assert_eq!(paint(&mut ui)?, active);
    assert!(ui.release_browser_button_space());
    assert!(!ui.release_browser_button_space());
    assert_eq!(count.get(), 1);
    assert_eq!(paint(&mut ui)?, normal);

    for repeat in [false, true] {
        assert!(input.press(&mut ui, named_stroke(NamedKey::Enter, plain, repeat), now));
    }
    assert_eq!(count.get(), 3);
    assert_eq!(paint(&mut ui)?, normal);

    assert!(input.press(
        &mut ui,
        named_stroke(NamedKey::Space, ModifiersState::SHIFT, false),
        now
    ));
    assert!(ui.focus(Some(two)));
    assert!(ui.focus(Some(one)));
    assert!(!ui.release_browser_button_space());
    assert_eq!(paint(&mut ui)?, normal);
    assert!(input.press(&mut ui, named_stroke(NamedKey::Space, plain, false), now));
    assert!(ui.window_focus(false));
    assert!(!input.press(&mut ui, named_stroke(NamedKey::Enter, plain, false), now));
    assert!(ui.window_focus(true));
    assert!(!ui.release_browser_button_space());
    assert_eq!(paint(&mut ui)?, normal);

    let mut map = Keymap::default();
    map.register(action(CONTENT), |_| {})?;
    map.bind(
        KeyContext::Window,
        [
            named_stroke(NamedKey::Space, plain, false).chord,
            char_stroke("x").chord,
        ],
        CONTENT,
    )?;
    let mut chords = Keyboard::new(map);
    assert!(!chords.press(&mut ui, named_stroke(NamedKey::Space, plain, false), now));
    assert!(!ui.release_browser_button_space());
    assert!(!chords.timeout(&mut ui, now + WAIT));
    assert_eq!(paint(&mut ui)?, normal);

    assert!(input.press(&mut ui, named_stroke(NamedKey::Space, plain, false), now));
    ui.set_view(&mut scene, view(true))?;
    assert_eq!(ui.find_by_key("one"), Some(one));
    assert!(!ui.release_browser_button_space());
    assert_eq!(ui.focused(), None);
    assert_eq!(count.get(), 3);
    Ok(())
}

#[test]
fn password_submit_and_reveal_keep_the_controlled_value_and_focus() -> anyhow::Result<()> {
    use crate::runtime::{
        AccessibilityState, UiConfig,
        widgets::{PasswordBoxModel, password_box_view},
    };
    use std::cell::RefCell;

    let model = Rc::new(RefCell::new(PasswordBoxModel::default()));
    let commits = Rc::new(RefCell::new(Vec::new()));
    let render = || {
        password_box_view(
            &model.borrow(),
            "Password",
            &UiConfig::default(),
            {
                let model = model.clone();
                move |value| {
                    assert!(model.borrow_mut().set_value(value));
                }
            },
            {
                let model = model.clone();
                move |reveal| model.borrow_mut().set_revealed(reveal)
            },
            {
                let commits = commits.clone();
                move |value| commits.borrow_mut().push(value)
            },
        )
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let size = PhysicalSize::new(440, 96);
    ui.set_view(&mut scene, render())?;
    ui.sync(&mut scene, size, 1.0)?;
    let &[field, toggle] = ui
        .view()
        .and_then(|root| ui.children(root))
        .context("password controls")?
    else {
        anyhow::bail!("expected a field and a reveal toggle");
    };
    let now = Instant::now();
    let mut keyboard = Keyboard::new(Keymap::default());
    let press = |keyboard: &mut Keyboard, ui: &mut Ui, key, repeat| {
        keyboard.press(ui, named_stroke(key, ModifiersState::empty(), repeat), now)
    };
    assert!(model.borrow().obscured());
    assert!(press(&mut keyboard, &mut ui, NamedKey::Tab, false));
    assert_eq!(ui.focused(), Some(field));
    assert!(press(&mut keyboard, &mut ui, NamedKey::Enter, false));
    assert_eq!(commits.borrow().as_slice(), [""]);
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "ni",
        cursor: Some((2, 2))
    }));
    assert!(!press(&mut keyboard, &mut ui, NamedKey::Enter, false));
    assert_eq!(model.borrow().value(), "");
    assert!(ui.edit_text(TextCommand::Commit("\u{4f60}")));
    ui.set_view(&mut scene, render())?;
    ui.sync(&mut scene, size, 1.0)?;
    assert!(!press(&mut keyboard, &mut ui, NamedKey::Enter, true));
    assert!(press(&mut keyboard, &mut ui, NamedKey::Enter, false));
    assert_eq!(commits.borrow().as_slice(), ["", "\u{4f60}"]);
    assert!(press(&mut keyboard, &mut ui, NamedKey::Tab, false));
    assert_eq!(ui.focused(), Some(toggle));
    assert!(press(&mut keyboard, &mut ui, NamedKey::Space, false));
    assert!(!model.borrow().obscured());
    ui.set_view(&mut scene, render())?;
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(ui.focused(), Some(toggle));
    assert_eq!(ui.label(toggle), Some("Hide password"));
    assert_eq!(
        ui.accessibility_state(toggle),
        Some(AccessibilityState::Toggled(Some(true)))
    );
    assert!(press(&mut keyboard, &mut ui, NamedKey::Enter, false));
    assert!(model.borrow().obscured());
    assert_eq!(model.borrow().value(), "\u{4f60}");
    Ok(())
}

#[test]
fn search_box_keyboard_rejects_blank_and_repeat_and_keeps_focus_for_ime() -> anyhow::Result<()> {
    use std::cell::RefCell;

    use apex::components::widgets::{SearchBoxEvent, SearchBoxModel, search_box_view};
    use apex::components::{Role, UiConfig};
    use apex::reactive::Reactive;

    let graph = Reactive::default();
    let state = graph.signal(SearchBoxModel::default());
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let build = || {
        search_box_view(&state, "Search", "Find a file", &UiConfig::default(), {
            let events = Rc::clone(&events);
            move |event| events.borrow_mut().push(event)
        })
    };
    let size = PhysicalSize::new(480, 280);
    ui.set_view(&mut scene, build())?;
    ui.sync(&mut scene, size, 1.0)?;
    let field = ui.find_by_key("search-input").context("search field")?;
    assert_eq!(ui.role(field), Some(Role::SearchInput));
    assert!(ui.focus(Some(field)));
    assert!(ui.accepts_text());
    let now = Instant::now();
    let mut input = Keyboard::new(Keymap::default());
    let press = |input: &mut Keyboard, ui: &mut Ui, key, repeat| {
        input.press(ui, named_stroke(key, ModifiersState::empty(), repeat), now)
    };
    input.press(&mut ui, char_stroke("　 "), now);
    press(&mut input, &mut ui, NamedKey::Enter, false);
    assert!(events.borrow().is_empty());
    press(&mut input, &mut ui, NamedKey::Escape, false);
    assert_eq!(events.borrow().as_slice(), [SearchBoxEvent::Clear]);
    ui.set_view(&mut scene, build())?;
    ui.sync(&mut scene, size, 1.0)?;
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "文",
        cursor: Some((3, 3))
    }));
    assert!(!press(&mut input, &mut ui, NamedKey::Enter, false));
    assert!(press(&mut input, &mut ui, NamedKey::Escape, false));
    assert_eq!(state.get().query(), "");
    assert_eq!(
        events.borrow().len(),
        1,
        "first escape only cancels composition"
    );
    assert!(ui.edit_text(TextCommand::Commit("ap")));
    let revision = state.get().revision();
    assert_eq!(
        events.borrow().last(),
        Some(&SearchBoxEvent::Suggest {
            query: Rc::from("ap"),
            revision
        })
    );
    state.update(|model| assert!(model.set_suggestions(revision, ["apex", "app"])));
    ui.set_view(&mut scene, build())?;
    ui.sync(&mut scene, size, 1.0)?;
    for key in [NamedKey::ArrowDown, NamedKey::ArrowDown, NamedKey::ArrowUp] {
        assert!(press(&mut input, &mut ui, key, false));
        assert_eq!(ui.focused(), Some(field));
        assert_eq!(state.get().query(), "ap");
    }
    assert!(!press(&mut input, &mut ui, NamedKey::Enter, true));
    press(&mut input, &mut ui, NamedKey::Enter, false);
    press(&mut input, &mut ui, NamedKey::Enter, false);
    let revision = state.get().revision();
    assert_eq!(state.get().query(), "apex");
    assert_eq!(
        events.borrow().len(),
        3,
        "distinct fast Enter events also deduplicate before sync"
    );
    let submit = SearchBoxEvent::Submit {
        query: Rc::from("apex"),
        revision,
    };
    assert_eq!(events.borrow().last(), Some(&submit));
    state.update(|model| model.finish_submission(revision));
    press(&mut input, &mut ui, NamedKey::Enter, false);
    assert_eq!(events.borrow().last(), Some(&submit));
    assert_eq!(events.borrow().len(), 4);
    assert!(press(&mut input, &mut ui, NamedKey::Escape, false));
    assert!(state.get().query().is_empty());
    assert_eq!(events.borrow().last(), Some(&SearchBoxEvent::Clear));
    Ok(())
}

#[test]
fn date_time_picker_keyboard_edits_commits_and_cancels_without_losing_focus() -> anyhow::Result<()>
{
    use std::cell::RefCell;

    use apex::components::UiConfig;
    use apex::components::widgets::{
        CalendarDate, DateTimeFormat, DateTimePickerModel, DateTimeValue, date_time_picker_view,
    };
    use apex::reactive::Reactive;

    let date = CalendarDate::new(2024, 2, 29).context("date")?;
    let initial = DateTimeValue::new(date, 23, 59, 58).context("time")?;
    let graph = Reactive::default();
    let state = graph
        .signal(DateTimePickerModel::new(initial, DateTimeFormat::Hour24, 0, 1).context("config")?);
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let build = || {
        date_time_picker_view(&state, "Start", &UiConfig::default(), {
            let events = Rc::clone(&events);
            move |value| events.borrow_mut().push(value)
        })
    };
    let sync = |ui: &mut Ui, scene: &mut Scene| -> anyhow::Result<()> {
        ui.set_view(scene, build())?;
        ui.sync(scene, PhysicalSize::new(640, 380), 1.0)?;
        Ok(())
    };
    sync(&mut ui, &mut scene)?;
    let field = ui
        .find_by_key("date-time-input")
        .context("date/time input")?;
    assert_eq!(ui.role(field), Some(Role::SpinButton));
    assert!(ui.focus(Some(field)));
    assert!(ui.accepts_text());
    let mut keyboard = Keyboard::new(Keymap::default());
    let mut press = |ui: &mut Ui, key| {
        keyboard.press(
            ui,
            named_stroke(key, ModifiersState::empty(), false),
            Instant::now(),
        )
    };
    for (key, draft) in [
        (NamedKey::ArrowUp, "2024-03-01 00:00:58"),
        (NamedKey::ArrowDown, "2024-02-29 23:59:58"),
        (NamedKey::Home, "2024-02-29 00:00:00"),
        (NamedKey::End, "2024-02-29 23:59:59"),
    ] {
        assert!(press(&mut ui, key));
        sync(&mut ui, &mut scene)?;
        assert_eq!(ui.input_value(field), Some(draft));
        assert_eq!(ui.focused(), Some(field));
        assert_eq!(state.get().value(), initial);
    }
    assert!(ui.edit_text(TextCommand::Preedit {
        text: "文",
        cursor: None
    }));
    assert!(!press(&mut ui, NamedKey::Enter));
    assert!(!press(&mut ui, NamedKey::ArrowDown));
    assert!(press(&mut ui, NamedKey::Escape));
    assert_eq!(ui.input_value(field), Some("2024-02-29 23:59:59"));
    assert!(events.borrow().is_empty());
    assert!(press(&mut ui, NamedKey::Enter));
    let committed = DateTimeValue::new(date, 23, 59, 59).context("time")?;
    assert_eq!(events.borrow().as_slice(), [committed]);
    assert_eq!(state.get().value(), committed);
    assert!(ui.set_input_value(field, "2023-02-29 23:59:59"));
    assert!(press(&mut ui, NamedKey::Enter));
    sync(&mut ui, &mut scene)?;
    assert_eq!(ui.input_value(field), Some("2023-02-29 23:59:59"));
    assert_eq!(events.borrow().as_slice(), [committed]);
    assert!(press(&mut ui, NamedKey::Escape));
    sync(&mut ui, &mut scene)?;
    assert_eq!(ui.input_value(field), Some("2024-02-29 23:59:59"));
    assert_eq!(ui.focused(), Some(field));
    Ok(())
}

#[test]
fn log_viewport_tab_and_home_end_page_keys_scroll_the_mounted_rows() -> anyhow::Result<()> {
    use crate::runtime::{Log, LogEntry, LogLevel, Reactive, Role};

    let graph = Reactive::default();
    let log = Log::new(&graph, 100);
    log.set_auto_scroll(false);
    log.extend((0..80).map(|i| LogEntry::new(LogLevel::Info, i.to_string())));
    let size = PhysicalSize::new(280, 240);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::button("Before", || {}),
            log.view(20.0)?.height(100.0),
            Element::button("After", || {}),
        ]),
    )?;
    ui.sync(&mut scene, size, 1.0)?;
    let &[before, panel, after] = ui
        .children(ui.view().context("view")?)
        .context("controls")?
    else {
        anyhow::bail!("expected three controls");
    };
    let viewport = ui.children(panel).context("log panel")?[0];
    assert_eq!(ui.role(viewport), Some(Role::Scroll));
    let mut keyboard = Keyboard::new(Keymap::default());
    let mut press = |ui: &mut Ui, key| {
        keyboard.press(
            ui,
            named_stroke(key, ModifiersState::empty(), false),
            Instant::now(),
        )
    };
    assert!(ui.focus(Some(before)));
    assert!(press(&mut ui, NamedKey::Tab));
    assert_eq!(ui.focused(), Some(viewport));
    assert!(press(&mut ui, NamedKey::PageDown));
    assert_eq!(ui.scroll_position(viewport), Some((80.0, 1520.0)));
    assert!(press(&mut ui, NamedKey::PageUp));
    assert_eq!(ui.scroll_position(viewport), Some((0.0, 1520.0)));
    assert!(press(&mut ui, NamedKey::End));
    ui.sync(&mut scene, size, 1.0)?;
    let last = *ui
        .children(viewport)
        .context("rows")?
        .last()
        .context("last row")?;
    let text = ui.children(last).context("last row text")?[0];
    assert_eq!(ui.label(text), Some("Info: 79"));
    assert!(ui.visible_bounds(text).is_some());
    assert_eq!(ui.focused(), Some(viewport));
    assert!(press(&mut ui, NamedKey::Home));
    assert_eq!(ui.scroll_position(viewport), Some((0.0, 1520.0)));
    assert!(press(&mut ui, NamedKey::Tab));
    assert_eq!(ui.focused(), Some(after));
    Ok(())
}

#[test]
fn code_editor_host_keys_indent_navigate_and_respect_read_only() -> anyhow::Result<()> {
    use crate::runtime::widgets::CodeEditor;

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let editor = CodeEditor::new("abcd\nx\nxyz\nthird\nfourth\nfifth\nsixth");
    let mut keyboard = Keyboard::new(Keymap::default());
    let plain = ModifiersState::empty();
    let shift = ModifiersState::SHIFT;
    let shortcut = if cfg!(target_os = "macos") {
        ModifiersState::SUPER
    } else {
        ModifiersState::CONTROL
    };
    let now = Instant::now();
    let view = |read_only| {
        Element::column([
            editor.view("Source", read_only).height(66.0),
            Element::button("After", || {}),
        ])
    };
    ui.set_view(&mut scene, view(false))?;
    ui.sync(&mut scene, PhysicalSize::new(300, 170), 1.0)?;
    let root = ui.view().context("root")?;
    let [id, after] = ui.children(root).context("view children")? else {
        anyhow::bail!("expected editor and next button");
    };
    let (id, after) = (*id, *after);
    assert!(ui.focus(Some(id)));
    let send = |keyboard: &mut Keyboard, ui: &mut Ui, key, mods| {
        assert!(
            keyboard.press(ui, named_stroke(key, mods, false), now),
            "{key:?}"
        );
    };
    for key in [NamedKey::End, NamedKey::ArrowDown] {
        send(&mut keyboard, &mut ui, key, plain);
    }
    assert_eq!((*editor.status().line(), *editor.status().column()), (2, 2));
    send(&mut keyboard, &mut ui, NamedKey::ArrowDown, plain);
    assert_eq!((*editor.status().line(), *editor.status().column()), (3, 4));
    send(&mut keyboard, &mut ui, NamedKey::PageDown, plain);
    assert_eq!(*editor.status().line(), 6);
    send(&mut keyboard, &mut ui, NamedKey::PageUp, plain);
    send(&mut keyboard, &mut ui, NamedKey::Home, plain);
    send(&mut keyboard, &mut ui, NamedKey::Tab, plain);
    assert!(editor.text().contains("\n    xyz\n"));
    send(&mut keyboard, &mut ui, NamedKey::Tab, shift);
    assert!(editor.text().contains("\nxyz\n"));
    for (key, expected) in [("z", "\n    xyz\n"), ("y", "\nxyz\n")] {
        let mut stroke = char_stroke(key);
        stroke.chord = KeyChord::new(Key::Character(key.into()), shortcut);
        assert!(keyboard.press(&mut ui, stroke, now));
        assert!(editor.text().contains(expected));
    }
    send(&mut keyboard, &mut ui, NamedKey::End, plain);
    send(&mut keyboard, &mut ui, NamedKey::ArrowLeft, shift);
    assert_eq!(ui.clipboard_selection().as_deref(), Some("z"));
    send(
        &mut keyboard,
        &mut ui,
        NamedKey::Tab,
        ModifiersState::CONTROL,
    );
    assert_eq!(ui.focused(), Some(after));
    ui.set_view(&mut scene, view(true))?;
    ui.sync(&mut scene, PhysicalSize::new(300, 170), 1.0)?;
    assert!(ui.focus(Some(id)));
    assert!(!ui.accepts_text());
    assert!(ui.ime_area().is_none());
    let unchanged = editor.text();
    for key in [NamedKey::Enter, NamedKey::Backspace, NamedKey::Delete] {
        assert!(!keyboard.press(&mut ui, named_stroke(key, plain, false), now));
    }
    assert!(!keyboard.press(&mut ui, char_stroke("x"), now));
    send(&mut keyboard, &mut ui, NamedKey::Home, plain);
    send(&mut keyboard, &mut ui, NamedKey::ArrowRight, shift);
    assert_eq!(ui.clipboard_selection().as_deref(), Some("x"));
    assert_eq!(editor.text(), unchanged);
    send(&mut keyboard, &mut ui, NamedKey::Tab, plain);
    assert_eq!(ui.focused(), Some(after));
    Ok(())
}

#[test]
fn code_editor_long_line_reveal_scroll_drag_and_theme_are_bounded() -> anyhow::Result<()> {
    use crate::runtime::widgets::CodeEditor;
    use crate::runtime::{PointerInput, Theme};
    use apex::core::Point;

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let text = format!("{}\n{}", "x".repeat(65_536), "middle\n".repeat(20_000));
    let editor = CodeEditor::new(&text);
    let size = PhysicalSize::new(320, 120);
    ui.set_view(&mut scene, editor.view("Source", false).height(110.0))?;
    ui.sync(&mut scene, size, 1.0)?;
    let field = ui.view().context("editor")?;
    assert!(ui.focus(Some(field)));
    assert!(ui.edit_text(TextCommand::End(false)));
    ui.sync(&mut scene, size, 1.0)?;
    let rows = ui.children(field).context("visible rows")?;
    assert!(rows.len() <= 9, "{} retained rows", rows.len());
    let (start, window) = ui.code_editor_line(rows[0]).context("long line")?;
    assert!(start > 64_000 && window.len() <= 1_025);
    let candidate = ui.ime_area().context("revealed caret")?;
    assert!(candidate.edges()[0] > 45.0 && candidate.edges()[2] <= 320.0);
    assert_eq!(*editor.status().column(), 65_537);
    assert!(ui.edit_text(TextCommand::Insert("终")));
    assert!(editor.text().contains("x终\nmiddle\n"));
    ui.sync(&mut scene, size, 1.0)?;
    let before_drag = editor.status();
    ui.pointer_input(
        PointerInput::Down { extend: false },
        Some(Point::new(64.0, 11.0)),
    )?;
    assert!(ui.pointer_input(PointerInput::Move, Some(Point::new(103.0, 11.0)))?);
    ui.pointer_input(PointerInput::Up, Some(Point::new(103.0, 11.0)))?;
    let selection = editor.status();
    assert!(*selection.head() > *selection.anchor() && *selection.head() < *before_drag.head());
    assert!(ui.clipboard_selection().is_some_and(|s| s.len() > 1));
    ui.sync(&mut scene, size, 1.0)?;
    assert!(ui.scroll_by(Point::new(112.0, 42.0), 22.0 * 10_000.0));
    ui.sync(&mut scene, size, 1.0)?;
    let rows = ui.children(field).context("window after wheel")?;
    assert!(rows.len() <= 14, "{} retained rows", rows.len());
    assert!(ui.code_editor_line(rows[0]).context("scrolled line")?.0 > 100_000);
    assert_eq!(editor.status(), selection);
    assert!(ui.ime_area().is_none());
    ui.set_theme(Theme::DARK);
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(ui.code_editor_status(field), Some(selection));
    assert_eq!(editor.text(), text.replacen("x\n", "x终\n", 1));
    assert!(ui.edit_text(TextCommand::Start(false)));
    ui.sync(&mut scene, size, 1.0)?;
    assert!(ui.ime_area().is_some());
    Ok(())
}

#[test]
fn agenda_host_keys_reveal_dates_entries_and_leave_on_tab() -> anyhow::Result<()> {
    use std::cell::RefCell;

    use apex::components::widgets::{AgendaEntry, AgendaEvent, AgendaView, CalendarDate};

    use crate::runtime::{Reactive, ViewHost};

    let first = CalendarDate::new(2025, 12, 31).context("first day")?;
    let last = CalendarDate::new(2026, 1, 1).context("last day")?;
    let graph = Reactive::default();
    let model = AgendaView::new(
        &graph,
        (0..300)
            .map(|index| AgendaEntry::new(first, format!("Row {index}")))
            .chain([AgendaEntry::new(last, "New year")]),
        None,
    );
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut host = ViewHost::new(graph, {
        let (model, events) = (model.clone(), Rc::clone(&events));
        move || {
            let (model, events) = (model.clone(), Rc::clone(&events));
            Element::component(move |_| {
                let events = Rc::clone(&events);
                model.view(move |event| events.borrow_mut().push(event))
            })
        }
    });
    let mut keyboard = Keyboard::new(Keymap::default());
    let mut scene = Scene::default();
    let size = PhysicalSize::new(300, 240);
    host.sync(&mut scene, size, 1.0)?;
    for (key, expected, selected) in [
        (NamedKey::Tab, None, None),
        (NamedKey::Home, Some("2025-12-31"), None),
        (NamedKey::ArrowDown, Some("Row 0"), None),
        (NamedKey::Enter, Some("Row 0"), Some(first)),
        (NamedKey::End, Some("New year"), Some(first)),
        (NamedKey::ArrowUp, Some("2026-01-01"), Some(first)),
        (NamedKey::Enter, Some("2026-01-01"), Some(last)),
        (NamedKey::Tab, Some("Add event"), Some(last)),
        (NamedKey::Enter, Some("Add event"), Some(last)),
    ] {
        assert!(
            keyboard.press(
                host.ui_mut().context("agenda")?,
                named_stroke(key, ModifiersState::empty(), false),
                Instant::now()
            ),
            "{key:?}"
        );
        host.sync(&mut scene, size, 1.0)?;
        let ui = host.ui().context("synced agenda")?;
        let focused = ui.focused().context("focused agenda row")?;
        assert_eq!(ui.label(focused), expected, "{key:?}");
        assert!(ui.visible_bounds(focused).is_some());
        assert_eq!(model.selected_date(), selected);
        if expected.is_none() {
            assert_eq!(ui.role(focused), Some(Role::VirtualList));
        }
    }
    assert_eq!(
        *events.borrow(),
        [
            AgendaEvent::Select(first),
            AgendaEvent::Select(last),
            AgendaEvent::Add(last)
        ]
    );
    Ok(())
}

#[test]
fn splash_keys_stay_inside_modal_and_restore_previous_focus() -> anyhow::Result<()> {
    use apex::components::UiConfig;
    use apex::components::widgets::{SplashEvent, SplashScreen};
    use apex::reactive::Reactive;

    for key in [NamedKey::Escape, NamedKey::Enter, NamedKey::Space] {
        for skippable in [true, false] {
            let graph = Reactive::default();
            let event = Rc::new(Cell::new(None));
            let finish = event.clone();
            let model = SplashScreen::new(&graph, "Apex", "", skippable, move |value| {
                assert!(finish.replace(Some(value)).is_none());
            });
            let show = graph.signal(false);
            let mut host = crate::runtime::ViewHost::new(graph, {
                let (show, model, event) = (show.clone(), model.clone(), event.clone());
                move || {
                    let event = event.clone();
                    let content = Element::button("Open", move || {
                        event.set(Some(SplashEvent::Finish));
                    })
                    .key("open");
                    if show.get() {
                        model.view(content, &UiConfig::default())
                    } else {
                        Element::stack([content]).width(240.0).height(180.0)
                    }
                }
            });
            let now = Instant::now();
            let size = PhysicalSize::new(240, 180);
            let mut scene = Scene::default();
            host.sync_at(&mut scene, size, 1.0, now)?;
            let ui = host.ui_mut().context("initial UI")?;
            let previous = ui.find_by_key("open").context("opener")?;
            assert!(ui.focus(Some(previous)));
            show.set(true);
            host.sync_at(&mut scene, size, 1.0, now)?;
            let ui = host.ui_mut().context("modal UI")?;
            let focus = ui.focused().context("modal focus")?;
            let dialog = ui.focus_trap().context("modal trap")?;
            assert_ne!(focus, previous);
            assert!(!ui.can_focus(previous));
            if skippable {
                assert_eq!(ui.label(focus), Some("Skip"));
            } else {
                assert_eq!(focus, dialog);
            }

            let mut map = Keymap::default();
            let mapped = Rc::new(Cell::new(0));
            let count = mapped.clone();
            map.register(action(CONTENT), move |_| count.set(count.get() + 1))?;
            map.bind(
                KeyContext::Window,
                [named_stroke(key, ModifiersState::empty(), false).chord],
                CONTENT,
            )?;
            let mut keys = Keyboard::new(map);
            for modifiers in [ModifiersState::empty(), ModifiersState::SHIFT] {
                keys.press(ui, named_stroke(NamedKey::Tab, modifiers, false), now);
                assert_eq!(ui.focused(), Some(focus));
            }
            // A screen reader can focus the dialog itself; the shortcuts still work.
            if skippable {
                assert!(ui.focus(Some(dialog)));
            }
            assert!(!keys.press(ui, named_stroke(key, ModifiersState::empty(), true), now));
            assert!(event.get().is_none());
            assert_eq!(
                keys.press(ui, named_stroke(key, ModifiersState::empty(), false), now),
                skippable
            );
            if skippable {
                assert_eq!(event.get(), Some(SplashEvent::Skip));
            } else {
                assert!(event.get().is_none());
                assert_eq!(model.progress(), Some(0.0));
                model.set_progress(f32::NAN);
                model.set_progress(f32::INFINITY);
                model.set_progress(-1.0);
                assert_eq!(model.progress(), Some(0.0));
                model.set_progress(1.0);
                assert_eq!(event.get(), Some(SplashEvent::Finish));
            }
            assert_eq!(mapped.get(), 0);
            model.set_progress(0.2);
            assert_eq!(model.progress(), None);
            host.sync_at(&mut scene, size, 1.0, now)?;
            let ui = host.ui().context("revealed UI")?;
            assert_eq!(ui.focused(), Some(previous));
            assert!(ui.focus_trap().is_none());
        }
    }
    Ok(())
}

#[test]
fn icon_button_keyboard_skips_blocked_controls_and_activates_once_per_key() -> anyhow::Result<()> {
    use crate::runtime::UiConfig;
    use crate::runtime::widgets::{BaseState, IconButtonShape, WidgetSize, icon_button_view};

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let config = UiConfig::default();
    let hits = Rc::new(Cell::new(0));
    let base = BaseState::new();
    let icon = |label: &str, state| {
        let hits = hits.clone();
        icon_button_view(
            "X",
            label,
            WidgetSize::Md,
            IconButtonShape::Circle,
            state,
            &config,
            move || hits.set(hits.get() + 1),
        )
    };
    ui.set_view(
        &mut scene,
        Element::row([
            Element::button("Before", || {}),
            icon("Open", base)?,
            icon("Disabled", base.with_disabled(true))?,
            icon("Loading", base.with_loading(true))?,
            Element::button("After", || {}),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(300, 80), 1.0)?;
    let &[before, open, disabled, loading, after] = ui
        .view()
        .and_then(|root| ui.children(root))
        .context("buttons")?
    else {
        anyhow::bail!("expected five controls");
    };
    assert!(!ui.can_focus(disabled));
    assert!(!ui.can_focus(loading));
    let mut keyboard = Keyboard::new(Keymap::default());
    let now = Instant::now();
    let press = |keyboard: &mut Keyboard, ui: &mut Ui, key, modifiers, repeat| {
        keyboard.press(ui, named_stroke(key, modifiers, repeat), now)
    };
    let none = ModifiersState::empty();
    assert!(press(&mut keyboard, &mut ui, NamedKey::Tab, none, false));
    assert_eq!(ui.focused(), Some(before));
    assert!(press(&mut keyboard, &mut ui, NamedKey::Tab, none, false));
    assert_eq!(ui.focused(), Some(open));
    for key in [NamedKey::Enter, NamedKey::Space] {
        assert!(press(&mut keyboard, &mut ui, key, none, false));
        assert!(!press(&mut keyboard, &mut ui, key, none, true));
    }
    assert_eq!(hits.get(), 2);
    assert!(press(&mut keyboard, &mut ui, NamedKey::Tab, none, false));
    assert_eq!(ui.focused(), Some(after));
    assert!(press(
        &mut keyboard,
        &mut ui,
        NamedKey::Tab,
        ModifiersState::SHIFT,
        false
    ));
    assert_eq!(ui.focused(), Some(open));
    Ok(())
}

#[test]
fn tree_view_keyboard_navigates_pending_and_selected_rows_independently() -> anyhow::Result<()> {
    use std::cell::RefCell;

    use crate::runtime::{Reactive, TreeEntry, TreeView, TreeViewEvent, ViewHost};

    let graph = Reactive::default();
    let model = TreeView::new(
        &graph,
        vec![
            TreeEntry::new("folder", "Folder", 0).with_lazy_children(),
            TreeEntry::new("peer", "Peer", 0),
        ],
        true,
    )?;
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut host = ViewHost::new(graph, {
        let (model, events) = (model.clone(), Rc::clone(&events));
        move || {
            let (model, events) = (model.clone(), Rc::clone(&events));
            Element::column([
                Element::button("Before", || {}),
                Element::component(move |_| {
                    let events = Rc::clone(&events);
                    Ok(model
                        .view("Files", 24.0, move |event| events.borrow_mut().push(event))?
                        .height(96.0))
                }),
                Element::button("After", || {}),
            ])
        }
    });
    let size = PhysicalSize::new(240, 240);
    let mut scene = Scene::default();
    let mut keyboard = Keyboard::new(Keymap::default());
    let mut key = |named, mods, repeat, changed, label| -> anyhow::Result<()> {
        host.sync(&mut scene, size, 1.0)?;
        let ui = host.ui_mut().context("tree")?;
        assert_eq!(
            keyboard.press(ui, named_stroke(named, mods, repeat), Instant::now()),
            changed,
            "{named:?}"
        );
        let focused = ui.focused().context("focused tree item")?;
        assert_eq!(ui.label(focused), Some(label), "{named:?}");
        assert!(ui.visible_bounds(focused).is_some());
        Ok(())
    };
    let none = ModifiersState::empty();
    key(NamedKey::Tab, none, false, true, "Before")?;
    key(NamedKey::Tab, none, false, true, "Files")?;
    key(NamedKey::ArrowDown, none, false, true, "Folder")?;
    key(NamedKey::Space, none, false, true, "Folder")?;
    key(NamedKey::Space, none, true, false, "Folder")?;
    assert!(model.is_selected("folder"));
    assert!(!model.is_expanded("folder"));
    key(NamedKey::Enter, none, false, true, "Folder")?;
    assert_eq!(
        events.borrow_mut().pop(),
        Some(TreeViewEvent::Activate("folder".into()))
    );
    key(NamedKey::ArrowRight, none, false, true, "Folder")?;
    key(NamedKey::ArrowRight, none, false, false, "Folder")?;
    let Some(TreeViewEvent::Load {
        key: folder,
        request,
    }) = events.borrow_mut().pop()
    else {
        anyhow::bail!("expected one lazy request");
    };
    assert_eq!(folder.as_ref(), "folder");
    assert!(events.borrow().is_empty());
    assert!(model.complete_load(
        "folder",
        request,
        Some(vec![TreeEntry::new("leaf", "Leaf", 0)])
    )?);
    key(NamedKey::ArrowRight, none, false, true, "Leaf")?;
    key(NamedKey::Space, none, false, true, "Leaf")?;
    assert!(model.is_selected("folder") && model.is_selected("leaf"));
    key(NamedKey::End, none, false, true, "Peer")?;
    key(NamedKey::ArrowUp, none, false, true, "Leaf")?;
    key(NamedKey::ArrowLeft, none, false, true, "Folder")?;
    key(NamedKey::ArrowLeft, none, false, true, "Folder")?;
    assert!(!model.is_expanded("folder") && model.is_selected("leaf"));
    key(NamedKey::Tab, none, false, true, "After")?;
    key(NamedKey::Tab, ModifiersState::SHIFT, false, true, "Files")?;
    key(NamedKey::Home, none, false, true, "Folder")?;
    key(NamedKey::Tab, ModifiersState::SHIFT, false, true, "Before")?;
    Ok(())
}
