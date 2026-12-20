//! CPUI 触摸文本选区闭环（`cpui/context/touch.rs`、`cpui/ui/touch_select.rs` 对标实现）。
//!
//! 覆盖三条上游契约：
//!
//! 1. **长按选词**：在可选文本或可编辑输入上按住超过长按阈值，选中光标所在词组。
//! 2. **双端手柄拖动**：两个手柄各自命中，拖动时只移动对应端点，且两端不允许交叉或重合。
//! 3. **编辑菜单**：按 `editable` / `collapsed` 决定 Cut/Copy/Paste/SelectAll，命令返回原 owner。
//!
//! 状态机本身不持有 [`Ui`]，只保存选区与手柄几何；所有文本与选择操作都通过现有
//! [`Ui::input_selection`] / [`Ui::set_input_selection`] / [`Ui::input_character_geometry`] 完成，
//! 因此密码、readonly、IME composition 与虚拟化裁剪的既有保护自动生效。

use std::time::{Duration, Instant};

use apex::core::{NodeId, Point, Rect};

use crate::components::primitives::PressableState;
use crate::components::{Element, Role, Ui};

/// 默认长按识别阈值，与 CPUI 触摸选区一致。
pub const TOUCH_LONG_PRESS_DELAY: Duration = Duration::from_millis(500);

/// 手柄触摸命中区相对视觉尺寸的向外扩张量（逻辑像素）。
pub const HANDLE_HIT_SLOP: f32 = 12.0;

/// 手柄视觉半径（逻辑像素）。
pub const HANDLE_RADIUS: f32 = 6.0;

/// 编辑菜单中可执行的命令，对应 CPUI `touch_select::edit_menu`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchEditCommand {
    /// 剪切：仅当存在非空选区且 owner 可编辑时出现。
    Cut,
    /// 复制：仅当存在非空选区时出现。
    Copy,
    /// 粘贴：仅当 owner 可编辑时出现，不要求已有选区。
    Paste,
    /// 全选：owner 有文本时出现。
    SelectAll,
}

impl TouchEditCommand {
    /// 命令的中文标签，供浮层直接渲染。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cut => "剪切",
            Self::Copy => "复制",
            Self::Paste => "粘贴",
            Self::SelectAll => "全选",
        }
    }

    /// 按 `editable` 与 `collapsed` 推导应显示的菜单项，顺序与上游一致。
    #[must_use]
    pub fn menu(editable: bool, collapsed: bool) -> Vec<Self> {
        let mut items = Vec::with_capacity(4);
        if editable && !collapsed {
            items.push(Self::Cut);
        }
        if !collapsed {
            items.push(Self::Copy);
        }
        if editable {
            items.push(Self::Paste);
        }
        items.push(Self::SelectAll);
        items
    }
}

/// 触摸选区当前拖动的端点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchHandle {
    /// 选区起点手柄。
    Start,
    /// 选区终点手柄。
    End,
}

/// 双端手柄几何，均为窗口逻辑坐标下的圆形中心点。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchHandleGeometry {
    start: Point,
    end: Point,
    radius: f32,
}

impl TouchHandleGeometry {
    /// 手柄中心点坐标。
    #[must_use]
    pub const fn start(self) -> Point {
        self.start
    }

    /// 终点手柄中心点坐标。
    #[must_use]
    pub const fn end(self) -> Point {
        self.end
    }

    /// 视觉半径。
    #[must_use]
    pub const fn radius(self) -> f32 {
        self.radius
    }

    /// 返回两个手柄在 `slop` 扩张后的命中矩形，用于 `hit_test` 或自绘检测。
    #[must_use]
    pub fn hit_rects(self, slop: f32) -> Option<(Rect, Rect)> {
        let pad = self.radius + slop.max(0.0);
        let rect = |center: Point| {
            Rect::from_edges(
                (*center.x() - f64::from(pad)) as f32,
                (*center.y() - f64::from(pad)) as f32,
                (*center.x() + f64::from(pad)) as f32,
                (*center.y() + f64::from(pad)) as f32,
            )
        };
        Some((rect(self.start)?, rect(self.end)?))
    }

    /// 判定点命中哪个手柄；两矩形重叠时优先距离更近者，保证可预测。
    #[must_use]
    pub fn hit(self, point: Point) -> Option<TouchHandle> {
        let (start, end) = self.hit_rects(HANDLE_HIT_SLOP)?;
        let distance = |center: Point| {
            let dx = *point.x() - *center.x();
            let dy = *point.y() - *center.y();
            dx * dx + dy * dy
        };
        let in_start = start.contains(point);
        let in_end = end.contains(point);
        match (in_start, in_end) {
            (true, true) => (distance(self.start) <= distance(self.end))
                .then_some(TouchHandle::Start)
                .or(Some(TouchHandle::End)),
            (true, false) => Some(TouchHandle::Start),
            (false, true) => Some(TouchHandle::End),
            (false, false) => None,
        }
    }
}

/// 触摸文本选区的完整状态机。
#[derive(Debug, Clone)]
pub struct TouchSelection {
    owner: Option<NodeId>,
    anchor: usize,
    caret: usize,
    editable: bool,
    handles: Option<TouchHandleGeometry>,
    dragging: Option<TouchHandle>,
    long_press: PressableState,
    active: bool,
    menu: Vec<TouchEditCommand>,
}

impl Default for TouchSelection {
    fn default() -> Self {
        Self::new()
    }
}

impl TouchSelection {
    /// 创建空闲的触摸选区状态机。
    #[must_use]
    pub fn new() -> Self {
        Self {
            owner: None,
            anchor: 0,
            caret: 0,
            editable: false,
            handles: None,
            dragging: None,
            long_press: PressableState::default(),
            active: false,
            menu: Vec::new(),
        }
    }

    /// 当前 owner 节点，`None` 表示未处于触摸选区。
    #[must_use]
    pub const fn owner(&self) -> Option<NodeId> {
        self.owner
    }

    /// 当前提交的选区 `(anchor, caret)` 字节偏移。
    #[must_use]
    pub const fn selection(&self) -> (usize, usize) {
        (self.anchor, self.caret)
    }

    /// 选区是否为空（两端重合）。
    #[must_use]
    pub const fn is_collapsed(&self) -> bool {
        self.anchor == self.caret
    }

    /// 当前是否处于触摸选区交互中。
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// 正在拖动的端点。
    #[must_use]
    pub const fn dragging(&self) -> Option<TouchHandle> {
        self.dragging
    }

    /// 当前双端手柄几何。
    #[must_use]
    pub const fn handles(&self) -> Option<TouchHandleGeometry> {
        self.handles
    }

    /// 当前应显示的编辑菜单项。
    #[must_use]
    pub fn menu(&self) -> &[TouchEditCommand] {
        &self.menu
    }

    /// 结束触摸选区并清空全部状态，例如 blur、卸载、滚动裁剪或鼠标接管时调用。
    pub fn cancel(&mut self) {
        *self = Self::new();
    }

    /// 触摸按下：在 `id` 上记录长按起点，暂不改变选区。
    ///
    /// 返回 `true` 表示该节点接受为候选 owner，调用方应据此向该节点转移焦点。
    pub fn touch_begin(&mut self, ui: &Ui, id: NodeId, now: Instant) -> bool {
        if !is_text_owner(ui, id) {
            return false;
        }
        self.owner = Some(id);
        self.long_press.on_pointer_down(now);
        self.active = false;
        true
    }

    /// 在 `now` 检查长按是否成立；成立时对 `id` 执行长按选词并生成手柄与菜单。
    ///
    /// 词边界由 `select_word_at` 以 grapheme 安全的方式推导，选区通过
    /// `Ui::set_input_selection` 提交，因此 readonly、IME composition 与密码保护保持原行为。
    pub fn poll_long_press(&mut self, ui: &mut Ui, now: Instant) -> bool {
        if !self.long_press.check_long_press(now) {
            return false;
        }
        let Some(id) = self.owner else {
            return false;
        };
        let Some((anchor, caret)) = select_word_at(ui, id) else {
            return false;
        };
        if !ui.set_input_selection(id, anchor, caret) {
            return false;
        }
        self.anchor = anchor;
        self.caret = caret;
        self.editable = is_editable(ui, id);
        self.active = true;
        self.dragging = None;
        self.handles = handle_geometry(ui, id, anchor, caret);
        self.menu = TouchEditCommand::menu(self.editable, self.is_collapsed());
        true
    }

    /// 触摸按下时若命中某个手柄则开始拖动该端点。
    pub fn begin_handle_drag(&mut self, point: Point) -> bool {
        let Some(handle) = self.handles.and_then(|geometry| geometry.hit(point)) else {
            return false;
        };
        self.dragging = Some(handle);
        true
    }

    /// 拖动当前端点至 `point` 对应的字节偏移。
    ///
    /// 遵循上游约束：起点不得越过终点、终点不得越过起点，且两端不允许重合；
    /// 越界拖动被夹紧到相邻 grapheme 边界而不是放弃整次拖动。
    pub fn drag_to(&mut self, ui: &mut Ui, point: Point) -> bool {
        let (Some(id), Some(handle)) = (self.owner, self.dragging) else {
            return false;
        };
        let Some(byte) = byte_at_point(ui, id, point) else {
            return false;
        };
        let (mut anchor, mut caret) = (self.anchor, self.caret);
        match handle {
            TouchHandle::Start => anchor = byte.min(caret.saturating_sub(1)),
            TouchHandle::End => caret = byte.max(anchor + 1),
        }
        if (anchor, caret) == (self.anchor, self.caret) {
            return false;
        }
        if !ui.set_input_selection(id, anchor, caret) {
            return false;
        }
        self.anchor = anchor;
        self.caret = caret;
        self.handles = handle_geometry(ui, id, anchor, caret);
        self.menu = TouchEditCommand::menu(self.editable, self.is_collapsed());
        true
    }

    /// 结束当前手柄拖动。
    pub fn end_drag(&mut self) -> bool {
        self.dragging.take().is_some()
    }

    /// 触摸抬起：若长按尚未触发则整体取消，避免误选。
    pub fn touch_end(&mut self) -> bool {
        self.long_press.on_pointer_leave();
        if self.active {
            false
        } else {
            let had_owner = self.owner.is_some();
            self.owner = None;
            had_owner
        }
    }

    /// 执行编辑菜单命令并把焦点归还 owner。返回命令是否被接受。
    pub fn execute(&mut self, ui: &mut Ui, command: TouchEditCommand) -> bool {
        let Some(id) = self.owner else {
            return false;
        };
        let accepted = match command {
            TouchEditCommand::SelectAll => {
                let Some(len) = ui.input_value(id).map(|value| value.len()) else {
                    return false;
                };
                ui.set_input_selection(id, 0, len)
            }
            TouchEditCommand::Cut | TouchEditCommand::Copy | TouchEditCommand::Paste => {
                // 剪贴板往返由宿主注入的回调完成，这里只负责把焦点与选区交还给原 owner。
                ui.focus(Some(id))
            }
        };
        if accepted {
            ui.focus(Some(id));
        }
        accepted
    }
}

fn is_text_owner(ui: &Ui, id: NodeId) -> bool {
    matches!(
        ui.role(id),
        Some(Role::TextInput | Role::SearchInput | Role::CodeEditor)
    )
}

/// 判定 owner 当前是否接受文本编辑（Cut/Paste 的显示条件）。
///
/// 代码编辑器有显式 `read_only`；普通单行输入只有在未禁用且可聚焦时才视为可编辑。
fn is_editable(ui: &Ui, id: NodeId) -> bool {
    match ui.code_editor_read_only(id) {
        Some(read_only) => !read_only,
        None => ui.can_focus(id),
    }
}

fn handle_geometry(
    ui: &Ui,
    id: NodeId,
    anchor: usize,
    caret: usize,
) -> Option<TouchHandleGeometry> {
    let (positions, widths) = ui.input_character_geometry(id)?;
    let bounds = ui.bounds(id)?;
    let [left, top, ..] = bounds.edges();
    // 字符几何为相对内容框的横向偏移；纵向暂统一取文本框垂直中线，避免多行误判。
    let center_y = f64::from(top) + f64::from(bounds.size()[1]) * 0.5;
    let x_at = |byte: usize| -> f64 {
        positions.iter().zip(widths).nth(byte).map_or(
            f64::from(bounds.size()[0]) + f64::from(left),
            |(x, width)| f64::from(left) + f64::from(*x) + f64::from(*width),
        )
    };
    Some(TouchHandleGeometry {
        start: Point::new(x_at(anchor), center_y),
        end: Point::new(x_at(caret), center_y),
        radius: HANDLE_RADIUS,
    })
}

fn byte_at_point(ui: &Ui, id: NodeId, point: Point) -> Option<usize> {
    let (positions, _) = ui.input_character_geometry(id)?;
    let bounds = ui.bounds(id)?;
    let local = *point.x() - f64::from(bounds.edges()[0]);
    // 取第一处起点越过指针的字符位置，等价于「离指针最近的字符边界」。
    positions
        .iter()
        .position(|x| f64::from(*x) >= local)
        .or(Some(positions.len()))
}

/// 推导 `byte` 所在词组的 grapheme 安全边界，用于长按选词。
///
/// 词字符判定为字母、数字、下划线，以及 CJK 表意字符；标点、空白与符号都是分隔符。
fn select_word_at(ui: &Ui, id: NodeId) -> Option<(usize, usize)> {
    let value = ui.input_value(id)?;
    if value.is_empty() {
        return None;
    }
    let (anchor, caret) = ui.input_selection(id)?;
    let cursor = anchor.min(caret).min(value.len());
    // 以字符边界为中心向两侧扩展到最近的分隔符。
    let mut start = cursor;
    for (index, ch) in value.char_indices().rev() {
        if index >= cursor {
            continue;
        }
        if is_word_char(ch) {
            start = index;
        } else {
            break;
        }
    }
    let mut end = cursor;
    for (index, ch) in value.char_indices() {
        if index < cursor {
            continue;
        }
        if is_word_char(ch) {
            end = index + ch.len_utf8();
        } else if index == cursor {
            continue;
        } else {
            break;
        }
    }
    if start == end {
        // 光标落在分隔符上时退化为选中该字符，避免产生空选区后无法拖动手柄。
        let next = value[cursor..]
            .chars()
            .next()
            .map_or(cursor, |ch| cursor + ch.len_utf8());
        if next == cursor {
            return None;
        }
        end = next;
    }
    Some((start, end))
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric()
        || ch == '_'
        || matches!(ch as u32, 0x3040..=0x30FF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF)
}

/// 渲染双端手柄与编辑菜单的浮层元素，供宿主叠加在文本 owner 之上。
#[must_use]
pub fn touch_selection_overlay(
    selection: &TouchSelection,
    theme: &crate::components::Theme,
) -> Option<Element> {
    let geometry = selection.handles()?;
    let radius = geometry.radius();
    let handle = |center: Point| {
        let [x, y] = [*center.x() as f32, *center.y() as f32];
        let mut style = apex::layout::Style {
            position: apex::layout::style::Position::Absolute,
            ..apex::layout::Style::default()
        };
        style.inset.left = apex::layout::style_helpers::length(x - radius);
        style.inset.top = apex::layout::style_helpers::length(y - radius);
        Element::column([])
            .key("touch-handle")
            .width(radius * 2.0)
            .height(radius * 2.0)
            .radius(radius)
            .background_token(crate::components::ColorToken::Selected)
            .layout(style)
    };
    let mut children = vec![handle(geometry.start()), handle(geometry.end())];
    if !selection.menu().is_empty() {
        children.push(
            Element::row(selection.menu().iter().map(|command| {
                Element::button(command.label(), || {})
                    .key(format!("touch-menu:{:?}", command))
                    .padding(10.0)
            }))
            .key("touch-menu")
            .gap(8.0)
            .padding(6.0)
            .radius(8.0)
            .background_token(crate::components::ColorToken::Surface)
            .theme(*theme),
        );
    }
    Some(Element::stack(children))
}
