use std::time::Instant;

use apex::platform::{
    Ime, Key, ModifiersState, NamedKey, PlatformTouchPhase, caps_lock_observation,
};

use crate::runtime::keyboard::{Keyboard, Stroke};

use crate::runtime::{
    ClickTracker, CursorStyle, ElementState, Event, FileDrag, Keymap, MouseButton, NodeId, Point,
    PointerInput, Rect, ScrollDelta, TextCommand, TouchPhase, Ui, UiError, Window,
};

/// Per-frame high-frequency pointer and scroll coalescer collapsing 1000Hz mouse/trackpad
/// bursts into a single authoritative coordinate / scroll delta per frame (`GAP-ANALYSIS-V2 §14.3`).
#[derive(Debug, Default, Clone)]
pub struct PointerCoalescer {
    pending_move: Option<Point>,
    pending_scroll_lines: Option<Point>,
    pending_scroll_pixels: Option<Point>,
    received_moves: u64,
    flushed_moves: u64,
    coalesced_drops: u64,
}

impl PointerCoalescer {
    /// Creates an empty per-frame pointer coalescer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending_move: None,
            pending_scroll_lines: None,
            pending_scroll_pixels: None,
            received_moves: 0,
            flushed_moves: 0,
            coalesced_drops: 0,
        }
    }

    /// Records an incoming `PointerMoved` position, overwriting any un-flushed move in this frame.
    pub fn push_move(&mut self, position: Point) {
        self.received_moves = self.received_moves.saturating_add(1);
        if self.pending_move.replace(position).is_some() {
            self.coalesced_drops = self.coalesced_drops.saturating_add(1);
        }
    }

    /// Accumulates a scroll delta of matching unit within the current frame.
    pub fn push_scroll(&mut self, delta: ScrollDelta) {
        match delta {
            ScrollDelta::Lines(d) => {
                self.pending_scroll_lines = Some(match self.pending_scroll_lines {
                    Some(acc) => Point::new(*acc.x() + *d.x(), *acc.y() + *d.y()),
                    None => d,
                });
            }
            ScrollDelta::Pixels(d) => {
                self.pending_scroll_pixels = Some(match self.pending_scroll_pixels {
                    Some(acc) => Point::new(*acc.x() + *d.x(), *acc.y() + *d.y()),
                    None => d,
                });
            }
        }
    }

    /// Consumes the latest coalesced pointer position for this frame, if any.
    pub fn take_move(&mut self) -> Option<Point> {
        let pos = self.pending_move.take()?;
        self.flushed_moves = self.flushed_moves.saturating_add(1);
        Some(pos)
    }

    /// Consumes any accumulated line or pixel scroll deltas for this frame.
    pub fn take_scrolls(&mut self) -> Vec<ScrollDelta> {
        let mut out = Vec::new();
        if let Some(lines) = self.pending_scroll_lines.take() {
            out.push(ScrollDelta::Lines(lines));
        }
        if let Some(pixels) = self.pending_scroll_pixels.take() {
            out.push(ScrollDelta::Pixels(pixels));
        }
        out
    }

    /// Discards any pending un-flushed moves (e.g. on pointer leave or focus loss).
    pub fn clear(&mut self) {
        self.pending_move = None;
        self.pending_scroll_lines = None;
        self.pending_scroll_pixels = None;
    }

    /// Whether a coalesced pointer move or scroll is waiting to flush on the next frame tick.
    #[must_use]
    pub const fn has_pending(&self) -> bool {
        self.pending_move.is_some()
            || self.pending_scroll_lines.is_some()
            || self.pending_scroll_pixels.is_some()
    }

    /// Total raw pointer move events received.
    #[must_use]
    pub const fn received_moves(&self) -> u64 {
        self.received_moves
    }

    /// Total coalesced frame dispatches executed.
    #[must_use]
    pub const fn flushed_moves(&self) -> u64 {
        self.flushed_moves
    }

    /// Number of redundant intermediate moves skipped by per-frame coalescing.
    #[must_use]
    pub const fn coalesced_drops(&self) -> u64 {
        self.coalesced_drops
    }
}

pub(crate) struct NativeInput {
    pointer: Option<Point>,
    cursor: CursorStyle,
    coalescer: PointerCoalescer,
    modifiers: ModifiersState,
    clicks: ClickTracker,
    keyboard: Keyboard,
    ime_target: Option<(NodeId, bool)>,
    caps_lock: Option<bool>,
    ime_area: Option<Rect>,
}

impl NativeInput {
    pub(crate) fn new(keymap: Keymap) -> Self {
        Self {
            keyboard: Keyboard::new(keymap),
            pointer: None,
            cursor: CursorStyle::Default,
            coalescer: PointerCoalescer::new(),
            modifiers: ModifiersState::empty(),
            clicks: ClickTracker::default(),
            ime_target: None,
            caps_lock: None,
            ime_area: None,
        }
    }

    /// Buffers a high-frequency pointer move for single-dispatch flushing on the next frame tick.
    pub(crate) fn queue_pointer_moved(&mut self, position: Point) {
        self.pointer = Some(position);
        self.coalescer.push_move(position);
    }

    /// 缓冲高频滚轮增量，在下一帧 `flush_coalesced` 时按单位合并派发（`GAP-ANALYSIS-V2 §14.3`）。
    pub(crate) fn queue_scroll(&mut self, delta: ScrollDelta) {
        self.coalescer.push_scroll(delta);
    }

    /// Returns whether a coalesced pointer move or scroll is pending flush.
    pub(crate) const fn has_pending_pointer(&self) -> bool {
        self.coalescer.has_pending()
    }

    /// Flushes the latest coalesced pointer position and accumulated scroll deltas once per frame.
    pub(crate) fn flush_coalesced(&mut self, ui: &mut Ui) -> Result<bool, UiError> {
        let mut changed = false;
        if let Some(pos) = self.coalescer.take_move() {
            self.pointer = Some(pos);
            changed |= ui.pointer_input(PointerInput::Move, Some(pos))?;
        }
        for delta in self.coalescer.take_scrolls() {
            let (pt, factor) = match delta {
                ScrollDelta::Lines(d) => (d, -36.0),
                ScrollDelta::Pixels(d) => (d, -1.0),
            };
            let input = if *pt.x() == 0.0 {
                PointerInput::Scroll((*pt.y() * factor) as f32)
            } else {
                PointerInput::ScrollXY(Point::new(*pt.x() * factor, *pt.y() * factor))
            };
            changed |= ui.pointer_input(input, self.pointer)?;
        }
        Ok(changed)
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
                self.coalescer.clear();
                self.pointer = Some(position);
                return ui.pointer_input(PointerInput::Move, self.pointer);
            }
            Event::PointerLeft => {
                self.coalescer.clear();
                self.pointer = None;
                return ui.pointer_input(PointerInput::Move, None);
            }
            Event::Modifiers(state) => self.modifiers = state,
            Event::Focused(false) => {
                self.coalescer.clear();
                self.pointer = None;
                self.modifiers = ModifiersState::empty();
                self.caps_lock = None;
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
                let flushed = self.flush_coalesced(ui)?;
                let (delta, factor) = match delta {
                    ScrollDelta::Lines(delta) => (delta, -36.0),
                    ScrollDelta::Pixels(delta) => (delta, -1.0),
                };
                let input = if *delta.x() == 0.0 {
                    PointerInput::Scroll((*delta.y() * factor) as f32)
                } else {
                    PointerInput::ScrollXY(Point::new(*delta.x() * factor, *delta.y() * factor))
                };
                return Ok(flushed | ui.pointer_input(input, self.pointer)?);
            }
            Event::PointerButton(MouseButton::Left, state) => {
                // 点击前必须先刷新最新合并坐标，确保点击命中严格落在最新指针位置。
                let flushed = self.flush_coalesced(ui)?;
                let input = if state == ElementState::Pressed {
                    if let Some(pos) = self.pointer {
                        let click_count = self.clicks.register_down(pos, Instant::now());
                        ui.record_pointer_click_count(click_count);
                    }
                    PointerInput::Down {
                        extend: self.modifiers.shift_key(),
                    }
                } else {
                    PointerInput::Up
                };
                return Ok(flushed | ui.pointer_input(input, self.pointer)?);
            }
            Event::PointerButton(MouseButton::Right, state) => {
                let flushed = self.flush_coalesced(ui)?;
                let input = if state == ElementState::Pressed {
                    PointerInput::SecondaryDown
                } else {
                    PointerInput::SecondaryUp
                };
                return Ok(flushed | ui.pointer_input(input, self.pointer)?);
            }
            Event::PointerButton(MouseButton::Middle, state) => {
                let flushed = self.flush_coalesced(ui)?;
                let input = if state == ElementState::Pressed {
                    PointerInput::MiddleDown
                } else {
                    PointerInput::MiddleUp
                };
                return Ok(flushed | ui.pointer_input(input, self.pointer)?);
            }
            Event::Touch(touch) => {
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
            Event::Keyboard(event) => {
                if event.state == ElementState::Released {
                    return Ok(event.logical_key == Key::Named(NamedKey::Space)
                        && ui.release_browser_button_space());
                }
                if event.logical_key == Key::Named(NamedKey::CapsLock) && !event.repeat {
                    self.caps_lock = self.caps_lock.map(|known| !known);
                } else if let Some(observed) = caps_lock_observation(&event, self.modifiers) {
                    self.caps_lock = Some(observed);
                }
                let changed = ui.set_caps_lock(self.caps_lock);
                let stroke = Stroke::new(event, self.modifiers);
                return Ok(changed | self.keyboard.press(ui, stroke, Instant::now()));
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
            Event::PinchGesture { delta, .. } => {
                // 触控板捏合手势转换为细粒度缩放滚动输入，确保画布/文档/组件可真实响应（§3.4）。
                let flushed = self.flush_coalesced(ui)?;
                let scaled = (delta * -40.0) as f32;
                return Ok(flushed | ui.pointer_input(PointerInput::Scroll(scaled), self.pointer)?);
            }
            Event::RotationGesture { delta, .. } => {
                let flushed = self.flush_coalesced(ui)?;
                return Ok(flushed || delta.abs() > f32::EPSILON);
            }
            Event::DoubleTapGesture => {
                let flushed = self.flush_coalesced(ui)?;
                ui.record_pointer_click_count(2);
                let down = ui.pointer_input(PointerInput::Down { extend: false }, self.pointer)?;
                let up = ui.pointer_input(PointerInput::Up, self.pointer)?;
                return Ok(flushed | down | up);
            }
            Event::PointerPressure { id, pressure } => {
                let flushed = self.flush_coalesced(ui)?;
                let _sample = apex::components::PointerSample::new(pressure, TouchPhase::Moved);
                let _ = id;
                return Ok(flushed || pressure > 0.0);
            }
            _ => return Ok(false),
        }
        Ok(false)
    }

    pub(crate) fn refresh_cursor(&mut self, ui: &Ui, window: &Window) {
        let cursor = ui.cursor_style();
        if cursor != self.cursor {
            window.set_cursor(cursor);
            self.cursor = cursor;
        }
    }

    pub(crate) fn refresh_ime(&mut self, ui: &Ui, window: &Window) {
        let target = ui
            .focused()
            .filter(|_| ui.accepts_text())
            .map(|id| (id, ui.is_password_input(id)));
        let area = ui.ime_area();
        if self.ime_target != target {
            if self.ime_target.is_some() {
                window.set_ime_allowed(false);
            }
            if let Some((_, password)) = target {
                window.set_ime_password(password);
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
