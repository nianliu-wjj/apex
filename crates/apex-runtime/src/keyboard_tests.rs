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
