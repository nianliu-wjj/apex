//! shadcn/ui 组合控件补齐（`CREMA-PARITY.md` & `REQ-STYLE-002`）：
//! - [`dropdown_menu_tree_view`]：多级级联下拉子菜单；
//! - [`command_palette_nested`]：支持多级子页面栈与面包屑返回的嵌套命令面板；
//! - [`navigation_menu_view`]：带激活指示器与下拉内容面板的水平导航菜单。

use std::rc::Rc;

use crate::components::tw::TailwindStyle as _;
use crate::components::widgets::{BaseState, Variant, WidgetSize, button_view};
use crate::components::{ColorToken, Element, Role, UiConfig};

/// 级联下拉菜单的一个树节点（叶子项或含子菜单的分支项）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropdownMenuNode {
    id: String,
    label: String,
    shortcut: Option<String>,
    disabled: bool,
    children: Vec<Self>,
}

impl DropdownMenuNode {
    /// 创建一个叶子菜单项。
    #[must_use]
    pub fn leaf(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            shortcut: None,
            disabled: false,
            children: Vec::new(),
        }
    }

    /// 创建一个带子菜单列表的分支项。
    #[must_use]
    pub fn submenu(id: impl Into<String>, label: impl Into<String>, children: Vec<Self>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            shortcut: None,
            disabled: false,
            children,
        }
    }

    /// 附加快捷键提示文本（如 `"Ctrl+S"`）。
    #[must_use]
    pub fn with_shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// 设置禁用态。
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 菜单项 ID。
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 菜单项显示标签。
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// 子菜单切片。
    #[must_use]
    pub fn children(&self) -> &[Self] {
        &self.children
    }
}

/// 渲染支持多级展开路径的级联下拉菜单树（`dropdown_menu_tree_view`）。
///
/// `open_path` 表示当前展开的各级分支 ID 序列；点击叶子项触发 `on_select(id)`，
/// 点击分支项触发 `on_open_path(next_path)` 展开对应下级面板。
pub fn dropdown_menu_tree_view(
    nodes: &[DropdownMenuNode],
    open_path: &[String],
    config: &UiConfig,
    on_select: impl Fn(String) + 'static,
    on_open_path: impl Fn(Vec<String>) + 'static,
) -> Element {
    let on_select = Rc::new(on_select);
    let on_open_path = Rc::new(on_open_path);
    let mut columns: Vec<Element> = Vec::new();
    let mut current_nodes = nodes;
    let mut prefix: Vec<String> = Vec::new();

    for depth in 0..=open_path.len() {
        let active_id = open_path.get(depth).map(String::as_str);
        let mut items: Vec<Element> = Vec::with_capacity(current_nodes.len());
        let mut next_nodes: Option<&[DropdownMenuNode]> = None;

        for node in current_nodes {
            let is_branch = !node.children.is_empty();
            let is_open = active_id == Some(node.id.as_str());
            if is_open && is_branch {
                next_nodes = Some(&node.children);
            }
            let mut text = node.label.clone();
            if let Some(sc) = &node.shortcut {
                text.push_str(&format!("  [{sc}]"));
            }
            if is_branch {
                text.push_str("  ▸");
            }
            let id_owned = node.id.clone();
            let prefix_clone = prefix.clone();
            let select_cb = Rc::clone(&on_select);
            let open_cb = Rc::clone(&on_open_path);
            let btn = button_view(
                text,
                if is_open {
                    Variant::Primary
                } else {
                    Variant::Ghost
                },
                WidgetSize::Sm,
                BaseState::new()
                    .with_disabled(node.disabled)
                    .with_selected(is_open),
                config,
                move || {
                    if is_branch {
                        let mut next = prefix_clone.clone();
                        next.push(id_owned.clone());
                        open_cb(next);
                    } else {
                        select_cb(id_owned.clone());
                    }
                },
            )
            .with_role(Role::MenuItem)
            .key(format!("dd-{depth}-{}", node.id));
            items.push(btn);
        }

        columns.push(
            Element::column(items)
                .padding(6.0)
                .gap(4.0)
                .radius(6.0)
                .background_token(ColorToken::Overlay)
                .border_width(1.0, config.theme().color(ColorToken::Stroke))
                .with_role(Role::Menu)
                .key(format!("dd-col-{depth}")),
        );

        if let (Some(id), Some(children)) = (active_id, next_nodes) {
            prefix.push(id.to_owned());
            current_nodes = children;
        } else {
            break;
        }
    }

    Element::row(columns)
        .gap(4.0)
        .theme(config.theme())
        .direction(config.direction())
}

/// 嵌套命令面板中的单条命令或子页面入口。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPaletteEntry {
    id: String,
    label: String,
    target_page: Option<String>,
    shortcut: Option<String>,
}

impl CommandPaletteEntry {
    /// 创建一个直接执行的命令项。
    #[must_use]
    pub fn command(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            target_page: None,
            shortcut: None,
        }
    }

    /// 创建一个进入下级子页面的导航项。
    #[must_use]
    pub fn page_link(
        id: impl Into<String>,
        label: impl Into<String>,
        target_page: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            target_page: Some(target_page.into()),
            shortcut: None,
        }
    }

    /// 附加快捷键提示。
    #[must_use]
    pub fn with_shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// 命令项 ID。
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 命令显示标签。
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// 目标子页面 ID（若为 `Some` 则钻入该页面）。
    #[must_use]
    pub fn target_page(&self) -> Option<&str> {
        self.target_page.as_deref()
    }
}

/// 命令面板的一页定义。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPalettePage {
    id: String,
    title: String,
    entries: Vec<CommandPaletteEntry>,
}

impl CommandPalettePage {
    /// 构造一个命令面板页面。
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        entries: Vec<CommandPaletteEntry>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            entries,
        }
    }

    /// 页面 ID。
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 页面标题。
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// 页面包含的命令项列表。
    #[must_use]
    pub fn entries(&self) -> &[CommandPaletteEntry] {
        &self.entries
    }
}

/// 支持嵌套子页面栈与关键字搜索的命令面板状态模型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPaletteNestedState {
    pages: Vec<CommandPalettePage>,
    page_stack: Vec<String>,
    query: String,
}

impl CommandPaletteNestedState {
    /// 以页面集合构造嵌套命令面板状态，默认位于首页。
    #[must_use]
    pub fn new(pages: Vec<CommandPalettePage>) -> Self {
        let initial = pages
            .first()
            .map(|p| vec![p.id.clone()])
            .unwrap_or_default();
        Self {
            pages,
            page_stack: initial,
            query: String::new(),
        }
    }

    /// 推入子页面并清空当前搜索词。
    pub fn push_page(&mut self, page_id: impl Into<String>) -> bool {
        let target = page_id.into();
        if self.pages.iter().any(|p| p.id == target) {
            self.page_stack.push(target);
            self.query.clear();
            return true;
        }
        false
    }

    /// 弹出当前子页面返回上一级（已在根页时返回 `false`）。
    pub fn pop_page(&mut self) -> bool {
        if self.page_stack.len() > 1 {
            self.page_stack.pop();
            self.query.clear();
            return true;
        }
        false
    }

    /// 更新当前搜索过滤词。
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
    }

    /// 当前搜索词。
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// 当前页面栈深度（`>= 1` 表示处于根页或子页）。
    #[must_use]
    pub fn depth(&self) -> usize {
        self.page_stack.len()
    }

    /// 返回当前活动页面。
    #[must_use]
    pub fn active_page(&self) -> Option<&CommandPalettePage> {
        let active_id = self.page_stack.last()?;
        self.pages.iter().find(|p| p.id == *active_id)
    }

    /// 返回按当前 `query` 大小写不敏感过滤后的命令条目列表。
    #[must_use]
    pub fn filtered_entries(&self) -> Vec<&CommandPaletteEntry> {
        let Some(page) = self.active_page() else {
            return Vec::new();
        };
        let q = self.query.trim().to_ascii_lowercase();
        page.entries
            .iter()
            .filter(|e| q.is_empty() || e.label.to_ascii_lowercase().contains(&q))
            .collect()
    }
}

/// 渲染支持嵌套页面栈、面包屑返回与实时搜索过滤的命令面板（`command_palette_nested`）。
pub fn command_palette_nested(
    state: &CommandPaletteNestedState,
    config: &UiConfig,
    on_query: impl Fn(String) + 'static,
    on_back: impl Fn() + 'static,
    on_push_page: impl Fn(String) + 'static,
    on_run: impl Fn(String) + 'static,
) -> Element {
    let on_push = Rc::new(on_push_page);
    let on_run = Rc::new(on_run);
    let mut rows: Vec<Element> = Vec::new();

    // 顶部面包屑与返回按钮
    let title = state
        .active_page()
        .map_or_else(|| String::from("Commands"), |p| p.title.clone());
    let mut header_els = Vec::new();
    if state.depth() > 1 {
        header_els.push(
            button_view(
                format!("← {}", config.text_resolved("back")),
                Variant::Ghost,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_back,
            )
            .key("cp-back"),
        );
    }
    header_els.push(Element::text(title).foreground_token(ColorToken::Text));
    rows.push(Element::row(header_els).gap(8.0));

    // 真实搜索输入框
    rows.push(
        Element::text_input(
            config.text_resolved("search_placeholder"),
            Rc::<str>::from(state.query()),
            on_query,
        )
        .height(36.0)
        .theme(config.theme())
        .key("cp-search"),
    );

    let matches = state.filtered_entries();
    if matches.is_empty() {
        rows.push(
            Element::text(config.text_resolved("no_results"))
                .foreground_token(ColorToken::TextSecondary),
        );
    } else {
        for entry in matches {
            let mut label = entry.label.clone();
            if let Some(sc) = &entry.shortcut {
                label.push_str(&format!("  [{sc}]"));
            }
            if entry.target_page.is_some() {
                label.push_str("  →");
            }
            let target_page = entry.target_page.clone();
            let id = entry.id.clone();
            let push_cb = Rc::clone(&on_push);
            let run_cb = Rc::clone(&on_run);
            rows.push(
                button_view(
                    label,
                    Variant::Ghost,
                    WidgetSize::Sm,
                    BaseState::new(),
                    config,
                    move || {
                        if let Some(page_id) = &target_page {
                            push_cb(page_id.clone());
                        } else {
                            run_cb(id.clone());
                        }
                    },
                )
                .with_role(Role::MenuItem)
                .key(format!("cp-item-{}", entry.id)),
            );
        }
    }

    Element::column(rows)
        .padding(12.0)
        .gap(8.0)
        .radius(8.0)
        .background_token(ColorToken::Overlay)
        .border_width(1.0, config.theme().color(ColorToken::Stroke))
        .with_role(Role::Dialog)
        .theme(config.theme())
        .direction(config.direction())
}

/// 水平导航菜单项（支持携带展开后的描述卡片/子链接摘要）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationMenuItem {
    id: String,
    label: String,
    summary: String,
    disabled: bool,
}

impl NavigationMenuItem {
    /// 构造导航菜单项。
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        summary: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            summary: summary.into(),
            disabled: false,
        }
    }

    /// 设置禁用态。
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 菜单项 ID。
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 菜单项标签。
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// 下拉内容区摘要说明。
    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }
}

/// 渲染带激活下划线指示器与内容展开面板的水平导航菜单（`navigation_menu_view`）。
pub fn navigation_menu_view(
    items: &[NavigationMenuItem],
    active_id: Option<&str>,
    config: &UiConfig,
    on_select: impl Fn(String) + 'static,
) -> Element {
    let on_select = Rc::new(on_select);
    let mut triggers: Vec<Element> = Vec::with_capacity(items.len());
    let mut active_summary: Option<(&str, &str)> = None;

    for item in items {
        let selected = active_id == Some(item.id.as_str());
        if selected {
            active_summary = Some((item.label.as_str(), item.summary.as_str()));
        }
        let id = item.id.clone();
        let cb = Rc::clone(&on_select);
        let indicator = Element::column([])
            .height(2.0)
            .background_token(if selected {
                ColorToken::Action
            } else {
                ColorToken::Canvas
            });
        triggers.push(
            Element::column([
                button_view(
                    item.label.clone(),
                    if selected {
                        Variant::Secondary
                    } else {
                        Variant::Ghost
                    },
                    WidgetSize::Sm,
                    BaseState::new()
                        .with_disabled(item.disabled)
                        .with_selected(selected),
                    config,
                    move || cb(id.clone()),
                ),
                indicator,
            ])
            .gap(2.0)
            .key(format!("navmenu-{}", item.id)),
        );
    }

    let mut stack = vec![Element::row(triggers).gap(8.0).with_role(Role::Group)];
    if let Some((title, summary)) = active_summary
        && !summary.is_empty()
    {
        stack.push(
            Element::column([
                Element::text(title.to_owned()).foreground_token(ColorToken::Text),
                Element::text(summary.to_owned()).foreground_token(ColorToken::TextSecondary),
            ])
            .padding(10.0)
            .gap(4.0)
            .radius(6.0)
            .background_token(ColorToken::Overlay)
            .border_width(1.0, config.theme().color(ColorToken::Stroke))
            .key("navmenu-panel"),
        );
    }

    Element::column(stack)
        .gap(6.0)
        .theme(config.theme())
        .direction(config.direction())
}
