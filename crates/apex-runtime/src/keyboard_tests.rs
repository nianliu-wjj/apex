use std::cell::Cell;
use std::rc::Rc;

use anyhow::Context as _;
use apex_text::TextSystem;

use crate::{ActionId, ActionInfo, Element, KeyContext, KeymapError, PhysicalSize, Scene};

use super::*;

const EDIT: ActionId = ActionId("test.edit");
const CONTENT: ActionId = ActionId("test.content");

fn action(id: ActionId) -> ActionInfo {
    ActionInfo {
        id,
        title: "Run",
        description: "Tests resolution",
        category: "Test",
    }
}

fn char_stroke(text: &str) -> Stroke {
    Stroke {
        chord: KeyChord::new(Key::Character(text.into()), ModifiersState::empty()),
        text: Some(text.to_owned()),
        repeat: false,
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
    ui.sync(
        &mut scene,
        PhysicalSize {
            width: 200,
            height: 100,
        },
        1.0,
    )?;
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
    let missing = ActionId("missing");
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
        map.actions().map(|a| a.id).collect::<Vec<_>>(),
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
    use crate::accesskit::{Action, ActionRequest, Role, TreeId};

    let size = PhysicalSize {
        width: 270,
        height: 225,
    };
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
    let mut access = crate::Accessibility::default();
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
    assert!(ui.focus_at(Some(crate::Point { x: 4.0, y: 22.0 }), false)?);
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
    use crate::{Reactive, TreeEntry, ViewHost, VirtualTree};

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
    let size = PhysicalSize {
        width: 200,
        height: 100,
    };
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
    Ok(())
}
