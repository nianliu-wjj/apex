use std::collections::BTreeMap;

use thiserror::Error;

use crate::{Key, ModifiersState, Ui};

/// Stable application command identity, separate from its localized label and bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActionId(pub &'static str);

/// Presentation metadata shared by shortcuts, menus and command palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionInfo {
    /// Stable action identity.
    pub id: ActionId,
    /// User-facing command title.
    pub title: &'static str,
    /// User-facing explanation of the command.
    pub description: &'static str,
    /// Group name for menus and command lists.
    pub category: &'static str,
}

/// A logical key and its exact modifiers. ASCII letters are case-insensitive;
/// Shift remains an independent modifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChord {
    key: Key,
    modifiers: ModifiersState,
}

impl KeyChord {
    /// Constructs a chord on the current keyboard layout.
    #[must_use]
    pub fn new(key: Key, modifiers: ModifiersState) -> Self {
        let key = match key {
            Key::Character(ref text) if text.bytes().any(|byte| byte.is_ascii_uppercase()) => {
                Key::Character(text.to_ascii_lowercase().into())
            }
            key => key,
        };
        Self { key, modifiers }
    }

    /// Logical key after ASCII normalization.
    #[must_use]
    pub const fn key(&self) -> &Key {
        &self.key
    }

    /// Exact held modifiers for this chord.
    #[must_use]
    pub const fn modifiers(&self) -> ModifiersState {
        self.modifiers
    }
}

/// Focus context in which a binding may run, including inside a modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyContext {
    /// Matches any focus state in the window.
    Window,
    /// Matches focused, enabled text inputs.
    TextInput,
    /// Matches all other focus states, including no focused control.
    Content,
    /// Matches a subtree whose modal focus trap is active.
    Modal,
}

impl KeyContext {
    fn matches(self, ui: &Ui) -> bool {
        match self {
            Self::Window => true,
            Self::TextInput => ui.accepts_text(),
            Self::Content => !ui.accepts_text(),
            Self::Modal => ui.focus_trap().is_some(),
        }
    }

    fn overlaps(self, other: Self) -> bool {
        !matches!(
            (self, other),
            (Self::TextInput, Self::Content) | (Self::Content, Self::TextInput)
        )
    }
}

/// Invalid command or binding declaration. Rejected entries leave the keymap unchanged.
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeymapError {
    /// Two commands use the same action ID.
    #[error("action {0:?} already exists")]
    DuplicateAction(ActionId),
    /// The binding refers to an unregistered action ID.
    #[error("action {0:?} is not registered")]
    UnknownAction(ActionId),
    /// A binding contains no chords.
    #[error("a binding must have at least one chord")]
    EmptySequence,
    /// Two bindings are equal or one is a prefix of the other in overlapping contexts.
    #[error("binding for {action:?} conflicts with {existing:?}")]
    Conflict {
        /// New binding's action.
        action: ActionId,
        /// Previously registered binding's action.
        existing: ActionId,
    },
}

type Callback = Box<dyn Fn(&mut Ui)>;

struct Binding {
    keys: Vec<KeyChord>,
    context: KeyContext,
    action: ActionId,
}

/// Window command registry and validated shortcut declarations.
///
/// ```
/// use apex_runtime::{ActionId, ActionInfo, Key, KeyChord, KeyContext, Keymap, ModifiersState};
/// let mut keymap = Keymap::default();
/// let id = ActionId("notes.clear");
/// keymap.register(ActionInfo { id, title: "Clear", description: "Clear the draft", category: "Notes" }, |_| {})?;
/// let chord = KeyChord::new(Key::Character("k".into()), ModifiersState::CONTROL);
/// keymap.bind(KeyContext::Window, [chord], id)?;
/// assert_eq!(keymap.actions().next().map(|action| action.id), Some(id));
/// # Ok::<(), apex_runtime::KeymapError>(())
/// ```
#[derive(Default)]
pub struct Keymap {
    actions: BTreeMap<ActionId, (ActionInfo, Callback)>,
    bindings: Vec<Binding>,
}

impl Keymap {
    /// Adds a named command which can also be invoked without a keyboard binding.
    /// # Errors
    /// Returns [`KeymapError::DuplicateAction`] if the identity is already registered.
    pub fn register(
        &mut self,
        info: ActionInfo,
        run: impl Fn(&mut Ui) + 'static,
    ) -> Result<(), KeymapError> {
        use std::collections::btree_map::Entry;
        let Entry::Vacant(entry) = self.actions.entry(info.id) else {
            return Err(KeymapError::DuplicateAction(info.id));
        };
        entry.insert((info, Box::new(run)));
        Ok(())
    }

    /// Adds a binding. Sequences can share a prefix but it cannot itself be bound in
    /// an overlapping context. A pending sequence times out after 750 ms per chord.
    /// # Errors
    /// Returns an error for empty sequences, unknown actions or ambiguous bindings.
    pub fn bind(
        &mut self,
        context: KeyContext,
        keys: impl IntoIterator<Item = KeyChord>,
        action: ActionId,
    ) -> Result<(), KeymapError> {
        let keys: Vec<_> = keys.into_iter().collect();
        if keys.is_empty() {
            return Err(KeymapError::EmptySequence);
        }
        if !self.actions.contains_key(&action) {
            return Err(KeymapError::UnknownAction(action));
        }
        if let Some(existing) = self.bindings.iter().find(|binding| {
            context.overlaps(binding.context)
                && (keys.starts_with(&binding.keys) || binding.keys.starts_with(&keys))
        }) {
            return Err(KeymapError::Conflict {
                action,
                existing: existing.action,
            });
        }
        self.bindings.push(Binding {
            keys,
            context,
            action,
        });
        Ok(())
    }

    /// Enumerates commands in stable action-ID order.
    pub fn actions(&self) -> impl Iterator<Item = &ActionInfo> {
        self.actions.values().map(|(info, _)| info)
    }

    /// Invokes a registered command independently of its keyboard bindings.
    /// Commands can apply their own enabling rules; no command runs during IME composition.
    pub fn invoke(&self, action: ActionId, ui: &mut Ui) -> bool {
        if ui.is_composing() {
            return false;
        }
        if let Some((_, run)) = self.actions.get(&action) {
            run(ui);
            true
        } else {
            false
        }
    }

    pub(crate) fn resolve<'a>(
        &self,
        len: usize,
        keys: impl Iterator<Item = &'a KeyChord> + Clone,
        ui: &Ui,
    ) -> Resolution {
        let mut result = Resolution::Unbound;
        for binding in &self.bindings {
            if binding.keys.len() >= len
                && binding.context.matches(ui)
                && binding.keys.iter().zip(keys.clone()).all(|(a, b)| a == b)
            {
                if binding.keys.len() == len {
                    return Resolution::Run(binding.action);
                }
                result = Resolution::Pending;
            }
        }
        result
    }
}

pub(crate) enum Resolution {
    Unbound,
    Pending,
    Run(ActionId),
}
