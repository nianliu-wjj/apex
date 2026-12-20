use std::collections::BTreeMap;

use unicode_segmentation::UnicodeSegmentation;

use crate::runtime::accesskit::{
    Action, ActionData, ActionRequest, Live, Node, NodeId as AccessId, Rect as AccessRect,
    Role as AccessRole, ScrollUnit, TextPosition, TextSelection, Toggled, TreeId, TreeInfo,
    TreeUpdate,
};
use apex::components::AccessibilityState;

use crate::runtime::{NodeId, Rect, Role, ScrollStep, Ui};

const ROOT: AccessId = AccessId(0);

type Nodes = BTreeMap<AccessId, (Node, Option<NodeId>)>;

/// Incremental AccessKit projection of one retained UI. Create one per window.
/// A new client must receive a full update; call [`Self::reset`] on activation/deactivation.
#[derive(Default)]
pub struct Accessibility {
    previous: Nodes,
    ids: BTreeMap<NodeId, AccessId>,
    last_id: u64,
    focus: Option<AccessId>,
    units: f64,
}

impl Accessibility {
    /// Discards the baseline so the next projection sends a complete tree.
    pub fn reset(&mut self) {
        self.previous.clear();
        self.focus = None;
    }

    /// Projects the latest laid-out content, sending only changed nodes. `units`
    /// converts logical pixels to platform accessibility coordinates (1 for Cocoa points).
    #[must_use]
    pub fn update(&mut self, ui: &Ui, title: &str, units: f64) -> Option<TreeUpdate> {
        self.units = units;
        self.ids.retain(|&id, _| ui.role(id).is_some());
        let mut current = BTreeMap::new();
        let mut root = Node::new(AccessRole::Window);
        root.set_label(title);
        if let Some(bounds) = ui
            .viewport_bounds()
            .and_then(|bounds| scaled(bounds, units))
        {
            root.set_bounds(bounds);
            if let Some(view) = ui.focus_trap().or_else(|| ui.view())
                && let Some(id) = project(ui, view, units, &mut current, self)
            {
                root.set_children(vec![id]);
            }
        }
        current.insert(ROOT, (root, None));
        let focus = ui
            .focused()
            .and_then(|id| self.ids.get(&id).copied())
            .filter(|id| current.contains_key(id))
            .unwrap_or(ROOT);
        let initial = self.focus.is_none();
        let nodes: Vec<_> = current
            .iter()
            .filter(|(id, node)| self.previous.get(id) != Some(*node))
            .map(|(&id, (node, _))| (id, node.clone()))
            .collect();
        let changed = self.focus != Some(focus) || !nodes.is_empty();
        self.previous = current;
        self.focus = Some(focus);
        changed.then(|| TreeUpdate {
            nodes,
            tree: initial.then(|| TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus,
        })
    }

    /// Routes a supported action to the same retained control used by keyboard and pointer input.
    /// Stale, disabled, clipped, or modal-blocked targets cannot be acted on.
    pub fn perform(&self, ui: &mut Ui, request: ActionRequest) -> bool {
        let Some((node, Some(id))) = self.previous.get(&request.target_node) else {
            return false;
        };
        let id = *id;
        if request.target_tree != TreeId::ROOT
            || !node.supports_action(request.action)
            || ui.visible_bounds(id).is_none()
        {
            return false;
        }
        match (request.action, request.data) {
            (Action::Focus, _) => ui.focus(Some(id)),
            (Action::Click, _) => ui.can_activate(id) && ui.activate(id),
            (action @ (Action::Expand | Action::Collapse), _) => {
                ui.set_tree_item_expanded(id, action == Action::Expand)
            }
            (action @ (Action::Increment | Action::Decrement), _) => {
                ui.step_spin_input(id, action == Action::Decrement)
            }
            (Action::SetValue, Some(ActionData::Value(value))) => ui.set_input_value(id, &value),
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(selection))) => {
                if ui.role(id) == Some(Role::CodeEditor) {
                    let offset = |position: TextPosition| {
                        let (run, Some(line)) = self.previous.get(&position.node)? else {
                            return None;
                        };
                        if !ui.children(id)?.contains(line) {
                            return None;
                        }
                        let (start, value) = ui.code_editor_line(*line)?;
                        if run.value()? != value {
                            return None;
                        }
                        let bytes = run.character_lengths().get(..position.character_index)?;
                        Some(start + bytes.iter().map(|&len| usize::from(len)).sum::<usize>())
                    };
                    return offset(selection.anchor)
                        .zip(offset(selection.focus))
                        .is_some_and(|(anchor, focus)| ui.set_input_selection(id, anchor, focus));
                }
                let run_id = AccessId(request.target_node.0 + 1);
                if selection.anchor.node != run_id || selection.focus.node != run_id {
                    return false;
                }
                let Some((run, None)) = self.previous.get(&run_id) else {
                    return false;
                };
                if run.value() != ui.input_value(id) {
                    return false;
                }
                let lengths = run.character_lengths();
                let (Some(before_anchor), Some(before_caret)) = (
                    lengths.get(..selection.anchor.character_index),
                    lengths.get(..selection.focus.character_index),
                ) else {
                    return false;
                };
                let byte_offset = |lengths: &[u8]| lengths.iter().map(|&n| usize::from(n)).sum();
                ui.set_input_selection(id, byte_offset(before_anchor), byte_offset(before_caret))
            }
            (
                action @ (Action::ScrollDown
                | Action::ScrollUp
                | Action::ScrollLeft
                | Action::ScrollRight),
                data,
            ) => {
                let page = match data {
                    Some(ActionData::ScrollUnit(ScrollUnit::Page)) => true,
                    Some(ActionData::ScrollUnit(ScrollUnit::Item)) | None => false,
                    _ => return false,
                };
                let step = match (action, page) {
                    (Action::ScrollDown, true) => ScrollStep::PageDown,
                    (Action::ScrollUp, true) => ScrollStep::PageUp,
                    (Action::ScrollLeft, true) => ScrollStep::PageLeft,
                    (Action::ScrollRight, true) => ScrollStep::PageRight,
                    (Action::ScrollDown, false) => ScrollStep::Down,
                    (Action::ScrollUp, false) => ScrollStep::Up,
                    (Action::ScrollLeft, false) => ScrollStep::Left,
                    (Action::ScrollRight, false) => ScrollStep::Right,
                    _ => return false,
                };
                ui.scroll_step(id, step)
            }
            (Action::SetScrollOffset, Some(ActionData::SetScrollOffset(point))) => {
                let y = point.y / self.units;
                let x = point.x / self.units;
                if !y.is_finite() || ui.scroll_x_position(id).is_some() && !x.is_finite() {
                    return false;
                }
                ui.scroll_to(id, y) | ui.scroll_to_x(id, x)
            }
            _ => false,
        }
    }

    fn id(&mut self, node: NodeId) -> Option<AccessId> {
        if let Some(&id) = self.ids.get(&node) {
            return Some(id);
        }
        // Each control reserves the next ID for its text run.
        self.last_id = self.last_id.checked_add(2)?;
        let id = AccessId(self.last_id);
        self.ids.insert(node, id);
        Some(id)
    }
}

fn project(
    ui: &Ui,
    id: NodeId,
    units: f64,
    projected: &mut Nodes,
    projection: &mut Accessibility,
) -> Option<AccessId> {
    let role = ui.role(id)?;
    if role == Role::Presentation {
        return None;
    }
    let bounds = ui
        .visible_bounds(id)
        .and_then(|bounds| scaled(bounds, units));
    let mut children: Vec<_> = ui
        .children(id)?
        .iter()
        .filter_map(|&child| project(ui, child, units, projected, projection))
        .collect();
    if bounds.is_none() && children.is_empty() {
        return None;
    }
    let access_id = projection.id(id)?;
    let mut node = Node::new(match role {
        Role::Text => AccessRole::Label,
        Role::Image => AccessRole::Image,
        Role::Button => AccessRole::Button,
        Role::TextInput if ui.is_password_input(id) => AccessRole::PasswordInput,
        Role::TextInput => AccessRole::TextInput,
        Role::CodeEditor => AccessRole::MultilineTextInput,
        Role::SearchInput => AccessRole::SearchInput,
        Role::Scroll => AccessRole::ScrollView,
        Role::VirtualList => AccessRole::List,
        Role::VirtualGrid => AccessRole::Grid,
        Role::ListItem => AccessRole::ListItem,
        Role::Heading => AccessRole::Heading,
        Role::VirtualTree => AccessRole::Tree,
        Role::TreeItem => AccessRole::TreeItem,
        Role::Table => AccessRole::Table,
        Role::TableBody => AccessRole::RowGroup,
        Role::TableRow => AccessRole::Row,
        Role::TableColumnHeader => AccessRole::ColumnHeader,
        Role::TableCell => AccessRole::Cell,
        Role::Link => AccessRole::Link,
        Role::Dialog => AccessRole::Dialog,
        Role::Alert => AccessRole::Alert,
        Role::Status => AccessRole::Status,
        Role::ProgressBar => AccessRole::ProgressIndicator,
        Role::Slider => AccessRole::Slider,
        Role::SpinButton => AccessRole::SpinButton,
        Role::Tab => AccessRole::Tab,
        Role::TabPanel => AccessRole::TabPanel,
        Role::Menu => AccessRole::Menu,
        Role::MenuItem => AccessRole::MenuItem,
        Role::MenuBar => AccessRole::MenuBar,
        Role::Tooltip => AccessRole::Tooltip,
        _ => AccessRole::Group,
    });
    if let Some(bounds) = bounds {
        node.set_bounds(bounds);
    }
    if let Some(label) = ui.label(id) {
        if role == Role::Text {
            node.set_value(label);
        } else {
            node.set_label(label);
        }
    }
    if role == Role::Heading {
        node.set_level(1);
    }
    if let Some(placeholder) = ui.input_placeholder(id) {
        node.set_placeholder(placeholder);
    }
    if let Some(description) = ui.input_description(id) {
        node.set_description(description);
    }
    if matches!(role, Role::Alert | Role::Status) {
        node.set_live(if role == Role::Alert {
            Live::Assertive
        } else {
            Live::Polite
        });
        node.set_live_atomic();
    }
    match ui.accessibility_state(id) {
        Some(AccessibilityState::Busy) => node.set_busy(),
        Some(AccessibilityState::Selected(selected)) => node.set_selected(selected),
        Some(AccessibilityState::Expanded(expanded)) => node.set_expanded(expanded),
        Some(AccessibilityState::Toggled(checked)) => node.set_toggled(match checked {
            Some(true) => Toggled::True,
            Some(false) => Toggled::False,
            None => Toggled::Mixed,
        }),
        Some(AccessibilityState::Range { min, max, value }) => {
            node.set_min_numeric_value(min);
            node.set_max_numeric_value(max);
            node.set_numeric_value(value);
            node.set_read_only();
        }
        None => {}
    }
    if role == Role::VirtualList
        && let Some(total) = ui.list_size(id)
    {
        node.set_size_of_set(total);
    }
    if ui.is_multiselectable(id) {
        node.set_multiselectable();
    }
    if ui.is_tree_item_loading(id) {
        node.set_busy();
    }
    let tree_item = ui.tree_item(id);
    if let Some((level, expanded)) = tree_item {
        if role == Role::TreeItem {
            node.set_level(level);
        }
        if let Some(expanded) = expanded {
            node.set_expanded(expanded);
        }
    }
    if let Some((rows, columns)) = ui.table_dimensions(id).or_else(|| ui.grid_dimensions(id)) {
        node.set_row_count(rows);
        node.set_column_count(columns);
    }
    if let Some(index) = ui.table_row_index(id) {
        node.set_row_index(index);
    }
    if let Some(index) = ui.table_column_index(id) {
        node.set_column_index(index);
    }
    if let Some((position, _)) = ui.list_item_position(id) {
        node.set_position_in_set(position - 1);
    }
    if ui.focus_trap() == Some(id) {
        node.set_modal();
    }
    if ui.is_disabled(id) == Some(true) {
        node.set_disabled();
    } else if bounds.is_some() {
        if ui.can_focus(id) {
            node.add_action(Action::Focus);
        }
        if ui.can_activate(id) {
            node.add_action(Action::Click);
        }
        if let Some((_, Some(expanded))) = tree_item
            && ui.can_focus(id)
        {
            node.add_action(if expanded {
                Action::Collapse
            } else {
                Action::Expand
            });
        }
        match role {
            Role::TextInput | Role::SearchInput => {
                node.add_action(Action::SetValue);
                if !ui.is_password_input(id) {
                    node.add_action(Action::SetTextSelection);
                }
            }
            Role::SpinButton if ui.input_value(id).is_some() => {
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement);
                node.add_action(Action::SetValue);
                node.add_action(Action::SetTextSelection);
            }
            Role::Scroll
            | Role::CodeEditor
            | Role::VirtualList
            | Role::VirtualTree
            | Role::TableBody
            | Role::VirtualGrid => {
                if let Some((offset, max)) = ui.scroll_x_position(id).filter(|(_, max)| *max > 0.0)
                {
                    node.set_scroll_x(offset * units);
                    node.set_scroll_x_min(0.0);
                    node.set_scroll_x_max(max * units);
                    node.add_action(Action::ScrollLeft);
                    node.add_action(Action::ScrollRight);
                    node.add_action(Action::SetScrollOffset);
                }
                if let Some((offset, max)) = ui.scroll_position(id).filter(|(_, max)| *max > 0.0) {
                    node.set_scroll_y(offset * units);
                    node.set_scroll_y_min(0.0);
                    node.set_scroll_y_max(max * units);
                    node.add_action(Action::ScrollDown);
                    node.add_action(Action::ScrollUp);
                    node.add_action(Action::SetScrollOffset);
                }
            }
            _ => {}
        }
    }
    if let Some(status) = ui.code_editor_status(id) {
        let (anchor_byte, focus_byte) = (*status.anchor(), *status.head());
        let lo = anchor_byte.min(focus_byte);
        let hi = anchor_byte.max(focus_byte);
        node.set_description(format!(
            "Line {}, column {}; selection bytes {}–{} (UTF-8)",
            status.line(),
            status.column(),
            lo,
            hi
        ));
        if ui.code_editor_read_only(id) == Some(true) {
            node.set_read_only();
        } else if !node.is_disabled() && bounds.is_some() {
            node.add_action(Action::SetValue);
        }
        if !node.is_disabled() && bounds.is_some() {
            node.add_action(Action::SetTextSelection);
        }
        let mut anchor = None;
        let mut focus = None;
        for &line in ui.children(id)? {
            let Some((line_bounds, (start, value))) = ui
                .visible_bounds(line)
                .and_then(|rect| scaled(rect, units))
                .zip(ui.code_editor_line(line))
            else {
                continue;
            };
            let run_id = AccessId(projection.id(line)?.0 + 1);
            let (mut run, boundaries) = text_run(&value, None, units);
            run.set_bounds(line_bounds);
            let end = start + value.len();
            for (byte, position) in [(anchor_byte, &mut anchor), (focus_byte, &mut focus)] {
                if (start..=end).contains(&byte) {
                    *position = Some(TextPosition {
                        node: run_id,
                        character_index: byte_offset_to_char_index(&boundaries, byte - start),
                    });
                }
            }
            children.push(run_id);
            projected.insert(run_id, (run, Some(line)));
        }
        if let Some((anchor, focus)) = anchor.zip(focus) {
            node.set_text_selection(TextSelection { anchor, focus });
        }
    }
    if let Some(value) = ui.input_value(id) {
        // AT-SPI 与 UIA 依赖 TextRun 暴露可编辑文本、真实字形几何以及选区位置。
        let run = AccessId(access_id.0 + 1);
        let geometry = ui.input_character_geometry(id);
        let (run_node, byte_to_char_idx) = text_run(value, geometry, units);
        children.push(run);
        projected.insert(run, (run_node, None));
        if let Some((anchor_byte, caret_byte)) = ui.input_selection(id) {
            let anchor_idx = byte_offset_to_char_index(&byte_to_char_idx, anchor_byte);
            let focus_idx = byte_offset_to_char_index(&byte_to_char_idx, caret_byte);
            node.set_text_selection(TextSelection {
                anchor: TextPosition {
                    node: run,
                    character_index: anchor_idx,
                },
                focus: TextPosition {
                    node: run,
                    character_index: focus_idx,
                },
            });
        }
        node.set_value(value);
    }
    node.set_children(children);
    projected.insert(access_id, (node, Some(id)));
    Some(access_id)
}

fn scaled(bounds: Rect, units: f64) -> Option<AccessRect> {
    let edges = bounds.edges().map(|edge| f64::from(edge) * units);
    let [x0, y0, x1, y1] = edges;
    (units > 0.0 && edges.iter().all(|edge| edge.is_finite()))
        .then_some(AccessRect::new(x0, y0, x1, y1))
}

fn text_run(value: &str, geometry: Option<(&[f32], &[f32])>, units: f64) -> (Node, Vec<usize>) {
    let mut run = Node::new(AccessRole::TextRun);
    run.set_value(value);
    let mut lengths = Vec::new();
    let mut boundaries = vec![0usize];
    let mut cursor = 0usize;
    for grapheme in value.graphemes(true) {
        if let Ok(length) = u8::try_from(grapheme.len()) {
            lengths.push(length);
            cursor += usize::from(length);
            boundaries.push(cursor);
        } else {
            // AccessKit stores byte lengths in u8; keep a valid UTF-8 mapping even here.
            for scalar in grapheme.chars() {
                let len = scalar.len_utf8() as u8;
                lengths.push(len);
                cursor += usize::from(len);
                boundaries.push(cursor);
            }
        }
    }
    if let Some((positions, widths)) = geometry
        && positions.len() == lengths.len()
        && widths.len() == lengths.len()
        && units > 0.0
        && units.is_finite()
    {
        let scale = units as f32;
        run.set_character_positions(positions.iter().map(|&p| p * scale).collect::<Vec<_>>());
        run.set_character_widths(widths.iter().map(|&w| w * scale).collect::<Vec<_>>());
    }
    run.set_character_lengths(lengths);
    (run, boundaries)
}

fn byte_offset_to_char_index(boundaries: &[usize], byte: usize) -> usize {
    boundaries
        .partition_point(|&boundary| boundary < byte)
        .min(boundaries.len().saturating_sub(1))
}

#[cfg(test)]
#[path = "accessibility_tests.rs"]
mod tests;
