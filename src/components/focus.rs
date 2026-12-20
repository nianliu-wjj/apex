use std::borrow::Cow;
use std::rc::Rc;

use apex::core::{NodeId, Point, Rect};

use crate::components::paint::style;
use crate::components::widgets::{CodeEditorStatus, code_editor::LINE_HEIGHT};
use crate::components::{Role, TextCommand, Ui, UiError};

pub(crate) struct Trap {
    root: NodeId,
    previous: Option<NodeId>,
    declared: bool,
}

pub(crate) struct Modal {
    pub(crate) title: Rc<str>,
    pub(crate) dismiss: Option<Rc<dyn Fn() -> bool>>,
}

impl Ui {
    /// Topmost captured focus subtree, if one is active.
    #[must_use]
    pub fn focus_trap(&self) -> Option<NodeId> {
        self.traps.last().map(|trap| trap.root)
    }

    /// Confines input to a visible subtree and focuses its first enabled control.
    /// A nested trap must be inside the current one. Returns whether the trap was pushed.
    pub fn push_focus_trap(&mut self, root: NodeId) -> bool {
        self.push_trap(root, false)
    }

    fn push_trap(&mut self, root: NodeId, declared: bool) -> bool {
        if self.focus_trap() == Some(root)
            || !self.allows_input(root)
            || self.visible_bounds(root).is_none()
        {
            return false;
        }
        self.traps.push(Trap {
            root,
            previous: self.focused,
            declared,
        });
        self.reset_outside_press();
        self.focus(None);
        self.focus_next(false);
        self.refresh_pointer_style();
        true
    }

    /// Releases the innermost trap and restores its previous focus, if still available.
    /// Returns whether a trap was popped.
    pub fn pop_focus_trap(&mut self) -> bool {
        let Some(trap) = self.traps.pop() else {
            return false;
        };
        self.clear_press();
        self.restore_focus(trap.previous);
        self.refresh_pointer_style();
        true
    }

    /// Whether the active trap is an authored, keyboard-modal dialog.
    #[must_use]
    pub fn modal_active(&self) -> bool {
        self.traps.last().is_some_and(|trap| trap.declared)
    }

    /// 当前所有声明的模态层实际占据的窗口矩形。
    ///
    /// 用于让原生子视图判断自己有多少面积被模态层盖住：模态层以外的部分仍可显示原生内容，
    /// 而不是只要存在模态就整体退回。没有可见模态时返回空列表。
    #[must_use]
    pub fn modal_regions(&self) -> Vec<Rect> {
        self.traps
            .iter()
            .filter(|trap| trap.declared)
            .filter_map(|trap| self.visible_bounds(trap.root))
            .collect()
    }

    /// Invokes the active authored dialog's cancel action, if it allows cancellation.
    pub fn dismiss_modal(&self) -> bool {
        self.traps
            .last()
            .filter(|trap| trap.declared)
            .and_then(|trap| self.modals.get(&trap.root))
            .and_then(|modal| modal.dismiss.as_ref())
            .is_some_and(|dismiss| dismiss())
    }

    /// Sets OS keyboard focus independently from the retained control focus. Losing
    /// window focus cancels composition and keyboard presses without changing the retained focus.
    pub fn window_focus(&mut self, active: bool) -> bool {
        if self.window_active == active {
            return false;
        }
        self.window_active = active;
        if !active {
            self.cancel_keyboard_press();
            self.caps_lock = None;
            self.edit_text(TextCommand::CancelComposition);
        }
        self.paint_dirty.extend(self.focused);
        if let Some(id) = self.focused {
            self.invalidate_editor(id, false);
        }
        self.focused.is_some()
    }

    pub(crate) fn refresh_focus(&mut self) {
        if let Some(index) = self.traps.iter().position(|trap| {
            self.visible_bounds(trap.root).is_none()
                || trap.declared && !self.modals.contains_key(&trap.root)
        }) && let Some(trap) = self.traps.get(index)
        {
            let previous = trap.previous;
            self.traps.truncate(index);
            self.clear_press();
            self.restore_focus(previous);
        } else if self.focused.is_some_and(|id| {
            !self.is_focusable(id)
                || self.tree_viewport(id).is_some_and(|view| view != id) && !self.can_focus(id)
        }) {
            let tree = self
                .focused
                .and_then(|id| self.tree_viewport(id))
                .filter(|id| Some(*id) != self.focused);
            self.restore_focus(tree);
        } else if self.focused.is_none() && self.focus_trap().is_some() {
            self.focus_next(false);
        }
        if let Some(root) = self.modals.keys().copied().find(|&id| {
            self.focus_trap() != Some(id)
                && self.allows_input(id)
                && self.visible_bounds(id).is_some()
        }) {
            self.push_trap(root, true);
        }
    }

    pub(crate) fn allows_input(&self, id: NodeId) -> bool {
        let Some(root) = self.focus_trap() else {
            return self.nodes.contains_key(&id);
        };
        let mut current = Some(id);
        while let Some(id) = current {
            if id == root {
                return true;
            }
            current = self.nodes.get(&id).and_then(|node| node.parent);
        }
        false
    }

    fn restore_focus(&mut self, previous: Option<NodeId>) {
        self.focus(previous.filter(|&id| self.can_focus(id)));
        if self.focused.is_none() && self.focus_trap().is_some() {
            self.focus_next(false);
        }
    }

    /// The control with keyboard focus, if any.
    #[must_use]
    pub const fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    /// Sets visible keyboard focus to an enabled control, or clears focus with `None`.
    /// An unavailable target leaves focus unchanged. Returns whether the target or visibility changed.
    pub fn focus(&mut self, target: Option<NodeId>) -> bool {
        self.focus_with_visibility(target, true)
    }

    /// Shows the keyboard focus indicator on the current control, if it was hidden by pointer input.
    pub fn reveal_focus(&mut self) -> bool {
        self.update_focus_visibility(true)
    }

    fn update_focus_visibility(&mut self, visible: bool) -> bool {
        let visible = visible && self.focused.is_some();
        if self.focus_visible == visible {
            return false;
        }
        self.focus_visible = visible;
        self.paint_dirty.extend(self.focused);
        true
    }

    fn focus_with_visibility(&mut self, target: Option<NodeId>, visible: bool) -> bool {
        if self.focused == target {
            return self.update_focus_visibility(visible);
        }
        if target.is_some_and(|id| !self.can_focus(id)) {
            return false;
        }
        self.cancel_keyboard_press();
        if let Some(old) = self.focused
            && let Some(node) = self.nodes.get_mut(&old)
        {
            if let Some(edit) = &mut node.edit {
                edit.cancel();
            }
            if let Some(editor) = node.editor() {
                editor
                    .model
                    .command(TextCommand::CancelComposition, 1, editor.read_only);
                self.invalidate_editor(old, false);
            }
            self.paint_dirty.insert(old);
        }
        self.focused = target;
        self.focus_visible = visible && target.is_some();
        self.paint_dirty.extend(target);
        if let Some(id) = target {
            self.invalidate_editor(id, true);
        }
        true
    }

    #[doc(hidden)]
    pub fn uses_browser_button_keys(&self, id: NodeId) -> bool {
        self.nodes
            .get(&id)
            .is_some_and(|node| node.browser_button_keys)
    }

    #[doc(hidden)]
    pub fn activate_from_keyboard(&self, id: NodeId) -> bool {
        self.window_active && self.can_activate(id) && self.activate(id)
    }

    #[doc(hidden)]
    pub fn hold_browser_button_space(&mut self, id: NodeId) -> bool {
        if !self.window_active
            || self.focused != Some(id)
            || self.keyboard_pressed.is_some()
            || !self.uses_browser_button_keys(id)
            || !self.can_activate(id)
        {
            return false;
        }
        self.keyboard_pressed = Some(id);
        self.invalidate_press(id);
        true
    }

    #[doc(hidden)]
    pub fn release_browser_button_space(&mut self) -> bool {
        let Some(id) = self.cancel_keyboard_press() else {
            return false;
        };
        if self.focused == Some(id) && self.uses_browser_button_keys(id) {
            self.activate_from_keyboard(id);
        }
        true
    }

    fn cancel_keyboard_press(&mut self) -> Option<NodeId> {
        let id = self.keyboard_pressed.take()?;
        self.invalidate_press(id);
        Some(id)
    }

    /// Moves focus through enabled, visible controls in author order, wrapping at both ends.
    /// Set `reverse` for Shift+Tab. Returns whether focus changed.
    pub fn focus_next(&mut self, reverse: bool) -> bool {
        let mut order = Vec::new();
        let modal = self.focus_trap().filter(|_| self.modal_active());
        let mut pending = vec![self.focus_trap().unwrap_or(self.root)];
        while let Some(id) = pending.pop() {
            if Some(id) != modal
                && self.role(id) != Some(Role::TreeItem)
                && self.tree_viewport(id).is_none_or(|view| view == id)
                && self.can_focus(id)
            {
                order.push(id);
            }
            if let Some(children) = self.children(id) {
                pending.extend(children.iter().rev().copied());
            }
        }
        if reverse {
            order.reverse();
        }
        let next = self
            .focused
            .and_then(|id| {
                let tab_stop = self.tree_viewport(id).unwrap_or(id);
                let index = order.iter().position(|&candidate| candidate == tab_stop)?;
                order.get(index + 1).copied()
            })
            .or_else(|| order.first().copied())
            .or(modal);
        self.focus(next)
    }

    /// Focuses a pointer target and places a text cursor using shaped cluster boundaries.
    /// A click outside a control clears focus. `extend` retains the selection anchor.
    /// # Errors
    /// Returns an error if the text geometry cannot be shaped.
    pub fn focus_at(&mut self, point: Option<Point>, extend: bool) -> Result<bool, UiError> {
        let id = point
            .and_then(|point| self.hit_test(point))
            .and_then(|hit| {
                if self.can_focus(hit) && !(self.modal_active() && self.focus_trap() == Some(hit)) {
                    return Some(hit);
                }
                let mut id = hit;
                while let Some(parent) = self.nodes.get(&id).and_then(|node| node.parent) {
                    if !self.allows_input(parent) {
                        break;
                    }
                    if self
                        .nodes
                        .get(&parent)
                        .is_some_and(crate::components::tree::Mounted::is_keyboard_viewport)
                        && self.can_focus(parent)
                    {
                        return Some(parent);
                    }
                    id = parent;
                }
                None
            });
        if id.is_none() && self.focus_trap().is_some() {
            return Ok(false);
        }
        let extend = extend && self.focused == id;
        let visible = id
            .and_then(|id| self.nodes.get(&id))
            .is_some_and(|node| node.edit.is_some() || node.role == Role::CodeEditor);
        let changed = self.focus_with_visibility(id, visible);
        let Some((id, point)) = id.zip(point) else {
            return Ok(changed);
        };
        if self.role(id) == Some(Role::CodeEditor) {
            return Ok(self.place_editor_caret(id, point, extend)? || changed);
        }
        let Some(node) = self.nodes.get_mut(&id) else {
            return Ok(changed);
        };
        let Some((edit, content)) = node.edit.as_ref().zip(node.geometry.content) else {
            return Ok(changed);
        };
        if edit.composing() {
            return Ok(changed);
        }
        let [left, top, ..] = content.edges();
        let local = Point::new(
            *point.x() - f64::from(left - edit.horizontal_offset),
            *point.y() - f64::from(top),
        );
        let (display, shaped) = edit.shape_display(&mut self.text, style(node))?;
        if let Some(byte) = shaped.byte_at(local).map(|byte| display.source_byte(byte))
            && let Some(edit) = &mut node.edit
            && edit.place_caret(byte, extend)
        {
            self.paint_dirty.insert(id);
            return Ok(true);
        }
        Ok(changed)
    }

    pub(crate) fn place_editor_caret(
        &mut self,
        id: NodeId,
        point: Point,
        extend: bool,
    ) -> Result<bool, UiError> {
        let Some(node) = self.nodes.get(&id) else {
            return Ok(false);
        };
        let (Some(editor), Some(content)) = (node.editor(), node.geometry.content) else {
            return Ok(false);
        };
        if editor.model.composing() || !content.contains(point) {
            return Ok(false);
        }
        let [left, top, ..] = content.edges();
        let line =
            (((point.y() - f64::from(top)) + node.scroll.offset) / f64::from(LINE_HEIGHT)) as usize;
        let line = line.min(editor.model.line_count() - 1);
        let byte = editor
            .model
            .point_byte(&mut self.text, line, point.x() - f64::from(left))?;
        let anchor = if extend {
            editor.model.selection().anchor()
        } else {
            byte
        };
        let changed = editor.model.select(anchor, byte);
        if changed {
            self.invalidate_editor(id, true);
        }
        Ok(changed)
    }

    pub(crate) fn invalidate_editor(&mut self, id: NodeId, reveal: bool) {
        if let Some(node) = self.nodes.get_mut(&id)
            && let Some(editor) = node.rows.as_mut().and_then(|rows| rows.editor.as_mut())
        {
            editor.reveal |= reveal;
            self.geometry_dirty |= reveal;
            self.paint_dirty.extend(node.children.iter().copied());
        }
    }

    /// Applies a command to the focused text input, returning whether its visual state changed.
    pub fn edit_text(&mut self, command: TextCommand<'_>) -> bool {
        if matches!(
            command,
            TextCommand::Submit
                | TextCommand::SearchStep { .. }
                | TextCommand::SearchClear
                | TextCommand::SpinStep { .. }
                | TextCommand::SpinBoundary { .. }
                | TextCommand::SpinCancel
        ) && !self.accepts_text()
        {
            return false;
        }
        let Some(id) = self.focused else { return false };
        self.edit_at(id, command)
    }

    /// Steps a visible editable spin button, without stealing keyboard focus or interrupting IME.
    pub fn step_spin_input(&mut self, id: NodeId, backward: bool) -> bool {
        self.role(id) == Some(Role::SpinButton)
            && self.can_focus(id)
            && self.edit_at(id, TextCommand::SpinStep { backward })
    }

    fn edit_at(&mut self, id: NodeId, command: TextCommand<'_>) -> bool {
        if let Some(node) = self.nodes.get(&id)
            && let Some(editor) = node.editor()
        {
            let page = node
                .geometry
                .content
                .map_or(1, |rect| ((rect.size()[1] / LINE_HEIGHT) as usize).max(1));
            let changed = editor
                .model
                .command(command, page, editor.read_only || node.disabled);
            if changed {
                self.invalidate_editor(id, !matches!(command, TextCommand::CancelComposition));
            }
            return changed;
        }
        let edit = self.nodes.get_mut(&id).and_then(|node| node.edit.as_mut());
        if let Some(edit) = edit
            && edit.apply(command)
        {
            self.paint_dirty.insert(id);
            return true;
        }
        false
    }

    /// Returns nonempty selected text, never a password or IME preedit.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        if !self.accepts_text() || self.is_composing() || self.is_password_input(self.focused?) {
            return None;
        }
        let edit = self.nodes.get(&self.focused?)?.edit.as_ref()?;
        let selection = edit.selection();
        (!selection.is_empty())
            .then(|| edit.field.value.get(selection))
            .flatten()
    }

    /// Whether the focus has a nonempty copyable selection. Does not allocate or expose passwords.
    #[must_use]
    pub fn has_copy_selection(&self) -> bool {
        if !self.window_active || self.is_composing() {
            return false;
        }
        self.focused
            .and_then(|id| self.nodes.get(&id))
            .and_then(crate::components::tree::Mounted::editor)
            .map_or_else(
                || self.selected_text().is_some(),
                |editor| !editor.model.selection().is_empty(),
            )
    }

    /// Borrows a field selection or copies just the selected portion of a rope-backed editor.
    #[must_use]
    pub fn clipboard_selection(&self) -> Option<Cow<'_, str>> {
        if !self.has_copy_selection() {
            return None;
        }
        if let Some(editor) = self.nodes.get(&self.focused?)?.editor() {
            return editor.model.copy_selection().map(Cow::Owned);
        }
        self.selected_text().map(Cow::Borrowed)
    }

    /// Caret and selection status for the mounted multiline editor.
    #[must_use]
    pub fn code_editor_status(&self, id: NodeId) -> Option<CodeEditorStatus> {
        Some(self.nodes.get(&id)?.editor()?.model.status())
    }

    /// Whether a multiline editor rejects edits but still allows navigation and selection.
    #[must_use]
    pub fn code_editor_read_only(&self, id: NodeId) -> Option<bool> {
        Some(self.nodes.get(&id)?.editor()?.read_only)
    }

    /// Committed UTF-8 window of a mounted editor line and its document byte origin.
    #[must_use]
    pub fn code_editor_line(&self, id: NodeId) -> Option<(usize, String)> {
        let row = self.nodes.get(&id)?.editor_line.as_ref()?;
        Some(row.model.committed_window(row.index))
    }

    /// Returns committed text selection `(anchor_byte, caret_byte)` for a text input node.
    /// During IME composition, this continues returning the committed selection unchanged so
    /// uncommitted preedit state never leaks into assistive technologies.
    #[must_use]
    pub fn input_selection(&self, id: NodeId) -> Option<(usize, usize)> {
        let node = self.nodes.get(&id)?;
        if let Some(editor) = node.editor() {
            let selection = editor.model.selection();
            return Some((selection.anchor(), selection.head()));
        }
        let edit = node.edit.as_ref()?;
        Some((edit.anchor_byte(), edit.caret_byte()))
    }

    /// Returns cached logical per-character `(positions, widths)` measured during the latest paint
    /// of a text input node, or `None` if the text has changed since the last sync.
    #[must_use]
    pub fn input_character_geometry(&self, id: NodeId) -> Option<(&[f32], &[f32])> {
        self.nodes.get(&id)?.edit.as_ref()?.character_geometry()
    }

    /// Replaces a visible text field as one edit, without stealing keyboard focus.
    /// Disabled or blocked fields, live compositions and invalid single-line values are ignored.
    pub fn set_input_value(&mut self, id: NodeId, value: &str) -> bool {
        if !self.can_focus(id) {
            return false;
        }
        if let Some(editor) = self
            .nodes
            .get(&id)
            .and_then(crate::components::tree::Mounted::editor)
        {
            let changed =
                !editor.read_only && !editor.model.composing() && editor.model.set_value(value);
            if changed {
                self.invalidate_editor(id, true);
            }
            return changed;
        }
        if let Some(edit) = self.nodes.get_mut(&id).and_then(|node| node.edit.as_mut())
            && edit.set_value(value)
        {
            self.paint_dirty.insert(id);
            return true;
        }
        false
    }

    /// Selects committed text by UTF-8 byte offsets, without stealing focus.
    /// Offsets within a grapheme snap forward; live IME compositions are not disturbed.
    pub fn set_input_selection(&mut self, id: NodeId, anchor: usize, caret: usize) -> bool {
        if !self.can_focus(id) {
            return false;
        }
        if let Some(editor) = self
            .nodes
            .get(&id)
            .and_then(crate::components::tree::Mounted::editor)
        {
            let changed = editor.model.select(anchor, caret);
            if changed {
                self.invalidate_editor(id, true);
            }
            return changed;
        }
        if let Some(edit) = self.nodes.get_mut(&id).and_then(|node| node.edit.as_mut())
            && edit.set_selection(anchor, caret)
        {
            self.paint_dirty.insert(id);
            return true;
        }
        false
    }

    /// Returns the committed input value of a mounted plain text field, never a password.
    #[must_use]
    pub fn input_value(&self, id: NodeId) -> Option<&str> {
        let field = &self.nodes.get(&id)?.edit.as_ref()?.field;
        field.obscured.is_none().then_some(&field.value)
    }

    /// Placeholder displayed when the committed value and the preedit are empty.
    #[must_use]
    pub fn input_placeholder(&self, id: NodeId) -> Option<&str> {
        self.nodes
            .get(&id)?
            .edit
            .as_ref()?
            .field
            .placeholder
            .as_deref()
    }

    /// Whether this field is a password, including while it is intentionally revealed.
    #[must_use]
    pub fn is_password_input(&self, id: NodeId) -> bool {
        self.nodes
            .get(&id)
            .and_then(|node| node.edit.as_ref())
            .is_some_and(|edit| edit.field.obscured.is_some())
    }

    /// Updates the observed lock status; `None` means the host does not know it.
    /// Returns whether a visible password hint changed.
    pub fn set_caps_lock(&mut self, active: Option<bool>) -> bool {
        let before = self.caps_lock == Some(true);
        self.caps_lock = active;
        if before != (active == Some(true))
            && self.window_active
            && let Some(id) = self.focused.filter(|&id| self.is_password_input(id))
        {
            self.paint_dirty.insert(id);
            return true;
        }
        false
    }

    /// The lock hint for the currently active password field, if known.
    #[must_use]
    pub fn input_hint(&self, id: NodeId) -> Option<&'static str> {
        (self.window_active
            && self.focused == Some(id)
            && self.caps_lock == Some(true)
            && self.is_password_input(id))
        .then_some("Caps Lock is on")
    }

    /// Accessible instructions for an input, or its transient password hint.
    #[must_use]
    pub fn input_description(&self, id: NodeId) -> Option<&str> {
        self.nodes
            .get(&id)?
            .edit
            .as_ref()?
            .field
            .description
            .as_deref()
            .or_else(|| self.input_hint(id))
    }

    /// Whether the current focus accepts text composition.
    #[must_use]
    pub fn accepts_text(&self) -> bool {
        self.window_active
            && self
                .focused
                .and_then(|id| self.nodes.get(&id))
                .is_some_and(|node| {
                    !node.disabled
                        && (node.editor().is_some_and(|editor| !editor.read_only)
                            || node.edit.is_some()
                                && matches!(
                                    node.role,
                                    Role::TextInput | Role::SearchInput | Role::SpinButton
                                ))
                })
    }

    /// Whether the focused field has an active composition overlay.
    #[must_use]
    pub fn is_composing(&self) -> bool {
        self.focused
            .and_then(|id| self.nodes.get(&id))
            .is_some_and(|node| {
                node.edit
                    .as_ref()
                    .is_some_and(crate::components::edit::Edit::composing)
                    || node.editor().is_some_and(|editor| editor.model.composing())
            })
    }

    /// Candidate window anchor in logical window coordinates after projection.
    #[must_use]
    pub fn ime_area(&self) -> Option<Rect> {
        if !self.window_active {
            return None;
        }
        let id = self.focused?;
        let bounds = self.visible_bounds(id)?;
        let node = self.nodes.get(&id)?;
        let caret = if let Some(editor) = node.editor() {
            if editor.read_only {
                return None;
            }
            node.children
                .iter()
                .find_map(|child| self.nodes.get(child)?.editor_line.as_ref()?.candidate)?
        } else {
            node.edit.as_ref()?.cursor_rect?
        };
        bounds.intersect(caret)
    }

    /// Whether a retained element can take focus in the current modal and viewport.
    #[must_use]
    pub fn can_focus(&self, id: NodeId) -> bool {
        self.is_focusable(id) && self.visible_bounds(id).is_some()
    }

    fn is_focusable(&self, id: NodeId) -> bool {
        self.allows_input(id)
            && self.nodes.get(&id).is_some_and(|node| {
                !node.disabled
                    && node.geometry.bounds.is_some()
                    && (matches!(
                        node.role,
                        Role::Button | Role::TextInput | Role::SearchInput | Role::TreeItem
                    ) || (node.role == Role::SpinButton && node.edit.is_some())
                        || node.role == Role::Dialog && self.modals.contains_key(&id)
                        || node.activate.is_some()
                        || node.tree_item.is_some()
                        || node.is_keyboard_viewport())
            })
    }

    /// Logical bounds clipped to the window and any clipping ancestors.
    #[must_use]
    pub fn visible_bounds(&self, id: NodeId) -> Option<Rect> {
        let mut bounds = self.bounds(id)?.intersect(self.bounds(self.root)?)?;
        let node = self.nodes.get(&id)?;
        let mut parent = node
            .parent
            .filter(|_| node.paint.fixed_watermark_container.is_none());
        while let Some(id) = parent {
            let node = self.nodes.get(&id)?;
            if node.clips_children() {
                bounds = bounds.intersect(node.geometry.bounds?)?;
            }
            if node.paint.fixed_watermark_container.is_some() {
                break;
            }
            parent = node.parent;
        }
        Some(bounds)
    }
}
