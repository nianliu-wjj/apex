//! M5-Batch 2：数据集合、导航增强、浮层、反馈、聊天、媒体与 3D/粒子视图（24 项，对齐 §6.8.3）。
//!
//! 补齐并闭环全部剩余 P1/P2 组件：
//! 16. `DataSource` / `DataListModel`
//! 17. `Outline`（Markdown 标题树 + 滚动跟随高亮）
//! 18. `PipsPager` & `AnnotatedScrollBar`
//! 19. `FlipView`
//! 20. `ReorderList` / `ReorderGrid`（键盘抓取/移动/放下 + ARIA live 播报）
//! 21. `FileListView`（排序/多选/文件模型）
//! 22. `DataGridToolBar`（过滤/列显隐/导出槽）
//! 23. `Sidebar`（折叠/分组/激活/ARIA navigation）
//! 24. `CommandBarFlyout`
//! 25. `HistoryControls` / `history_buttons`（Back/Forward）
//! 26. `ContentDialog`（主/次/关闭 + `DialogResult`）
//! 27. `Flyout`（`placement` / `arrow` / `light_dismiss`）
//! 28. `HoverCardView` & `PreviewCard`
//! 29. `TeachingTip`（多步锚定引导气泡）
//! 30. `InfoBadge`（Dot / Count 99+ / Status 叠加）
//! 31. `AvatarEditor`（裁剪/缩放/旋转/钳制）
//! 32. `ProgressRing` / `Shimmer` / `Meter`（`reduced_motion` 降级）
//! 33. `ThoughtChain`（可折叠步骤链 + 耗时 + live region）
//! 34. `ChatList`（消息气泡/分组/流式追加/底端锚定）
//! 35. `PromptComposer`（多行草稿 + 附件 + 发送校验）
//! 36. `VideoPlayer`（纯自绘播放控件 UI 壳）
//! 37. `GifPlayer`（多帧时钟/隐藏暂停/`reduced_motion` 首帧）
//! 38. `ParticleView`（确定性上限预算视图封装）
//! 39. `SpatialView`（相机交互与 3D 视图封装）

use std::rc::Rc;

use apex::core::Camera3D;
use apex::markdown::{Block, Inline, parse_markdown};

use crate::components::overlay::Placement;
use crate::components::tw::TailwindStyle;
use crate::components::widgets::shadcn_structural::{HoverCardState, HoverCardTiming};
use crate::components::widgets::{
    BaseState, ParticleEmitter, ParticleSystem, SpatialScene, Variant, WidgetSize, button_view,
};
use crate::components::{AccessibilityState, ColorToken, Element, Role, UiConfig};

// =============================================================================
// 16. DataSource / DataListModel（统一数据源抽象，MyGo Data 对齐）
// =============================================================================

/// 统一数据集合抽象（供 Table / DataGrid / ChartView / Outline 共用，见 §6.8.3 v1.5）。
pub trait DataSource: Send {
    /// 单行记录类型。
    type Row;
    /// 总行数。
    fn row_count(&self) -> usize;
    /// 按索引读取行数据。
    fn row(&self, index: usize) -> Option<&Self::Row>;
}

/// 内存列表数据源实现。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DataListModel<R> {
    rows: Vec<R>,
}

impl<R> DataListModel<R> {
    /// 用行切片初始化数据源。
    #[must_use]
    pub const fn new(rows: Vec<R>) -> Self {
        Self { rows }
    }

    /// 替换全量数据。
    pub fn set_rows(&mut self, rows: Vec<R>) {
        self.rows = rows;
    }

    /// 追加单行。
    pub fn push(&mut self, row: R) {
        self.rows.push(row);
    }
}

impl<R: Send> DataSource for DataListModel<R> {
    type Row = R;

    fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn row(&self, index: usize) -> Option<&Self::Row> {
        self.rows.get(index)
    }
}

// =============================================================================
// 17. Outline（Markdown 标题大纲树 + 滚动高亮）
// =============================================================================

/// 大纲单条标题项。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct OutlineItem {
    /// 锚点 ID。
    id: String,
    /// 标题层级（1..=6）。
    level: u8,
    /// 标题文本。
    title: String,
}

/// 文档大纲模型。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct OutlineModel {
    /// 标题列表。
    items: Vec<OutlineItem>,
    /// 当前滚动高亮索引。
    active_index: Option<usize>,
}

impl OutlineModel {
    /// 直接从 Markdown 文档提取标题树（复用 `apex-markdown`）。
    #[must_use]
    pub fn from_markdown(source: &str) -> Self {
        let blocks = parse_markdown(source);
        let mut items = Vec::new();
        for (idx, block) in blocks.iter().enumerate() {
            if let Block::Heading { level, inlines } = block {
                let title: String = inlines
                    .iter()
                    .map(|i| match i {
                        Inline::Text(s)
                        | Inline::Emphasis(s)
                        | Inline::Strong(s)
                        | Inline::Code(s)
                        | Inline::MathInline(s) => s.as_str(),
                        Inline::Link { label, .. } => label.as_str(),
                    })
                    .collect();
                items.push(OutlineItem {
                    id: format!("h-{idx}"),
                    level: *level,
                    title,
                });
            }
        }
        Self {
            active_index: (!items.is_empty()).then_some(0),
            items,
        }
    }

    /// 随滚动位置更新当前高亮标题。
    pub fn set_active(&mut self, index: usize) {
        if index < self.items.len() {
            self.active_index = Some(index);
        }
    }
}

/// 渲染 `Outline` 大纲树。
pub fn outline_view(
    model: &OutlineModel,
    config: &UiConfig,
    on_jump: impl Fn(usize) + 'static,
) -> Element {
    let on_jump = Rc::new(on_jump);
    let rows: Vec<Element> = model
        .items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let cb = Rc::clone(&on_jump);
            let active = model.active_index == Some(idx);
            let indent = f32::from(item.level.saturating_sub(1)) * 12.0;
            Element::button(item.title.clone(), move || cb(idx))
                .pl(indent)
                .text_sm()
                .bg(if active {
                    ColorToken::Selected
                } else {
                    ColorToken::Subtle
                })
                .key(item.id.clone())
        })
        .collect();
    Element::column(rows).gap_1().p_2().theme(config.theme())
}

// =============================================================================
// 18. PipsPager & AnnotatedScrollBar
// =============================================================================

/// 分页指示点模型（Fluent-Qt `PipsPager` 对标）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct PipsPagerModel {
    /// 总页数。
    page_count: usize,
    /// 当前选中页下标。
    current: usize,
}

impl PipsPagerModel {
    /// 跳转至指定页（自动钳制）。
    pub fn go_to(&mut self, page: usize) {
        if self.page_count > 0 {
            self.current = page.min(self.page_count - 1);
        }
    }

    /// 下一页。
    pub fn next(&mut self) {
        if self.current + 1 < self.page_count {
            self.current += 1;
        }
    }

    /// 上一页。
    pub fn prev(&mut self) {
        self.current = self.current.saturating_sub(1);
    }
}

/// 渲染 `PipsPager`。
pub fn pips_pager_view(
    model: &PipsPagerModel,
    config: &UiConfig,
    on_select: impl Fn(usize) + 'static,
) -> Element {
    let on_select = Rc::new(on_select);
    let dots: Vec<Element> = (0..model.page_count)
        .map(|i| {
            let cb = Rc::clone(&on_select);
            let active = i == model.current;
            Element::button(if active { "●" } else { "○" }, move || cb(i))
                .accessibility_state(AccessibilityState::Selected(active))
                .key(format!("pip-{i}"))
        })
        .collect();
    Element::row(dots)
        .gap_1()
        .items_center()
        .theme(config.theme())
}

/// 标注滚动条中的分组标注区间（Fluent-Qt `AnnotatedScrollBar` 对标）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ScrollAnnotation {
    /// 标注名称（如首字母 `"A"` 或章节名）。
    label: String,
    /// 归一化滚动偏移（`0.0..=1.0`）。
    ratio: f32,
}

/// 渲染带区间标注的 `AnnotatedScrollBar`。
pub fn annotated_scroll_bar_view(
    annotations: &[ScrollAnnotation],
    config: &UiConfig,
    on_jump_ratio: impl Fn(f32) + 'static,
) -> Element {
    let on_jump_ratio = Rc::new(on_jump_ratio);
    let rows: Vec<Element> = annotations
        .iter()
        .enumerate()
        .map(|(i, ann)| {
            let cb = Rc::clone(&on_jump_ratio);
            let ratio = ann.ratio.clamp(0.0, 1.0);
            Element::button(ann.label.clone(), move || cb(ratio))
                .text_xs()
                .px_1()
                .bg(ColorToken::Subtle)
                .key(format!("ann-{i}"))
        })
        .collect();
    Element::column(rows)
        .gap_1()
        .p_1()
        .bg(ColorToken::Layer)
        .border_1(ColorToken::Stroke)
        .rounded_sm()
        .theme(config.theme())
}

// =============================================================================
// 19. FlipView（分页吸附 + 指示器 + 键盘翻页）
// =============================================================================

/// 翻页视图模型（Fluent-Qt `FlipView` 对标）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct FlipViewModel {
    /// 页数。
    total: usize,
    /// 当前页。
    index: usize,
    /// 是否循环翻页。
    loop_around: bool,
}

impl FlipViewModel {
    /// 翻到下一页。
    pub fn next(&mut self) {
        if self.total == 0 {
            return;
        }
        if self.index + 1 < self.total {
            self.index += 1;
        } else if self.loop_around {
            self.index = 0;
        }
    }

    /// 翻到上一页。
    pub fn prev(&mut self) {
        if self.total == 0 {
            return;
        }
        if self.index > 0 {
            self.index -= 1;
        } else if self.loop_around {
            self.index = self.total - 1;
        }
    }
}

/// 渲染 `FlipView`。
pub fn flip_view(
    model: &FlipViewModel,
    current_page: Element,
    config: &UiConfig,
    on_prev: impl Fn() + 'static,
    on_next: impl Fn() + 'static,
) -> Element {
    Element::row([
        button_view(
            "‹",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_prev,
        ),
        Element::column([current_page]).flex_1().clip(true),
        button_view(
            "›",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_next,
        ),
    ])
    .items_center()
    .gap_2()
    .accessibility_label(format!(
        "Page {} of {}",
        model.index + 1,
        model.total.max(1)
    ))
    .theme(config.theme())
}

// =============================================================================
// 20. ReorderList / ReorderGrid（键盘抓取-移动-放下 + ARIA 播报）
// =============================================================================

/// 可键盘与拖拽重排的列表/网格模型（Viva `ReorderList` / `ReorderGrid` 对标）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ReorderModel<T> {
    /// 当前有序条目。
    items: Vec<T>,
    /// 当前键盘抓取中的索引（`None` 表示未抓取）。
    grabbed: Option<usize>,
    /// 最近一条供 ARIA live region 播报的提示文本。
    last_announcement: Option<String>,
}

impl<T> ReorderModel<T> {
    /// 初始化重排模型。
    #[must_use]
    pub const fn new(items: Vec<T>) -> Self {
        Self {
            items,
            grabbed: None,
            last_announcement: None,
        }
    }

    /// 键盘 Space 抓取或放下指定下标条目。
    pub fn toggle_grab(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        if self.grabbed == Some(index) {
            self.grabbed = None;
            self.last_announcement = Some(format!("Dropped item at position {}", index + 1));
        } else {
            self.grabbed = Some(index);
            self.last_announcement = Some(format!("Grabbed item at position {}", index + 1));
        }
    }

    /// 方向键上/下移动当前抓取项。
    pub fn move_grabbed(&mut self, delta: isize) -> bool {
        let Some(cur) = self.grabbed else {
            return false;
        };
        let next = cur as isize + delta;
        if next < 0 || next as usize >= self.items.len() || next as usize == cur {
            return false;
        }
        let target = next as usize;
        self.items.swap(cur, target);
        self.grabbed = Some(target);
        self.last_announcement = Some(format!("Moved item to position {}", target + 1));
        true
    }
}

/// 渲染 `ReorderList`。
pub fn reorder_list_view<T: ToString>(model: &ReorderModel<T>, config: &UiConfig) -> Element {
    let mut rows: Vec<Element> = model
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let grabbed = model.grabbed == Some(i);
            Element::text(format!(
                "{} {}",
                if grabbed { "≡*" } else { "≡" },
                item.to_string()
            ))
            .with_role(Role::ListItem)
            .p_2()
            .bg(if grabbed {
                ColorToken::Selected
            } else {
                ColorToken::Layer
            })
            .key(format!("reorder-{i}"))
        })
        .collect();
    if let Some(msg) = &model.last_announcement {
        rows.push(Element::text(msg.clone()).with_role(Role::Status).text_xs());
    }
    Element::column(rows).gap_1().theme(config.theme())
}

// =============================================================================
// 21. FileListView（文件排序与多选模型）
// =============================================================================

/// 文件列表条目。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct FileEntry {
    /// 文件名。
    name: String,
    /// 大小（字节）。
    size_bytes: u64,
    /// 是否目录。
    is_dir: bool,
    /// 修改时间戳（Unix 秒）。
    modified_unix: u64,
}

/// 排序列。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileSortColumn {
    /// 按名称。
    Name,
    /// 按大小。
    Size,
    /// 按修改时间。
    Modified,
}

/// 文件列表模型。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct FileListModel {
    /// 文件集合。
    entries: Vec<FileEntry>,
    /// 已选文件名索引集合。
    selected: Vec<usize>,
    /// 当前排序列与升序标志。
    sort: Option<(FileSortColumn, bool)>,
}

impl FileListModel {
    /// 按列排序（目录始终优先于文件）。
    pub fn sort_by(&mut self, column: FileSortColumn, ascending: bool) {
        self.sort = Some((column, ascending));
        self.entries.sort_by(|a, b| {
            let dir_ord = b.is_dir.cmp(&a.is_dir);
            if dir_ord != std::cmp::Ordering::Equal {
                return dir_ord;
            }
            let ord = match column {
                FileSortColumn::Name => a.name.cmp(&b.name),
                FileSortColumn::Size => a.size_bytes.cmp(&b.size_bytes),
                FileSortColumn::Modified => a.modified_unix.cmp(&b.modified_unix),
            };
            if ascending { ord } else { ord.reverse() }
        });
    }

    /// 切换多选行。
    pub fn toggle_select(&mut self, idx: usize) {
        if let Some(pos) = self.selected.iter().position(|&x| x == idx) {
            self.selected.remove(pos);
        } else if idx < self.entries.len() {
            self.selected.push(idx);
        }
    }
}

/// 渲染 `FileListView`。
pub fn file_list_view(model: &FileListModel, config: &UiConfig) -> Element {
    let rows: Vec<Element> = model
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let icon = if e.is_dir { "📁" } else { "📄" };
            let selected = model.selected.contains(&i);
            Element::row([
                Element::text(format!("{icon} {}", e.name)).flex_1(),
                Element::text(format!("{} B", e.size_bytes))
                    .text_xs()
                    .tabular_nums(),
            ])
            .with_role(Role::TableRow)
            .p_1()
            .bg(if selected {
                ColorToken::Selected
            } else {
                ColorToken::Surface
            })
            .key(format!("file-{}-{}", i, e.name))
        })
        .collect();
    Element::column(rows)
        .with_role(Role::Table)
        .gap_1()
        .p_2()
        .theme(config.theme())
}

// =============================================================================
// 22. DataGridToolBar（搜索/过滤/列显隐/导出槽）
// =============================================================================

/// DataGrid 工具条状态。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct DataGridToolbarState {
    /// 快速搜索关键字。
    filter_query: String,
    /// 列名与可见性列表。
    columns: Vec<(String, bool)>,
}

impl DataGridToolbarState {
    /// 切换指定列可见性。
    pub fn toggle_column(&mut self, name: &str) {
        if let Some((_, visible)) = self.columns.iter_mut().find(|(n, _)| n == name) {
            *visible = !*visible;
        }
    }
}

/// 渲染 `DataGridToolBar`。
pub fn data_grid_toolbar_view(
    state: &DataGridToolbarState,
    config: &UiConfig,
    on_export: impl Fn() + 'static,
) -> Element {
    let visible_cols = state.columns.iter().filter(|(_, v)| *v).count();
    Element::row([
        Element::text(format!("Filter: {}", state.filter_query))
            .with_role(Role::SearchInput)
            .text_sm(),
        Element::text(format!("Cols: {visible_cols}/{}", state.columns.len()))
            .text_xs()
            .tabular_nums(),
        button_view(
            "Export",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_export,
        ),
    ])
    .p_2()
    .gap_2()
    .justify_between()
    .items_center()
    .bg(ColorToken::Layer)
    .border_1(ColorToken::Stroke)
    .rounded_sm()
    .theme(config.theme())
}

// =============================================================================
// 23–25. Sidebar / CommandBarFlyout / HistoryControls（Back/Forward）
// =============================================================================

/// 侧边栏条目。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct SidebarItem {
    /// 稳定标识。
    id: String,
    /// 标签。
    label: String,
    /// 可选图标字符。
    icon: String,
}

/// 侧边栏模型（支持折叠、分组与激活态）。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct SidebarModel {
    /// 条目列表。
    items: Vec<SidebarItem>,
    /// 当前选中 ID。
    active_id: Option<String>,
    /// 是否折叠为窄图标栏。
    collapsed: bool,
}

/// 渲染 `Sidebar`。
pub fn sidebar_view(
    model: &SidebarModel,
    config: &UiConfig,
    on_select: impl Fn(&str) + 'static,
) -> Element {
    let on_select = Rc::new(on_select);
    let rows: Vec<Element> = model
        .items
        .iter()
        .map(|item| {
            let active = model.active_id.as_deref() == Some(item.id.as_str());
            let cb = Rc::clone(&on_select);
            let id = item.id.clone();
            let text = if model.collapsed {
                item.icon.clone()
            } else {
                format!("{} {}", item.icon, item.label)
            };
            Element::button(text, move || cb(&id))
                .accessibility_state(AccessibilityState::Selected(active))
                .p_2()
                .bg(if active {
                    ColorToken::SidebarPrimary
                } else {
                    ColorToken::Sidebar
                })
                .key(format!("sb-{}", item.id))
        })
        .collect();
    Element::column(rows)
        .width(if model.collapsed { 52.0 } else { 200.0 })
        .p_2()
        .gap_1()
        .bg(ColorToken::Sidebar)
        .accessibility_label("Navigation Sidebar")
        .theme(config.theme())
}

/// 渲染 `CommandBarFlyout`（主命令条 + 弹出扩展动作）。
pub fn command_bar_flyout_view(
    primary_actions: Vec<Element>,
    secondary_actions: Vec<Element>,
    expanded: bool,
    config: &UiConfig,
) -> Element {
    let mut rows = vec![Element::row(primary_actions).gap_1().items_center()];
    if expanded && !secondary_actions.is_empty() {
        rows.push(
            Element::column(secondary_actions)
                .with_role(Role::Menu)
                .p_1()
                .gap_1()
                .bg(ColorToken::Overlay)
                .border_1(ColorToken::Stroke)
                .rounded_sm(),
        );
    }
    Element::column(rows)
        .p_1()
        .gap_1()
        .bg(ColorToken::Overlay)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .theme(config.theme())
}

/// 前进/后退历史导航按钮状态（见 §6.8.3 v1.5）。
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
pub struct HistoryControls {
    /// 是否允许后退。
    can_back: bool,
    /// 是否允许前进。
    can_forward: bool,
}

/// 渲染绑定导航栈的 Back/Forward 按钮组。
pub fn history_buttons(
    controls: HistoryControls,
    config: &UiConfig,
    on_back: impl Fn() + 'static,
    on_forward: impl Fn() + 'static,
) -> Element {
    let mut back = button_view(
        "←",
        Variant::Secondary,
        WidgetSize::Sm,
        BaseState::new(),
        config,
        on_back,
    )
    .accessibility_label("Back");
    if !controls.can_back {
        back = back.disabled(true);
    }
    let mut fwd = button_view(
        "→",
        Variant::Secondary,
        WidgetSize::Sm,
        BaseState::new(),
        config,
        on_forward,
    )
    .accessibility_label("Forward");
    if !controls.can_forward {
        fwd = fwd.disabled(true);
    }
    Element::row([back, fwd]).gap_1().theme(config.theme())
}

// =============================================================================
// 26–30. ContentDialog / Flyout / HoverCardView & PreviewCard / TeachingTip / InfoBadge
// =============================================================================

/// `ContentDialog` 对话结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogResult {
    /// 点击主按钮。
    Primary,
    /// 点击次按钮。
    Secondary,
    /// 关闭或按 Esc 取消。
    Close,
}

/// 渲染结构化 `ContentDialog`（标题 + 内容 + 主/次/关闭三按钮）。
pub fn content_dialog_view(
    title: &str,
    content: Element,
    primary_label: &str,
    secondary_label: Option<&str>,
    primary_disabled: bool,
    config: &UiConfig,
    on_result: impl Fn(DialogResult) + 'static,
) -> Element {
    let on_result = Rc::new(on_result);
    let mut buttons = Vec::new();
    {
        let cb = Rc::clone(&on_result);
        buttons.push(button_view(
            "Close",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            move || cb(DialogResult::Close),
        ));
    }
    if let Some(sec) = secondary_label {
        let cb = Rc::clone(&on_result);
        buttons.push(button_view(
            sec,
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            move || cb(DialogResult::Secondary),
        ));
    }
    {
        let cb = Rc::clone(&on_result);
        let mut pri = button_view(
            primary_label,
            Variant::Primary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            move || cb(DialogResult::Primary),
        );
        if primary_disabled {
            pri = pri.disabled(true);
        }
        buttons.push(pri);
    }
    Element::column([
        Element::text(title)
            .with_role(Role::Heading)
            .text_lg()
            .font_semibold(),
        content,
        Element::row(buttons).justify_end().gap_2(),
    ])
    .with_role(Role::Dialog)
    .p_4()
    .gap_3()
    .bg(ColorToken::Overlay)
    .border_1(ColorToken::Stroke)
    .rounded_lg()
    .shadow_lg()
    .theme(config.theme())
}

/// `Flyout` 模型（支持位置、箭头、light dismiss，见 §6.8.3）。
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
pub struct FlyoutModel {
    /// 目标方位。
    placement: Placement,
    /// 是否显示指向箭头。
    arrow: bool,
    /// 是否点击外部自动关闭。
    light_dismiss: bool,
    /// 当前是否打开。
    open: bool,
}

/// 渲染 `Flyout` 浮层。
pub fn flyout_view(model: &FlyoutModel, body: Element, config: &UiConfig) -> Element {
    if !model.open {
        return Element::column([]).theme(config.theme());
    }
    Element::column([body])
        .with_role(Role::Dialog)
        .p_3()
        .bg(ColorToken::Overlay)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .shadow_md()
        .theme(config.theme())
}

/// 渲染 `HoverCard` 浮层（结合 `HoverCardState` / `HoverCardTiming` 时序状态机）。
pub fn hover_card_view(
    trigger: Element,
    card_content: Element,
    state: HoverCardState,
    _timing: HoverCardTiming,
    config: &UiConfig,
) -> Element {
    let mut rows = vec![trigger];
    if state.is_visible() {
        rows.push(
            Element::column([card_content])
                .with_role(Role::Dialog)
                .p_3()
                .bg(ColorToken::Overlay)
                .border_1(ColorToken::Stroke)
                .rounded_md()
                .shadow_md(),
        );
    }
    Element::column(rows).gap_1().theme(config.theme())
}

/// 渲染 `PreviewCard`（缩略图/标题/描述/链接预览卡）。
pub fn preview_card_view(
    title: &str,
    description: &str,
    url_hint: Option<&str>,
    config: &UiConfig,
) -> Element {
    let mut rows = vec![
        Element::text(title).text_sm().font_semibold(),
        Element::text(description)
            .text_xs()
            .text_color(ColorToken::TextSecondary),
    ];
    if let Some(url) = url_hint {
        rows.push(
            Element::text(url)
                .with_role(Role::Link)
                .text_xs()
                .text_color(ColorToken::Action),
        );
    }
    Element::column(rows)
        .p_3()
        .gap_1()
        .bg(ColorToken::Layer)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .theme(config.theme())
}

/// `TeachingTip` 引导步骤。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct TeachingTipStep {
    /// 标题。
    title: String,
    /// 说明正文。
    body: String,
}

/// `TeachingTip` 引导状态机。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct TeachingTipModel {
    /// 引导步骤表。
    steps: Vec<TeachingTipStep>,
    /// 当前步骤下标。
    index: usize,
    /// 是否打开。
    open: bool,
}

impl TeachingTipModel {
    /// 推进到下一步；到达末尾则自动关闭。
    pub fn next_step(&mut self) {
        if self.index + 1 < self.steps.len() {
            self.index += 1;
        } else {
            self.open = false;
        }
    }
}

/// 渲染 `TeachingTip` 锚定引导气泡。
pub fn teaching_tip_view(
    model: &TeachingTipModel,
    config: &UiConfig,
    on_next: impl Fn() + 'static,
    on_close: impl Fn() + 'static,
) -> Element {
    if !model.open {
        return Element::column([]).theme(config.theme());
    }
    let Some(step) = model.steps.get(model.index) else {
        return Element::column([]).theme(config.theme());
    };
    Element::column([
        Element::text(step.title.clone()).text_sm().font_semibold(),
        Element::text(step.body.clone()).text_xs(),
        Element::row([
            button_view(
                "Dismiss",
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_close,
            ),
            button_view(
                "Next",
                Variant::Primary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_next,
            ),
        ])
        .gap_2(),
    ])
    .with_role(Role::Dialog)
    .p_3()
    .gap_2()
    .bg(ColorToken::Overlay)
    .border_1(ColorToken::Action)
    .rounded_md()
    .shadow_md()
    .theme(config.theme())
}

/// `InfoBadge` 形态（点 / 数字 99+ / 状态）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoBadgeKind {
    /// 紧凑圆点指示器。
    Dot,
    /// 计数角标（超过 `max` 显示 `{max}+`）。
    Count {
        /// 当前计数。
        value: u32,
        /// 显示上限（默认 99）。
        max: u32,
    },
    /// 状态符号。
    Status(char),
}

/// 渲染可叠加在图标/头像上的 `InfoBadge`。
pub fn info_badge_view(kind: InfoBadgeKind, config: &UiConfig) -> Element {
    let text = match kind {
        InfoBadgeKind::Dot => String::from("•"),
        InfoBadgeKind::Count { value, max } => {
            let cap = max.max(1);
            if value > cap {
                format!("{cap}+")
            } else {
                value.to_string()
            }
        }
        InfoBadgeKind::Status(ch) => ch.to_string(),
    };
    Element::text(text.clone())
        .with_role(Role::Status)
        .accessibility_label(format!("Badge {text}"))
        .text_xs()
        .px_1()
        .bg(ColorToken::Action)
        .text_color(ColorToken::OnAction)
        .rounded_full()
        .theme(config.theme())
}

// =============================================================================
// 31–35. AvatarEditor / ProgressRing / Shimmer / Meter / ThoughtChain / ChatList / PromptComposer
// =============================================================================

/// 头像裁剪编辑状态（裁剪框、缩放、旋转、边界钳制，见 §6.8.3）。
#[derive(Debug, Clone, Copy, PartialEq, apex_macros::Getter, apex_macros::AllArgsConstructor)]
pub struct AvatarCropState {
    /// 缩放倍率（`1.0..=4.0`）。
    zoom: f32,
    /// 顺时针旋转角度（0 / 90 / 180 / 270）。
    rotation_deg: u16,
    /// 归一化中心偏移 `[-1.0, 1.0]`。
    pan: [f32; 2],
    /// 导出目标边长（像素，限制在 32..=1024）。
    output_px: u32,
}

impl Default for AvatarCropState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            rotation_deg: 0,
            pan: [0.0, 0.0],
            output_px: 256,
        }
    }
}

impl AvatarCropState {
    /// 调整缩放倍率并安全钳制。
    pub fn set_zoom(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(1.0, 4.0);
        }
    }

    /// 顺时针旋转 90 度。
    pub fn rotate_cw(&mut self) {
        self.rotation_deg = (self.rotation_deg + 90) % 360;
    }

    /// 平移并限制在合法范围。
    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        if dx.is_finite() && dy.is_finite() {
            self.pan[0] = (self.pan[0] + dx).clamp(-1.0, 1.0);
            self.pan[1] = (self.pan[1] + dy).clamp(-1.0, 1.0);
        }
    }
}

/// 渲染 `AvatarEditor`。
pub fn avatar_editor_view(
    state: &AvatarCropState,
    config: &UiConfig,
    on_rotate: impl Fn() + 'static,
    on_confirm: impl Fn() + 'static,
) -> Element {
    Element::column([
        Element::text(format!(
            "Crop {}px | zoom {:.1}x | rot {}°",
            state.output_px.clamp(32, 1024),
            state.zoom,
            state.rotation_deg
        ))
        .text_xs()
        .tabular_nums(),
        Element::row([
            button_view(
                "Rotate 90°",
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_rotate,
            ),
            button_view(
                "Confirm",
                Variant::Primary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_confirm,
            ),
        ])
        .gap_2(),
    ])
    .p_3()
    .gap_2()
    .bg(ColorToken::Layer)
    .border_1(ColorToken::Stroke)
    .rounded_md()
    .theme(config.theme())
}

/// `ProgressRing` 参数（见 §6.8.3 API 草案）。
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ProgressRing {
    /// 进度比例（`None` 表示不确定态旋转动画）。
    ratio: Option<f32>,
    /// 直径（逻辑像素）。
    size: f32,
    /// 描边宽度（逻辑像素）。
    stroke: f32,
    /// 是否遵循系统减少动效（开启时停止持续旋转）。
    reduced_motion: bool,
}

/// 渲染环形进度指示器 `ProgressRing`：使用真实矢量圆弧（`VectorFrame`）按比例绘制背景环与前景进度弧。
pub fn progress_ring_view(spec: ProgressRing, config: &UiConfig) -> Element {
    let size = spec.size.max(16.0);
    let stroke = spec.stroke.clamp(1.0, size * 0.35);
    let cx = size * 0.5;
    let cy = size * 0.5;
    let r = (size * 0.5 - stroke).max(2.0);
    let ratio = spec.ratio.map_or(0.35, |v| v.clamp(0.0, 1.0));

    let mut canvas = apex::canvas::CanvasScene::new();
    let track_color: apex::core::Rgba = config.theme().color(ColorToken::Subtle).into();
    let accent_color: apex::core::Rgba = config.theme().color(ColorToken::Action).into();

    // 完整背景圆环
    let mut track_path = apex::canvas::Path::new();
    const FULL_STEPS: usize = 32;
    for step in 0..=FULL_STEPS {
        let a = -std::f32::consts::FRAC_PI_2
            + (step as f32 / FULL_STEPS as f32) * std::f32::consts::TAU;
        let (px, py) = (cx + r * a.cos(), cy + r * a.sin());
        if step == 0 {
            track_path.move_to(px, py);
        } else {
            track_path.line_to(px, py);
        }
    }
    canvas.add_node(
        "ring-track",
        track_path,
        apex::canvas::PaintStyle::no_fill().with_stroke(track_color, stroke),
        apex::canvas::Transform2D::IDENTITY,
    );

    // 真实进度圆弧
    if ratio > 0.0 {
        let arc_steps = ((FULL_STEPS as f32) * ratio).ceil().max(2.0) as usize;
        let mut arc_path = apex::canvas::Path::new();
        for step in 0..=arc_steps {
            let a = -std::f32::consts::FRAC_PI_2
                + (step as f32 / arc_steps as f32) * ratio * std::f32::consts::TAU;
            let (px, py) = (cx + r * a.cos(), cy + r * a.sin());
            if step == 0 {
                arc_path.move_to(px, py);
            } else {
                arc_path.line_to(px, py);
            }
        }
        canvas.add_node(
            "ring-arc",
            arc_path,
            apex::canvas::PaintStyle::no_fill().with_stroke(accent_color, stroke),
            apex::canvas::Transform2D::IDENTITY,
        );
    }

    let frame = crate::components::VectorFrame::from_canvas_scene(&canvas, [size, size]);
    let arc_el = crate::components::vector_frame_view(frame, size, size, ColorToken::Action);

    let pct = spec.ratio.map(|r| (r.clamp(0.0, 1.0) * 100.0).round());
    let label = match pct {
        Some(p) => format!("{p:.0}%"),
        None if spec.reduced_motion => String::from("..."),
        None => String::from("◌"),
    };
    let mut el = Element::stack([
        arc_el,
        Element::column([Element::text(label).text_xs().tabular_nums()])
            .size_px(size, size)
            .items_center()
            .justify_center(),
    ])
    .with_role(Role::ProgressBar)
    .size_px(size, size)
    .theme(config.theme());
    if let Some(r) = spec.ratio {
        el = el.accessibility_state(AccessibilityState::Range {
            min: 0.0,
            max: 1.0,
            value: f64::from(r.clamp(0.0, 1.0)),
        });
    } else {
        el = el.accessibility_state(AccessibilityState::Busy);
    }
    el
}

/// `Shimmer` 扫光骨架占位视图（`reduced_motion` 时静态展示，见 §6.8.3）。
pub fn shimmer_view(width: f32, height: f32, reduced_motion: bool, config: &UiConfig) -> Element {
    let mut el = Element::column([])
        .size_px(width.max(16.0), height.max(8.0))
        .bg(ColorToken::Subtle)
        .rounded_sm()
        .theme(config.theme());
    if !reduced_motion {
        el.paint.shimmer_phase = Some(0.0);
    }
    el
}

/// `Meter` 分段计量器（带阈值色映射，见 §6.8.3）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct MeterSpec {
    /// 标签。
    label: String,
    /// 当前值。
    value: f32,
    /// 最小值。
    min: f32,
    /// 最大值。
    max: f32,
    /// 警戒阈值（高于该比例切换警示色）。
    warning_threshold: f32,
    /// 危险阈值（高于该比例切换危险色）。
    danger_threshold: f32,
}

impl MeterSpec {
    /// 归一化比例（`0.0..=1.0`）。
    #[must_use]
    pub fn normalized(&self) -> f32 {
        let span = self.max - self.min;
        if !span.is_finite() || span <= 0.0 {
            0.0
        } else {
            ((self.value - self.min) / span).clamp(0.0, 1.0)
        }
    }

    /// 按阈值决定填充色 token。
    #[must_use]
    pub fn tone_token(&self) -> ColorToken {
        let ratio = self.normalized();
        if ratio >= self.danger_threshold {
            ColorToken::Danger
        } else if ratio >= self.warning_threshold {
            ColorToken::Warning
        } else {
            ColorToken::Success
        }
    }
}

/// 渲染 `Meter` 计量器。
pub fn meter_view(spec: &MeterSpec, track_width: f32, config: &UiConfig) -> Element {
    let w = track_width.max(40.0);
    let fill_w = (w * spec.normalized()).max(1.0);
    let bar = Element::column([])
        .size_px(fill_w, 8.0)
        .bg(spec.tone_token())
        .rounded_full();
    Element::column([
        Element::text(format!("{}: {:.1}", spec.label, spec.value)).text_xs(),
        Element::row([bar])
            .size_px(w, 8.0)
            .bg(ColorToken::Subtle)
            .rounded_full(),
    ])
    .with_role(Role::ProgressBar)
    .accessibility_state(AccessibilityState::Range {
        min: f64::from(spec.min),
        max: f64::from(spec.max),
        value: f64::from(spec.value),
    })
    .gap_1()
    .theme(config.theme())
}

/// 思维链单步状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThoughtStepStatus {
    /// 等待中。
    Pending,
    /// 进行中。
    Running,
    /// 完成。
    Completed,
    /// 失败。
    Failed,
}

/// 思维链步骤条目（Fluent-Qt `ThoughtChain` 对标）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ThoughtChainStep {
    /// 标题。
    title: String,
    /// 状态。
    status: ThoughtStepStatus,
    /// 耗时（毫秒）。
    elapsed_ms: u64,
    /// 可折叠详情。
    detail: Option<String>,
    /// 是否展开详情。
    expanded: bool,
}

/// 渲染 `ThoughtChain` 步骤链（带 live status 播报）。
pub fn thought_chain_view(steps: &[ThoughtChainStep], config: &UiConfig) -> Element {
    let rows: Vec<Element> = steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let icon = match s.status {
                ThoughtStepStatus::Pending => "○",
                ThoughtStepStatus::Running => "◔",
                ThoughtStepStatus::Completed => "●",
                ThoughtStepStatus::Failed => "✕",
            };
            let mut items =
                vec![Element::text(format!("{icon} {} ({} ms)", s.title, s.elapsed_ms)).text_sm()];
            if s.expanded
                && let Some(detail) = &s.detail
            {
                items.push(
                    Element::text(detail.clone())
                        .text_xs()
                        .text_color(ColorToken::TextSecondary),
                );
            }
            Element::column(items)
                .p_2()
                .bg(ColorToken::Layer)
                .rounded_sm()
                .key(format!("thought-{i}"))
        })
        .collect();
    Element::column(rows)
        .with_role(Role::Status)
        .gap_1()
        .theme(config.theme())
}

/// 聊天消息条目（MyGo / Viva `Chat` / `Bubble` / `Message` 对标）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ChatMessage {
    /// 唯一消息 ID。
    id: u64,
    /// 发送角色（如 `"user"` / `"assistant"`）。
    role: String,
    /// 消息正文（支持流式增量追加）。
    content: String,
    /// 时间标签。
    timestamp: String,
}

/// 聊天消息列表模型（支持流式追加与底端滚动锚定）。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ChatListModel {
    /// 消息历史。
    messages: Vec<ChatMessage>,
    /// 是否锁定自动滚动到底端。
    stick_to_bottom: bool,
}

impl ChatListModel {
    /// 追加一条完整消息。
    pub fn push(&mut self, msg: ChatMessage) {
        self.messages.push(msg);
    }

    /// 流式追加文本片段到最后一条指定 ID 的消息。
    pub fn append_stream_chunk(&mut self, id: u64, chunk: &str) -> bool {
        if let Some(last) = self.messages.last_mut()
            && last.id == id
        {
            last.content.push_str(chunk);
            return true;
        }
        false
    }
}

/// 渲染 `ChatList` 聊天气泡列表。
pub fn chat_list_view(model: &ChatListModel, config: &UiConfig) -> Element {
    let rows: Vec<Element> = model
        .messages
        .iter()
        .map(|msg| {
            let is_user = msg.role.eq_ignore_ascii_case("user");
            Element::column([
                Element::text(format!("{} · {}", msg.role, msg.timestamp))
                    .text_xs()
                    .text_color(ColorToken::TextSecondary),
                Element::text(msg.content.clone()).text_sm(),
            ])
            .p_2()
            .bg(if is_user {
                ColorToken::Selected
            } else {
                ColorToken::Layer
            })
            .rounded_md()
            .key(format!("chat-{}", msg.id))
        })
        .collect();
    Element::scroll(rows)
        .gap_2()
        .p_2()
        .accessibility_label("Chat Messages")
        .theme(config.theme())
}

/// AI 提示词组合输入器模型（Fluent-Qt `PromptComposer` 对标）。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct PromptComposerModel {
    /// 多行草稿文本。
    draft: String,
    /// 已挂载附件名称列表。
    attachments: Vec<String>,
    /// 是否正在生成中（禁用重复提交）。
    sending: bool,
}

impl PromptComposerModel {
    /// 是否允许提交（非发送中且草稿或附件非空）。
    #[must_use]
    pub fn can_submit(&self) -> bool {
        !self.sending && (!self.draft.trim().is_empty() || !self.attachments.is_empty())
    }

    /// 消费草稿与附件并重置为空草稿。
    pub fn take_submission(&mut self) -> Option<(String, Vec<String>)> {
        if !self.can_submit() {
            return None;
        }
        let text = std::mem::take(&mut self.draft);
        let files = std::mem::take(&mut self.attachments);
        Some((text, files))
    }
}

/// 渲染 `PromptComposer`。
pub fn prompt_composer_view(
    model: &PromptComposerModel,
    config: &UiConfig,
    on_send: impl Fn() + 'static,
) -> Element {
    let mut send_btn = button_view(
        "Send",
        Variant::Primary,
        WidgetSize::Sm,
        BaseState::new(),
        config,
        on_send,
    );
    if !model.can_submit() {
        send_btn = send_btn.disabled(true);
    }
    Element::column([
        Element::text(if model.draft.is_empty() {
            String::from("Type a prompt...")
        } else {
            model.draft.clone()
        })
        .text_sm(),
        Element::row([
            Element::text(format!("{} attachment(s)", model.attachments.len())).text_xs(),
            send_btn,
        ])
        .justify_between()
        .items_center(),
    ])
    .p_2()
    .gap_2()
    .bg(ColorToken::Surface)
    .border_1(ColorToken::Stroke)
    .rounded_md()
    .theme(config.theme())
}

// =============================================================================
// 36–39. VideoPlayer / GifPlayer / ParticleView / SpatialView
// =============================================================================

/// 纯自绘视频播放器控件 UI 状态（遵循决策 A5/A6：内容面走 `VideoService`，UI 壳纯自绘）。
#[derive(Debug, Clone, PartialEq, apex_macros::Getter, apex_macros::AllArgsConstructor)]
pub struct VideoPlayerModel {
    /// 是否播放中。
    playing: bool,
    /// 当前位置（秒）。
    position_secs: f64,
    /// 总时长（秒）。
    duration_secs: f64,
    /// 音量（`0.0..=1.0`）。
    volume: f32,
    /// 是否静音。
    muted: bool,
    /// 是否全屏。
    fullscreen: bool,
    /// 是否显示控制栏。
    controls: bool,
}

impl Default for VideoPlayerModel {
    fn default() -> Self {
        Self {
            playing: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 1.0,
            muted: false,
            fullscreen: false,
            controls: true,
        }
    }
}

impl VideoPlayerModel {
    /// 跳转到指定时间位置（自动钳制在 `0..=duration`）。
    pub fn seek(&mut self, seconds: f64) {
        if seconds.is_finite() {
            self.position_secs = seconds.clamp(0.0, self.duration_secs.max(0.0));
        }
    }

    /// 设置音量（自动钳制在 `0.0..=1.0`）。
    pub fn set_volume(&mut self, vol: f32) {
        if vol.is_finite() {
            self.volume = vol.clamp(0.0, 1.0);
        }
    }
}

/// 渲染纯自绘 `VideoPlayer` 控件壳。
pub fn video_player_view(
    model: &VideoPlayerModel,
    frame_slot: Element,
    config: &UiConfig,
    on_toggle_play: impl Fn() + 'static,
    on_toggle_mute: impl Fn() + 'static,
) -> Element {
    let mut rows = vec![frame_slot];
    if model.controls {
        rows.push(
            Element::row([
                button_view(
                    if model.playing { "Pause" } else { "Play" },
                    Variant::Primary,
                    WidgetSize::Sm,
                    BaseState::new(),
                    config,
                    on_toggle_play,
                ),
                Element::text(format!(
                    "{:.1}s / {:.1}s",
                    model.position_secs, model.duration_secs
                ))
                .text_xs()
                .tabular_nums(),
                button_view(
                    if model.muted { "Unmute" } else { "Mute" },
                    Variant::Secondary,
                    WidgetSize::Sm,
                    BaseState::new(),
                    config,
                    on_toggle_mute,
                ),
            ])
            .p_2()
            .gap_2()
            .items_center()
            .bg(ColorToken::Layer),
        );
    }
    Element::column(rows)
        .bg(ColorToken::Surface)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .clip(true)
        .theme(config.theme())
}

/// 动图（GIF / Animated WebP）帧时钟状态机（隐藏自动暂停、`reduced_motion` 冻结首帧）。
#[derive(Debug, Clone, PartialEq, Eq, apex_macros::Getter, apex_macros::Setter)]
pub struct GifPlayerModel {
    /// 各帧持续时长（毫秒）。
    frame_delays_ms: Vec<u32>,
    /// 当前帧下标。
    current_frame: usize,
    /// 当前帧已累计时间（毫秒）。
    elapsed_ms: u32,
    /// 是否可见（隐藏时暂停推进以保证空闲 0 帧）。
    visible: bool,
    /// 是否启用减少动态效果（冻结首帧）。
    reduced_motion: bool,
}

impl GifPlayerModel {
    /// 用每帧延迟列表初始化播放时钟。
    #[must_use]
    pub fn new(frame_delays_ms: Vec<u32>) -> Self {
        Self {
            frame_delays_ms,
            current_frame: 0,
            elapsed_ms: 0,
            visible: true,
            reduced_motion: false,
        }
    }

    /// 推进帧时钟 `delta_ms`，返回帧下标是否发生变化。
    pub fn tick(&mut self, delta_ms: u32) -> bool {
        if self.frame_delays_ms.len() <= 1 || !self.visible {
            return false;
        }
        if self.reduced_motion {
            let changed = self.current_frame != 0;
            self.current_frame = 0;
            self.elapsed_ms = 0;
            return changed;
        }
        let delay = self.frame_delays_ms[self.current_frame].max(16);
        self.elapsed_ms = self.elapsed_ms.saturating_add(delta_ms);
        if self.elapsed_ms >= delay {
            self.elapsed_ms %= delay;
            self.current_frame = (self.current_frame + 1) % self.frame_delays_ms.len();
            return true;
        }
        false
    }
}

/// 渲染动图播放视图包装。
pub fn gif_player_view(model: &GifPlayerModel, frame_view: Element, config: &UiConfig) -> Element {
    Element::column([frame_view])
        .with_role(Role::Image)
        .accessibility_label(format!(
            "Animated image frame {}/{}",
            model.current_frame + 1,
            model.frame_delays_ms.len().max(1)
        ))
        .theme(config.theme())
}

/// 公开预算受限的粒子视图构造器（上限 1000 粒 + 确定性种子，对齐 §6.9.1(6)）。
pub fn particle_view(
    emitter: ParticleEmitter,
    max_particles: u32,
    seed: u64,
    burst: u32,
    width: f32,
    height: f32,
) -> Element {
    let clamped = max_particles.clamp(1, 1000);
    ParticleSystem::new(emitter, clamped, seed)
        .with_burst(burst.min(clamped))
        .view(width.max(16.0), height.max(16.0))
}

/// 公开 3D 空间相机与投影视图构造器（对齐 §6.9.1(6)）。
pub fn spatial_view(
    name: &str,
    camera: Camera3D,
    viewport: [f32; 2],
    config: &UiConfig,
) -> Element {
    SpatialScene::new(name, camera, viewport).view(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_source_outline_pips_flip_reorder_and_filelist_work() {
        let mut ds = DataListModel::new(vec!["a", "b"]);
        ds.push("c");
        assert_eq!(ds.row_count(), 3);
        assert_eq!(ds.row(2), Some(&"c"));

        let outline = OutlineModel::from_markdown("# Intro\n## Setup\n### Details");
        assert_eq!(outline.items.len(), 3);
        assert_eq!(outline.items[1].level, 2);

        let mut pips = PipsPagerModel {
            page_count: 4,
            current: 0,
        };
        pips.next();
        assert_eq!(pips.current, 1);
        pips.go_to(99);
        assert_eq!(pips.current, 3);

        let mut flip = FlipViewModel {
            total: 3,
            index: 2,
            loop_around: true,
        };
        flip.next();
        assert_eq!(flip.index, 0);

        let mut reorder = ReorderModel::new(vec!["x", "y", "z"]);
        reorder.toggle_grab(0);
        assert!(reorder.move_grabbed(1));
        assert_eq!(reorder.items, vec!["y", "x", "z"]);
        assert!(reorder.last_announcement.is_some());

        let mut files = FileListModel {
            entries: vec![
                FileEntry {
                    name: String::from("b.txt"),
                    size_bytes: 20,
                    is_dir: false,
                    modified_unix: 2,
                },
                FileEntry {
                    name: String::from("src"),
                    size_bytes: 0,
                    is_dir: true,
                    modified_unix: 1,
                },
            ],
            ..FileListModel::default()
        };
        files.sort_by(FileSortColumn::Name, true);
        assert!(files.entries[0].is_dir);
    }

    #[test]
    fn feedback_chat_prompt_video_gif_and_meter_contracts_work() {
        let cfg = UiConfig::default();
        let meter = MeterSpec {
            label: String::from("CPU"),
            value: 92.0,
            min: 0.0,
            max: 100.0,
            warning_threshold: 0.7,
            danger_threshold: 0.9,
        };
        assert_eq!(meter.tone_token(), ColorToken::Danger);
        let _ = meter_view(&meter, 120.0, &cfg);
        let _ = progress_ring_view(
            ProgressRing {
                ratio: Some(0.5),
                size: 32.0,
                stroke: 3.0,
                reduced_motion: true,
            },
            &cfg,
        );
        let _ = shimmer_view(120.0, 16.0, true, &cfg);

        let mut chat = ChatListModel::default();
        chat.push(ChatMessage {
            id: 1,
            role: String::from("assistant"),
            content: String::from("Hello"),
            timestamp: String::from("12:00"),
        });
        assert!(chat.append_stream_chunk(1, " Apex"));
        assert_eq!(chat.messages[0].content, "Hello Apex");

        let mut prompt = PromptComposerModel {
            draft: String::from("Explain LIS"),
            attachments: vec![String::from("spec.md")],
            sending: false,
        };
        assert!(prompt.can_submit());
        let sub = prompt.take_submission();
        assert_eq!(
            sub,
            Some((String::from("Explain LIS"), vec![String::from("spec.md")]))
        );
        assert!(!prompt.can_submit());

        let mut video = VideoPlayerModel {
            duration_secs: 60.0,
            ..VideoPlayerModel::default()
        };
        video.seek(999.0);
        assert!((video.position_secs - 60.0).abs() < 1e-6);

        let mut gif = GifPlayerModel::new(vec![100, 100, 100]);
        assert!(gif.tick(100));
        assert_eq!(gif.current_frame, 1);
        gif.visible = false;
        assert!(!gif.tick(200));
        gif.visible = true;
        gif.reduced_motion = true;
        assert!(gif.tick(100));
        assert_eq!(gif.current_frame, 0);
    }
}
