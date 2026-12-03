use apex_platform::{Ime, KeyEvent, ModifiersState};

use crate::{
    ElementState, Event, Key, MouseButton, NamedKey, NodeId, Point, Rect, ScrollDelta, TextCommand,
    Ui, UiError, Window,
};

#[derive(Default)]
pub(crate) struct NativeInput {
    pointer: Option<Point>,
    pressed: Option<NodeId>,
    modifiers: ModifiersState,
    ime_target: Option<NodeId>,
    ime_area: Option<Rect>,
}

impl NativeInput {
    pub(crate) fn handle(&mut self, ui: &mut Ui, event: Event) -> Result<bool, UiError> {
        match event {
            Event::PointerMoved(position) => self.pointer = Some(position),
            Event::PointerLeft => self.pointer = None,
            Event::Modifiers(state) => self.modifiers = state,
            Event::Focused(false) => {
                self.pressed = None;
                self.pointer = None;
                self.modifiers = ModifiersState::empty();
                return Ok(ui.focus(None) | ui.pointer_style(None, None));
            }
            Event::Scroll(delta) => {
                let dy = match delta {
                    ScrollDelta::Lines(lines) => -lines.y * 36.0,
                    ScrollDelta::Pixels(pixels) => -pixels.y,
                };
                return Ok(self
                    .pointer
                    .is_some_and(|point| ui.scroll_by(point, dy as f32)));
            }
            Event::PointerButton(MouseButton::Left, state) => {
                let hit = self.pointer.and_then(|point| ui.hit_test(point));
                if state == ElementState::Pressed {
                    self.pressed = hit;
                    return Ok(ui.focus_at(self.pointer, self.modifiers.shift_key())?
                        | ui.pointer_style(self.pointer, self.pressed));
                }
                let pressed = self.pressed.take();
                return Ok(pressed.is_some_and(|id| hit == Some(id) && ui.activate(id))
                    | ui.pointer_style(self.pointer, None));
            }
            Event::Keyboard(event) => return Ok(self.keyboard(ui, &event)),
            Event::Ime(ime) => {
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
        Ok(ui.pointer_style(self.pointer, self.pressed))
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

    fn keyboard(&self, ui: &mut Ui, event: &KeyEvent) -> bool {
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
}
