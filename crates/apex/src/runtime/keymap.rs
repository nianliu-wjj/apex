use std::collections::BTreeMap;
use std::fmt::Write as _;

use thiserror::Error;

use crate::runtime::{Key, ModifiersState, NamedKey, Ui};

/// Stable application command identity, separate from its localized label and bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActionId(&'static str);

impl ActionId {
    /// Creates an [`ActionId`] from a static command identifier string.
    #[must_use]
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    /// Returns the underlying static command identifier string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// Presentation metadata shared by shortcuts, menus and command palettes.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ActionInfo {
    id: ActionId,
    title: &'static str,
    description: &'static str,
    category: &'static str,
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

/// Focus context in which a binding may run, including inside a modal or custom predicate.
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
    /// Matches whenever the registered custom context predicate with this name returns `true`.
    Custom(&'static str),
}

impl KeyContext {
    fn overlaps(self, other: Self) -> bool {
        !matches!(
            (self, other),
            (Self::TextInput, Self::Content) | (Self::Content, Self::TextInput)
        )
    }

    fn format_config(self) -> String {
        match self {
            Self::Window => String::from("window"),
            Self::TextInput => String::from("text_input"),
            Self::Content => String::from("content"),
            Self::Modal => String::from("modal"),
            Self::Custom(name) => format!("custom:{name}"),
        }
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
    /// Keymap configuration text contained an invalid line, context, or key chord.
    #[error("invalid keymap configuration: {0}")]
    InvalidConfig(String),
}

type Callback = Box<dyn Fn(&mut Ui)>;
type Predicate = Box<dyn Fn(&Ui) -> bool>;

struct Binding {
    keys: Vec<KeyChord>,
    context: KeyContext,
    action: ActionId,
}

/// Window command registry and validated shortcut declarations.
///
/// ```
/// use apex::runtime::{ActionId, ActionInfo, Key, KeyChord, KeyContext, Keymap, ModifiersState};
/// let mut keymap = Keymap::default();
/// let id = ActionId::new("notes.clear");
/// keymap.register(ActionInfo::with_all(id, "Clear", "Clear the draft", "Notes"), |_| {})?;
/// let chord = KeyChord::new(Key::Character("k".into()), ModifiersState::CONTROL);
/// keymap.bind(KeyContext::Window, [chord], id)?;
/// assert_eq!(keymap.actions().next().map(|action| *action.id()), Some(id));
/// # Ok::<(), apex::runtime::KeymapError>(())
/// ```
#[derive(Default)]
pub struct Keymap {
    actions: BTreeMap<ActionId, (ActionInfo, Callback)>,
    predicates: BTreeMap<&'static str, Predicate>,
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

    /// Registers a named custom context predicate evaluated for [`KeyContext::Custom`] bindings.
    pub fn register_predicate(
        &mut self,
        name: &'static str,
        predicate: impl Fn(&Ui) -> bool + 'static,
    ) {
        self.predicates.insert(name, Box::new(predicate));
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

    /// Resolves an exact chord sequence against the current UI state and custom predicates.
    #[must_use]
    pub fn lookup(&self, keys: &[KeyChord], ui: &Ui) -> Option<ActionId> {
        match self.resolve(keys.len(), keys.iter(), ui) {
            Resolution::Run(action) => Some(action),
            Resolution::Unbound | Resolution::Pending => None,
        }
    }

    /// Serializes all current key bindings into a line-oriented configuration format:
    /// `<context> | <chord1> <chord2> = <action_id>`.
    #[must_use]
    pub fn save_config(&self) -> String {
        let mut out = String::new();
        for binding in &self.bindings {
            let chords: Vec<String> = binding.keys.iter().map(format_chord).collect();
            let _ = writeln!(
                out,
                "{} | {} = {}",
                binding.context.format_config(),
                chords.join(" "),
                binding.action.0
            );
        }
        out
    }

    /// Parses and registers key bindings from configuration text produced by [`Self::save_config`].
    ///
    /// Actions and custom context predicates must already be registered before loading.
    /// Returns the number of bindings successfully installed.
    ///
    /// # Errors
    /// Returns [`KeymapError`] if any line is malformed, references an unknown action/predicate,
    /// or introduces a binding conflict.
    pub fn load_config(&mut self, config: &str) -> Result<usize, KeymapError> {
        let mut parsed = Vec::new();
        for (line_idx, raw_line) in config.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (left, action_raw) = line.split_once('=').ok_or_else(|| {
                KeymapError::InvalidConfig(format!("line {}: missing '=' separator", line_idx + 1))
            })?;
            let (ctx_raw, chords_raw) = left.split_once('|').ok_or_else(|| {
                KeymapError::InvalidConfig(format!("line {}: missing '|' separator", line_idx + 1))
            })?;
            let context = self.parse_context(ctx_raw.trim(), line_idx + 1)?;
            let action_name = action_raw.trim();
            let action = self
                .actions
                .keys()
                .copied()
                .find(|id| id.0 == action_name)
                .ok_or_else(|| {
                    KeymapError::InvalidConfig(format!(
                        "line {}: unknown action '{action_name}'",
                        line_idx + 1
                    ))
                })?;
            let chords = chords_raw
                .split_whitespace()
                .map(|token| parse_chord(token, line_idx + 1))
                .collect::<Result<Vec<_>, _>>()?;
            parsed.push((context, chords, action));
        }
        let mut loaded = 0usize;
        for (context, chords, action) in parsed {
            self.bind(context, chords, action)?;
            loaded += 1;
        }
        Ok(loaded)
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

    fn context_matches(&self, context: KeyContext, ui: &Ui) -> bool {
        match context {
            KeyContext::Window => true,
            KeyContext::TextInput => ui.accepts_text(),
            KeyContext::Content => !ui.accepts_text(),
            KeyContext::Modal => ui.focus_trap().is_some(),
            KeyContext::Custom(name) => self
                .predicates
                .get(name)
                .is_some_and(|predicate| predicate(ui)),
        }
    }

    fn parse_context(&self, raw: &str, line: usize) -> Result<KeyContext, KeymapError> {
        match raw {
            "window" => Ok(KeyContext::Window),
            "text_input" => Ok(KeyContext::TextInput),
            "content" => Ok(KeyContext::Content),
            "modal" => Ok(KeyContext::Modal),
            other => {
                if let Some(custom_name) = other.strip_prefix("custom:")
                    && let Some(&registered) = self.predicates.keys().find(|&&k| k == custom_name)
                {
                    Ok(KeyContext::Custom(registered))
                } else {
                    Err(KeymapError::InvalidConfig(format!(
                        "line {line}: unknown context '{other}'"
                    )))
                }
            }
        }
    }

    pub(crate) fn resolve<'a>(
        &self,
        len: usize,
        keys: impl Iterator<Item = &'a KeyChord> + Clone,
        ui: &Ui,
    ) -> Resolution {
        if len == 0 {
            return Resolution::Unbound;
        }
        let mut result = Resolution::Unbound;
        for binding in &self.bindings {
            if binding.keys.len() >= len
                && self.context_matches(binding.context, ui)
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

fn format_chord(chord: &KeyChord) -> String {
    let mut parts = Vec::new();
    let m = chord.modifiers();
    if m.control_key() {
        parts.push(String::from("Ctrl"));
    }
    if m.alt_key() {
        parts.push(String::from("Alt"));
    }
    if m.shift_key() {
        parts.push(String::from("Shift"));
    }
    if m.super_key() {
        parts.push(String::from("Super"));
    }
    let key_part = match chord.key() {
        Key::Character(s) => s.to_string(),
        Key::Named(named) => format!("{named:?}"),
        Key::Unidentified(_) | Key::Dead(_) => String::from("Unknown"),
    };
    parts.push(key_part);
    parts.join("+")
}

fn parse_chord(token: &str, line: usize) -> Result<KeyChord, KeymapError> {
    let mut modifiers = ModifiersState::empty();
    let parts: Vec<&str> = token.split('+').collect();
    let Some((key_raw, mod_parts)) = parts.split_last() else {
        return Err(KeymapError::InvalidConfig(format!(
            "line {line}: empty key chord"
        )));
    };
    for &modifier in mod_parts {
        match modifier.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= ModifiersState::CONTROL,
            "alt" => modifiers |= ModifiersState::ALT,
            "shift" => modifiers |= ModifiersState::SHIFT,
            "super" | "cmd" | "meta" => modifiers |= ModifiersState::SUPER,
            other => {
                return Err(KeymapError::InvalidConfig(format!(
                    "line {line}: unknown modifier '{other}'"
                )));
            }
        }
    }
    let key = match key_raw.to_ascii_lowercase().as_str() {
        "enter" => Key::Named(NamedKey::Enter),
        "escape" | "esc" => Key::Named(NamedKey::Escape),
        "space" => Key::Named(NamedKey::Space),
        "tab" => Key::Named(NamedKey::Tab),
        "backspace" => Key::Named(NamedKey::Backspace),
        "delete" => Key::Named(NamedKey::Delete),
        "arrowup" | "up" => Key::Named(NamedKey::ArrowUp),
        "arrowdown" | "down" => Key::Named(NamedKey::ArrowDown),
        "arrowleft" | "left" => Key::Named(NamedKey::ArrowLeft),
        "arrowright" | "right" => Key::Named(NamedKey::ArrowRight),
        other if !other.is_empty() => Key::Character(other.into()),
        _ => {
            return Err(KeymapError::InvalidConfig(format!(
                "line {line}: empty key name in '{token}'"
            )));
        }
    };
    Ok(KeyChord::new(key, modifiers))
}

pub(crate) enum Resolution {
    Unbound,
    Pending,
    Run(ActionId),
}
