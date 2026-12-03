use apex_platform::{Ime, KeyEvent, ModifiersState, SystemClipboard};

use crate::clipboard::ClipboardEdit;

use crate::{
    ElementState, Event, Key, MouseButton, NamedKey, NodeId, Point, PointerInput, Rect,
    ScrollDelta, TextCommand, Ui, UiError, Window,
};

#[derive(Default)]
pub(crate) struct NativeInput {
    pointer: Option<Point>,
    modifiers: ModifiersState,
    clipboard: Option<SystemClipboard>,
    ime_target: Option<NodeId>,
    ime_area: Option<Rect>,
}

impl NativeInput {
    pub(crate) fn handle(&mut self, ui: &mut Ui, event: Event) -> Result<bool, UiError> {
        match event {
            Event::PointerMoved(position) => {
                self.pointer = Some(position);
                return ui.pointer_input(PointerInput::Move, self.pointer);
            }
            Event::PointerLeft => {
                self.pointer = None;
                return ui.pointer_input(PointerInput::Move, None);
            }
            Event::Modifiers(state) => self.modifiers = state,
            Event::Focused(false) => {
                self.pointer = None;
                self.modifiers = ModifiersState::empty();
                return Ok(ui.pointer_input(PointerInput::Cancel, None)? | ui.window_focus(false));
            }
            Event::Focused(true) => return Ok(ui.window_focus(true)),
            Event::Scroll(delta) => {
                let dy = match delta {
                    ScrollDelta::Lines(lines) => -lines.y * 36.0,
                    ScrollDelta::Pixels(pixels) => -pixels.y,
                };
                return ui.pointer_input(PointerInput::Scroll(dy as f32), self.pointer);
            }
            // shortcut: route primary mouse gestures first; extend when touch and other buttons share capture.
            Event::PointerButton(MouseButton::Left, state) => {
                let input = if state == ElementState::Pressed {
                    PointerInput::Down {
                        extend: self.modifiers.shift_key(),
                    }
                } else {
                    PointerInput::Up
                };
                return ui.pointer_input(input, self.pointer);
            }
            Event::Keyboard(event) => return Ok(self.keyboard(ui, &event)),
            Event::Ime(ime) if ui.accepts_text() => {
                let command = match &ime {
                    Ime::Enabled => return Ok(false),
                    Ime::Disabled => TextCommand::CancelComposition,
                    Ime::Preedit(text, cursor) => TextCommand::Preedit {
                        text,
                        cursor: *cursor,
                    },
                    Ime::Commit(text) => TextCommand::Commit(text),
                };
                return Ok(ui.edit_text(command));
            }
            _ => return Ok(false),
        }
        Ok(false)
    }

    pub(crate) fn refresh_ime(&mut self, ui: &Ui, window: &Window) {
        let target = ui.focused().filter(|_| ui.accepts_text());
        let area = ui.ime_area();
        if self.ime_target != target {
            if self.ime_target.is_some() {
                window.set_ime_allowed(false);
            }
            if target.is_some() {
                window.set_ime_allowed(true);
            }
            self.ime_target = target;
            self.ime_area = None;
        }
        if self.ime_area != area {
            if let Some(area) = area {
                window.set_ime_cursor_area(area);
            }
            self.ime_area = area;
        }
    }

    fn keyboard(&mut self, ui: &mut Ui, event: &KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return false;
        }
        let key = &event.logical_key;
        let shift = self.modifiers.shift_key();
        if ui.is_composing() {
            return *key == Key::Named(NamedKey::Escape)
                && ui.edit_text(TextCommand::CancelComposition);
        }
        if *key == Key::Named(NamedKey::Tab) {
            return ui.focus_next(shift);
        }
        if !ui.accepts_text() {
            return !event.repeat
                && matches!(key, Key::Named(NamedKey::Enter | NamedKey::Space))
                && ui.focused().is_some_and(|id| ui.activate(id));
        }
        let shortcut = if cfg!(target_os = "macos") {
            self.modifiers.super_key()
        } else {
            self.modifiers.control_key()
        };
        if shortcut
            && !shift
            && !self.modifiers.alt_key()
            && let Key::Character(character) = key
            && let Some(edit) = ClipboardEdit::from_key(character)
        {
            if event.repeat || !edit.can_apply(ui) {
                return false;
            }
            return match self.clipboard_edit(ui, edit) {
                Ok(changed) => changed,
                Err(error) => {
                    tracing::debug!(%error, "System clipboard operation did not complete");
                    false
                }
            };
        }
        let command = match key {
            Key::Named(NamedKey::Backspace) => TextCommand::Backspace,
            Key::Named(NamedKey::Delete) => TextCommand::Delete,
            Key::Named(NamedKey::ArrowLeft) => TextCommand::Previous(shift),
            Key::Named(NamedKey::ArrowRight) => TextCommand::Next(shift),
            Key::Named(NamedKey::Home) => TextCommand::Start(shift),
            Key::Named(NamedKey::End) => TextCommand::End(shift),
            Key::Character(character)
                if shortcut && !self.modifiers.alt_key() && character.eq_ignore_ascii_case("a") =>
            {
                TextCommand::SelectAll
            }
            Key::Character(character)
                if shortcut && !self.modifiers.alt_key() && character.eq_ignore_ascii_case("z") =>
            {
                if shift {
                    TextCommand::Redo
                } else {
                    TextCommand::Undo
                }
            }
            Key::Character(character)
                if !cfg!(target_os = "macos")
                    && shortcut
                    && !shift
                    && !self.modifiers.alt_key()
                    && character.eq_ignore_ascii_case("y") =>
            {
                TextCommand::Redo
            }
            // Winit's text excludes ASCII control chords; retain printable AltGr input.
            _ => {
                let Some(text) = event.text.as_deref() else {
                    return false;
                };
                if self.modifiers.super_key()
                    || (self.modifiers.control_key() && !self.modifiers.alt_key())
                {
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
    ) -> Result<bool, crate::ClipboardError> {
        if self.clipboard.is_none() {
            self.clipboard = Some(SystemClipboard::new()?);
        }
        self.clipboard
            .as_mut()
            .map_or(Ok(false), |clipboard| edit.apply(ui, clipboard))
    }
}
