use std::time::{Duration, Instant};

use apex::platform::{KeyEvent, SystemClipboard};

use crate::runtime::clipboard::ClipboardEdit;
use crate::runtime::keymap::Resolution;
use crate::runtime::{
    Key, KeyChord, Keymap, ModifiersState, NamedKey, NodeId, Role, ScrollStep, TextCommand,
    TreeStep, Ui,
};

const WAIT: Duration = Duration::from_millis(750);

pub(crate) struct Stroke {
    chord: KeyChord,
    text: Option<String>,
    repeat: bool,
}

impl Stroke {
    pub(crate) fn new(event: KeyEvent, modifiers: ModifiersState) -> Self {
        let key = layout_independent_key(&event, modifiers);
        Self {
            chord: KeyChord::new(key, modifiers),
            text: event.text.map(|text| text.to_string()),
            repeat: event.repeat,
        }
    }
}

/// 在非拉丁键盘布局（如西里尔/希腊/CJK）下按下快捷键修饰键时，基于 `physical_key`
/// 将字母物理键位回退为对应拉丁字符，确保 `Ctrl+C` / `Cmd+S` 等全局快捷键不失效（`cpui.platform.shortcut-layout`）。
pub(crate) fn layout_independent_key(event: &KeyEvent, modifiers: ModifiersState) -> Key {
    let has_shortcut_mod = modifiers.control_key() || modifiers.super_key() || modifiers.alt_key();
    let is_ascii_letter = matches!(
        &event.logical_key,
        Key::Character(ch) if ch.len() == 1 && ch.as_bytes()[0].is_ascii_alphabetic()
    );
    if !has_shortcut_mod || is_ascii_letter {
        return event.logical_key.clone();
    }
    use apex::platform::{KeyCode, PhysicalKey};
    let latin = match event.physical_key {
        PhysicalKey::Code(KeyCode::KeyA) => Some("a"),
        PhysicalKey::Code(KeyCode::KeyB) => Some("b"),
        PhysicalKey::Code(KeyCode::KeyC) => Some("c"),
        PhysicalKey::Code(KeyCode::KeyD) => Some("d"),
        PhysicalKey::Code(KeyCode::KeyE) => Some("e"),
        PhysicalKey::Code(KeyCode::KeyF) => Some("f"),
        PhysicalKey::Code(KeyCode::KeyG) => Some("g"),
        PhysicalKey::Code(KeyCode::KeyH) => Some("h"),
        PhysicalKey::Code(KeyCode::KeyI) => Some("i"),
        PhysicalKey::Code(KeyCode::KeyJ) => Some("j"),
        PhysicalKey::Code(KeyCode::KeyK) => Some("k"),
        PhysicalKey::Code(KeyCode::KeyL) => Some("l"),
        PhysicalKey::Code(KeyCode::KeyM) => Some("m"),
        PhysicalKey::Code(KeyCode::KeyN) => Some("n"),
        PhysicalKey::Code(KeyCode::KeyO) => Some("o"),
        PhysicalKey::Code(KeyCode::KeyP) => Some("p"),
        PhysicalKey::Code(KeyCode::KeyQ) => Some("q"),
        PhysicalKey::Code(KeyCode::KeyR) => Some("r"),
        PhysicalKey::Code(KeyCode::KeyS) => Some("s"),
        PhysicalKey::Code(KeyCode::KeyT) => Some("t"),
        PhysicalKey::Code(KeyCode::KeyU) => Some("u"),
        PhysicalKey::Code(KeyCode::KeyV) => Some("v"),
        PhysicalKey::Code(KeyCode::KeyW) => Some("w"),
        PhysicalKey::Code(KeyCode::KeyX) => Some("x"),
        PhysicalKey::Code(KeyCode::KeyY) => Some("y"),
        PhysicalKey::Code(KeyCode::KeyZ) => Some("z"),
        _ => None,
    };
    latin.map_or_else(|| event.logical_key.clone(), |ch| Key::Character(ch.into()))
}

#[derive(PartialEq, Eq)]
struct Origin {
    focused: Option<NodeId>,
    modal: Option<NodeId>,
    editing: bool,
}

impl Origin {
    fn of(ui: &Ui) -> Self {
        Self {
            focused: ui.focused(),
            modal: ui.focus_trap(),
            editing: ui.accepts_text(),
        }
    }
}

struct Pending {
    origin: Origin,
    strokes: Vec<Stroke>,
    deadline: Instant,
}

pub(crate) struct Keyboard {
    keymap: Keymap,
    pending: Option<Pending>,
    clipboard: Option<SystemClipboard>,
}

impl Keyboard {
    pub(crate) fn new(keymap: Keymap) -> Self {
        Self {
            keymap,
            pending: None,
            clipboard: None,
        }
    }

    pub(crate) fn cancel(&mut self) {
        self.pending = None;
    }

    pub(crate) fn deadline(&mut self, ui: &Ui) -> Option<Instant> {
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| ui.is_composing() || pending.origin != Origin::of(ui))
        {
            self.cancel();
        }
        self.pending.as_ref().map(|pending| pending.deadline)
    }

    pub(crate) fn timeout(&mut self, ui: &mut Ui, now: Instant) -> bool {
        self.deadline(ui).is_some_and(|deadline| now >= deadline) && self.flush(ui)
    }

    pub(crate) fn flush(&mut self, ui: &mut Ui) -> bool {
        if self.deadline(ui).is_none() {
            return false;
        }
        let Some(pending) = self.pending.take() else {
            return false;
        };
        let mut changed = false;
        for stroke in pending.strokes {
            if pending.origin != Origin::of(ui) {
                break;
            }
            changed |= self.fallback(ui, &stroke, false);
        }
        changed
    }

    pub(crate) fn press(&mut self, ui: &mut Ui, stroke: Stroke, now: Instant) -> bool {
        let mut changed = self.timeout(ui, now);
        if ui.is_composing() {
            return changed | self.fallback(ui, &stroke, true);
        }
        let key = stroke.chord.key();
        if matches!(
            key,
            Key::Named(
                NamedKey::Shift
                    | NamedKey::Control
                    | NamedKey::Alt
                    | NamedKey::AltGraph
                    | NamedKey::Super
                    | NamedKey::Meta
                    | NamedKey::Hyper
            )
        ) {
            return changed;
        }
        let mods = stroke.chord.modifiers();
        if (mods - ModifiersState::SHIFT).is_empty() {
            changed |= ui.reveal_focus();
        }
        if ui.modal_active() {
            match key {
                Key::Named(NamedKey::Escape | NamedKey::Enter | NamedKey::Space)
                    if mods.is_empty()
                        && (*key == Key::Named(NamedKey::Escape)
                            || !ui
                                .focused()
                                .is_some_and(|id| ui.uses_browser_button_keys(id))) =>
                {
                    self.cancel();
                    return changed | (!stroke.repeat && ui.dismiss_modal());
                }
                Key::Named(NamedKey::Tab) if mods.is_empty() || mods == ModifiersState::SHIFT => {
                    self.cancel();
                    return changed | ui.focus_next(mods.shift_key());
                }
                _ => {}
            }
        }
        if *key == Key::Named(NamedKey::Escape) && self.pending.is_some() {
            self.cancel();
            return changed;
        }
        // A dead key or printable AltGr text must not start an application command.
        if matches!(key, Key::Dead(_))
            || (ui.accepts_text()
                && mods.control_key()
                && mods.alt_key()
                && stroke
                    .text
                    .as_deref()
                    .is_some_and(|text| text.chars().any(|ch| !ch.is_control())))
        {
            return changed | self.flush(ui) | self.fallback(ui, &stroke, true);
        }
        if let Some(pending) = &mut self.pending {
            if stroke.repeat {
                return changed;
            }
            let chords = pending
                .strokes
                .iter()
                .map(|stroke| &stroke.chord)
                .chain([&stroke.chord]);
            match self.keymap.resolve(pending.strokes.len() + 1, chords, ui) {
                Resolution::Pending => {
                    pending.strokes.push(stroke);
                    pending.deadline = now + WAIT;
                    return changed;
                }
                Resolution::Run(id) => {
                    self.cancel();
                    return changed | self.keymap.invoke(id, ui);
                }
                Resolution::Unbound => changed |= self.flush(ui),
            }
        }
        match self.keymap.resolve(1, std::iter::once(&stroke.chord), ui) {
            Resolution::Pending if !stroke.repeat => {
                self.pending = Some(Pending {
                    origin: Origin::of(ui),
                    strokes: vec![stroke],
                    deadline: now + WAIT,
                });
                changed
            }
            Resolution::Run(id) if !stroke.repeat => changed | self.keymap.invoke(id, ui),
            Resolution::Pending | Resolution::Run(_) => changed,
            Resolution::Unbound => changed | self.fallback(ui, &stroke, true),
        }
    }

    fn fallback(&mut self, ui: &mut Ui, stroke: &Stroke, live: bool) -> bool {
        let key = stroke.chord.key();
        let modifiers = stroke.chord.modifiers();
        let shift = modifiers.shift_key();
        if ui.is_composing() {
            return *key == Key::Named(NamedKey::Escape)
                && ui.edit_text(TextCommand::CancelComposition);
        }
        let editor = ui.focused().and_then(|id| ui.code_editor_read_only(id));
        if *key == Key::Named(NamedKey::Tab) {
            if editor == Some(false) && (modifiers - ModifiersState::SHIFT).is_empty() {
                return ui.edit_text(TextCommand::Indent(shift));
            }
            return ui.focus_next(shift);
        }
        if !ui.accepts_text() && editor.is_none() {
            let Some(id) = ui.focused() else {
                return false;
            };
            if ui.uses_browser_button_keys(id) {
                match key {
                    Key::Named(NamedKey::Enter) => return ui.activate_from_keyboard(id),
                    // A replayed chord may already have been released by the user.
                    Key::Named(NamedKey::Space) => {
                        return live && !stroke.repeat && ui.hold_browser_button_space(id);
                    }
                    _ => {}
                }
            }
            if modifiers.is_empty() {
                if ui.tree_viewport(id).is_some() {
                    let tree = match key {
                        Key::Named(NamedKey::ArrowUp) => Some(TreeStep::Previous),
                        Key::Named(NamedKey::ArrowDown) => Some(TreeStep::Next),
                        Key::Named(NamedKey::ArrowLeft) => Some(TreeStep::Parent),
                        Key::Named(NamedKey::ArrowRight) => Some(TreeStep::Child),
                        Key::Named(NamedKey::Home) => Some(TreeStep::First),
                        Key::Named(NamedKey::End) => Some(TreeStep::Last),
                        _ => None,
                    };
                    if let Some(step) = tree {
                        return ui.tree_step(step);
                    }
                    if !stroke.repeat
                        && *key == Key::Named(NamedKey::Space)
                        && let Some(changed) = ui.toggle_tree_item_selection(id)
                    {
                        return changed;
                    }
                }
                let step = match key {
                    Key::Named(NamedKey::ArrowLeft) => Some(ScrollStep::Left),
                    Key::Named(NamedKey::ArrowRight) => Some(ScrollStep::Right),
                    Key::Named(NamedKey::ArrowUp) => Some(ScrollStep::Up),
                    Key::Named(NamedKey::ArrowDown) => Some(ScrollStep::Down),
                    Key::Named(NamedKey::PageUp) => Some(ScrollStep::PageUp),
                    Key::Named(NamedKey::PageDown) => Some(ScrollStep::PageDown),
                    Key::Named(NamedKey::Home) => Some(ScrollStep::Start),
                    Key::Named(NamedKey::End) => Some(ScrollStep::End),
                    _ => None,
                };
                if let Some(step) = step {
                    return ui.scroll_step(id, step);
                }
            }
            return !stroke.repeat
                && matches!(key, Key::Named(NamedKey::Enter | NamedKey::Space))
                && ui.activate_from_keyboard(id);
        }
        let shortcut = if cfg!(target_os = "macos") {
            modifiers.super_key()
        } else {
            modifiers.control_key()
        };
        if shortcut
            && !shift
            && !modifiers.alt_key()
            && let Key::Character(character) = key
            && let Some(edit) = ClipboardEdit::from_key(character)
        {
            if stroke.repeat || !edit.can_apply(ui) {
                return false;
            }
            return match self.clipboard_edit(ui, edit) {
                Ok(changed) => changed,
                Err(error) => {
                    #[cfg(feature = "logging")]
                    apex::log::debug!(
                        target: "apex.input",
                        error = %error,
                        "System clipboard operation did not complete"
                    );
                    #[cfg(not(feature = "logging"))]
                    let _ = error;
                    false
                }
            };
        }
        let spin = modifiers.is_empty()
            && ui.focused().and_then(|id| ui.role(id)) == Some(Role::SpinButton);
        let command = match key {
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp) if editor.is_some() => {
                TextCommand::MoveLines {
                    lines: if *key == Key::Named(NamedKey::ArrowUp) {
                        -1
                    } else {
                        1
                    },
                    extend: shift,
                }
            }
            Key::Named(NamedKey::PageUp | NamedKey::PageDown) if editor.is_some() => {
                TextCommand::MovePage {
                    backward: *key == Key::Named(NamedKey::PageUp),
                    extend: shift,
                }
            }
            Key::Named(NamedKey::Enter)
                if modifiers.is_empty() && (editor.is_some() || !stroke.repeat) =>
            {
                TextCommand::Submit
            }
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp) if spin => TextCommand::SpinStep {
                backward: *key == Key::Named(NamedKey::ArrowDown),
            },
            Key::Named(NamedKey::Home | NamedKey::End) if spin => TextCommand::SpinBoundary {
                end: *key == Key::Named(NamedKey::End),
            },
            Key::Named(NamedKey::Escape) if spin && !stroke.repeat => TextCommand::SpinCancel,
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp) if modifiers.is_empty() => {
                TextCommand::SearchStep {
                    backward: *key == Key::Named(NamedKey::ArrowUp),
                }
            }
            Key::Named(NamedKey::Escape) if modifiers.is_empty() && !stroke.repeat => {
                TextCommand::SearchClear
            }
            Key::Named(NamedKey::Backspace) => TextCommand::Backspace,
            Key::Named(NamedKey::Delete) => TextCommand::Delete,
            Key::Named(NamedKey::ArrowLeft) => TextCommand::Previous(shift),
            Key::Named(NamedKey::ArrowRight) => TextCommand::Next(shift),
            Key::Named(NamedKey::Home) => TextCommand::Start(shift),
            Key::Named(NamedKey::End) => TextCommand::End(shift),
            Key::Character(character)
                if shortcut && !modifiers.alt_key() && character.eq_ignore_ascii_case("a") =>
            {
                TextCommand::SelectAll
            }
            Key::Character(character)
                if shortcut && !modifiers.alt_key() && character.eq_ignore_ascii_case("z") =>
            {
                if shift {
                    TextCommand::Redo
                } else {
                    TextCommand::Undo
                }
            }
            Key::Character(character)
                if (!cfg!(target_os = "macos") || editor.is_some())
                    && shortcut
                    && !shift
                    && !modifiers.alt_key()
                    && character.eq_ignore_ascii_case("y") =>
            {
                TextCommand::Redo
            }
            // Winit's text excludes ASCII control chords; retain printable AltGr input.
            _ => {
                let Some(text) = stroke.text.as_deref() else {
                    return false;
                };
                if modifiers.super_key() || (modifiers.control_key() && !modifiers.alt_key()) {
                    return false;
                }
                TextCommand::Insert(text)
            }
        };
        ui.edit_text(command)
    }

    fn clipboard_edit(
        &mut self,
        ui: &mut Ui,
        edit: ClipboardEdit,
    ) -> Result<bool, crate::runtime::ClipboardError> {
        if self.clipboard.is_none() {
            self.clipboard = Some(SystemClipboard::new()?);
        }
        self.clipboard
            .as_mut()
            .map_or(Ok(false), |clipboard| edit.apply(ui, clipboard))
    }
}

/// 窗口级持键状态表与显式按键释放追踪器（对齐 `docs/COVERAGE-LEDGERS.md` §8 `VIVA-28`）。
///
/// 准确记录当前所有处于按下状态的规范化按键，并在窗口失焦时一次性释放全部持键防止卡键。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HeldKeyTracker {
    held: std::collections::BTreeSet<String>,
}

impl HeldKeyTracker {
    /// 记录一次按键按下；若此前未按下返回 `true`。
    pub fn press(&mut self, key: impl Into<String>) -> bool {
        self.held.insert(key.into())
    }

    /// 记录一次显式按键释放；若此前确实处于按住状态返回 `true`。
    pub fn release(&mut self, key: &str) -> bool {
        self.held.remove(key)
    }

    /// 查询指定按键当前是否被按住。
    #[must_use]
    pub fn is_held(&self, key: &str) -> bool {
        self.held.contains(key)
    }

    /// 当前所有被按住的键列表。
    #[must_use]
    pub fn held_keys(&self) -> Vec<String> {
        self.held.iter().cloned().collect()
    }

    /// 窗口失焦时清空全部持键并返回应当合成 `KeyUp` 释放事件的按键列表。
    pub fn release_all_on_blur(&mut self) -> Vec<String> {
        std::mem::take(&mut self.held).into_iter().collect()
    }
}

#[cfg(test)]
#[path = "keyboard_tests.rs"]
mod tests;
