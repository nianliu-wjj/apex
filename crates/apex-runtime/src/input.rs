use std::time::Instant;

use apex_platform::{Ime, ModifiersState, PlatformTouchPhase};

use crate::keyboard::{Keyboard, Stroke};

use crate::{
    ClickTracker, ElementState, Event, FileDrag, Keymap, MouseButton, NodeId, Point, PointerInput,
    Rect, ScrollDelta, TextCommand, TouchPhase, Ui, UiError, Window,
};

pub(crate) struct NativeInput {
    pointer: Option<Point>,
    modifiers: ModifiersState,
    clicks: ClickTracker,
    keyboard: Keyboard,
    ime_target: Option<NodeId>,
    ime_area: Option<Rect>,
}

impl NativeInput {
    pub(crate) fn new(keymap: Keymap) -> Self {
        Self {
            keyboard: Keyboard::new(keymap),
            pointer: None,
            modifiers: ModifiersState::empty(),
            clicks: ClickTracker::default(),
            ime_target: None,
            ime_area: None,
        }
    }

    pub(crate) fn deadline(&mut self, ui: &Ui) -> Option<Instant> {
        self.keyboard.deadline(ui)
    }

    pub(crate) fn timeout(&mut self, ui: &mut Ui, now: Instant) -> bool {
        self.keyboard.timeout(ui, now)
    }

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
                self.clicks.reset();
                self.keyboard.cancel();
                let left = ui.file_drag(FileDrag::Left, None);
                return Ok(left
                    | ui.pointer_input(PointerInput::Cancel, None)?
                    | ui.window_focus(false));
            }
            Event::Focused(true) => return Ok(ui.window_focus(true)),
            // shortcut: winit omits drag coordinates; use only the explicit window or modal target until the backend reports them.
            Event::FileHovered(path) => return Ok(ui.file_drag(FileDrag::Hovered(&path), None)),
            Event::FileDropped(path) => return Ok(ui.file_drag(FileDrag::Dropped(&path), None)),
            Event::FileHoverCancelled => return Ok(ui.file_drag(FileDrag::Left, None)),
            Event::Scroll(delta) => {
                let (delta, factor) = match delta {
                    ScrollDelta::Lines(delta) => (delta, -36.0),
                    ScrollDelta::Pixels(delta) => (delta, -1.0),
                };
                let input = if *delta.x() == 0.0 {
                    PointerInput::Scroll((*delta.y() * factor) as f32)
                } else {
                    PointerInput::ScrollXY(Point::new(*delta.x() * factor, *delta.y() * factor))
                };
                return ui.pointer_input(input, self.pointer);
            }
            Event::PointerButton(MouseButton::Left, state) => {
                let input = if state == ElementState::Pressed {
                    if let Some(pos) = self.pointer {
                        let _click_count = self.clicks.register_down(pos, Instant::now());
                    }
                    PointerInput::Down {
                        extend: self.modifiers.shift_key(),
                    }
                } else {
                    PointerInput::Up
                };
                return ui.pointer_input(input, self.pointer);
            }
            Event::PointerButton(MouseButton::Right, state) => {
                let input = if state == ElementState::Pressed {
                    PointerInput::SecondaryDown
                } else {
                    PointerInput::SecondaryUp
                };
                return ui.pointer_input(input, self.pointer);
            }
            Event::PointerButton(MouseButton::Middle, state) => {
                let input = if state == ElementState::Pressed {
                    PointerInput::MiddleDown
                } else {
                    PointerInput::MiddleUp
                };
                return ui.pointer_input(input, self.pointer);
            }
            Event::Touch(touch) => {
                self.pointer = Some(*touch.position());
                let phase = match *touch.phase() {
                    PlatformTouchPhase::Started => TouchPhase::Started,
                    PlatformTouchPhase::Moved => TouchPhase::Moved,
                    PlatformTouchPhase::Ended => TouchPhase::Ended,
                    PlatformTouchPhase::Cancelled => TouchPhase::Cancelled,
                };
                return ui.pointer_input(
                    PointerInput::Touch {
                        id: *touch.id(),
                        phase,
                    },
                    Some(*touch.position()),
                );
            }
            Event::Keyboard(event) if event.state == ElementState::Pressed => {
                let stroke = Stroke::new(event, self.modifiers);
                return Ok(self.keyboard.press(ui, stroke, Instant::now()));
            }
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
                let target = ui.focused();
                let replayed = self.keyboard.flush(ui);
                return Ok(replayed | (target == ui.focused() && ui.edit_text(command)));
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
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
