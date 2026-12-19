//! Key binding declarations, serialized configuration and context predicates.

use std::cell::Cell;
use std::rc::Rc;

use apex::runtime::{
    ActionId, ActionInfo, Element, Key, KeyChord, KeyContext, Keymap, KeymapError, ModifiersState,
    NamedKey, Scene, Ui,
};

const SAVE: ActionId = ActionId::new("save");
const OPEN: ActionId = ActionId::new("open");

fn keymap() -> Result<Keymap, KeymapError> {
    let mut map = Keymap::default();
    for id in [SAVE, OPEN] {
        map.register(
            ActionInfo::with_all(id, "Title", "Description", "File"),
            |_| {},
        )?;
    }
    Ok(map)
}

#[test]
fn declarations_reject_duplicates_unknown_actions_empty_sequences_and_prefix_conflicts()
-> Result<(), KeymapError> {
    let mut map = keymap()?;
    let chord = KeyChord::new(Key::Character("A".into()), ModifiersState::CONTROL);
    assert_eq!(chord.key(), &Key::Character("a".into()));
    assert_eq!(chord.modifiers(), ModifiersState::CONTROL);
    assert_eq!(
        map.register(ActionInfo::with_all(SAVE, "", "", ""), |_| {}),
        Err(KeymapError::DuplicateAction(SAVE))
    );
    assert_eq!(
        map.bind(KeyContext::Window, [], SAVE),
        Err(KeymapError::EmptySequence)
    );
    assert_eq!(
        map.bind(
            KeyContext::Window,
            [chord.clone()],
            ActionId::new("missing")
        ),
        Err(KeymapError::UnknownAction(ActionId::new("missing")))
    );
    map.bind(KeyContext::TextInput, [chord.clone()], SAVE)?;
    map.bind(KeyContext::Content, [chord.clone()], OPEN)?;
    assert!(matches!(
        map.bind(KeyContext::Window, [chord.clone(), chord], OPEN),
        Err(KeymapError::Conflict { .. })
    ));
    assert_eq!(
        map.actions()
            .map(|info| info.id().as_str())
            .collect::<Vec<_>>(),
        ["open", "save"]
    );
    Ok(())
}

#[test]
fn configuration_roundtrips_all_named_keys_modifiers_contexts_and_sequences()
-> Result<(), KeymapError> {
    let mut map = keymap()?;
    map.register_predicate("editing", |_| true);
    for (index, context) in [
        KeyContext::Window,
        KeyContext::TextInput,
        KeyContext::Content,
        KeyContext::Modal,
        KeyContext::Custom("editing"),
    ]
    .into_iter()
    .enumerate()
    {
        map.bind(
            context,
            [KeyChord::new(
                Key::Character(index.to_string().into()),
                ModifiersState::all(),
            )],
            SAVE,
        )?;
    }
    for named in [
        NamedKey::Enter,
        NamedKey::Escape,
        NamedKey::Space,
        NamedKey::Tab,
        NamedKey::Backspace,
        NamedKey::Delete,
        NamedKey::ArrowUp,
        NamedKey::ArrowDown,
        NamedKey::ArrowLeft,
        NamedKey::ArrowRight,
    ] {
        map.bind(
            KeyContext::Window,
            [KeyChord::new(Key::Named(named), ModifiersState::empty())],
            OPEN,
        )?;
    }
    map.bind(
        KeyContext::Window,
        [
            KeyChord::new(Key::Character("x".into()), ModifiersState::SUPER),
            KeyChord::new(Key::Character("y".into()), ModifiersState::ALT),
        ],
        SAVE,
    )?;
    let config = map.save_config();
    let mut restored = keymap()?;
    restored.register_predicate("editing", |_| true);
    assert_eq!(restored.load_config(&format!("# comment\n\n{config}"))?, 16);
    assert_eq!(restored.save_config(), config);
    Ok(())
}

#[test]
fn malformed_configuration_does_not_install_a_parsed_prefix() -> Result<(), KeymapError> {
    for bad in [
        "window | a",
        "window a = save",
        "wrong | a = save",
        "custom:missing | a = save",
        "window | a = missing",
        "window | Wrong+a = save",
        "window | Ctrl+ = save",
    ] {
        let mut map = keymap()?;
        assert!(
            map.load_config(&format!("window | z = open\n{bad}"))
                .is_err(),
            "{bad}"
        );
        assert!(map.save_config().is_empty());
    }
    assert_eq!(
        keymap()?.load_config("window | = save"),
        Err(KeymapError::EmptySequence)
    );
    let mut map = keymap()?;
    assert_eq!(
        map.load_config("window | control+cmd+meta+esc = save\n")?,
        1
    );
    assert!(map.save_config().contains("Ctrl+Super+Escape"));
    Ok(())
}

#[test]
fn custom_predicates_and_invoke_run_against_current_ui_state()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, apex::text::TextSystem::new())?;
    ui.set_view(&mut scene, Element::column([]))?;
    let enabled = Rc::new(Cell::new(false));
    let calls = Rc::new(Cell::new(0));
    let mut map = Keymap::default();
    map.register(ActionInfo::with_all(SAVE, "Save", "", ""), {
        let calls = Rc::clone(&calls);
        move |_| calls.set(calls.get() + 1)
    })?;
    map.register_predicate("editing", {
        let enabled = Rc::clone(&enabled);
        move |_| enabled.get()
    });
    let chord = KeyChord::new(Key::Character("s".into()), ModifiersState::CONTROL);
    map.bind(KeyContext::Custom("editing"), [chord.clone()], SAVE)?;
    assert_eq!(map.lookup(&[], &ui), None);
    assert_eq!(map.lookup(std::slice::from_ref(&chord), &ui), None);
    enabled.set(true);
    assert_eq!(map.lookup(&[chord], &ui), Some(SAVE));
    assert!(map.invoke(SAVE, &mut ui));
    assert!(!map.invoke(OPEN, &mut ui));
    assert_eq!(calls.get(), 1);
    Ok(())
}
