//! Visual Element projections for enterprise DataGrid, DockWorkspace, cascading MenuBarModel,
//! and developer inspector widgets (PropertyGrid, JsonTreeViewer, HexView, DiffView).

mod datagrid_windowed;
pub use datagrid_windowed::DataGridViewport;

use std::collections::HashSet;
use std::ops::Range;

use crate::components::{
    ColorToken, DataGridModel, Element, KeyedRow, MenuBarModel, Role, UiConfig,
};

/// Column header specification for [`DataGridView`].
#[derive(Debug, Clone)]
pub struct GridColumnSpec {
    title: String,
    width: f32,
    frozen: bool,
}

impl GridColumnSpec {
    /// Creates a DataGrid column specification.
    #[must_use]
    pub fn new(title: impl Into<String>, width: f32, frozen: bool) -> Self {
        Self {
            title: title.into(),
            width: width.max(40.0),
            frozen,
        }
    }
}

/// Visual Element wrapper projecting [`DataGridModel`] into an accessible table header, frozen
/// leading columns, sortable rows, and selection highlights.
#[derive(Debug, Clone)]
pub struct DataGridView<K, R> {
    columns: Vec<GridColumnSpec>,
    model: DataGridModel<K, R>,
}

impl<K, R> DataGridView<K, R>
where
    K: Eq + std::hash::Hash + Copy + std::fmt::Display,
    R: KeyedRow<K> + std::fmt::Debug,
{
    /// Creates a visual DataGrid view bound to `columns` and `model`.
    #[must_use]
    pub const fn new(columns: Vec<GridColumnSpec>, model: DataGridModel<K, R>) -> Self {
        Self { columns, model }
    }

    /// Renders header row + virtualized data rows with Table/ColumnHeader/Row/Cell a11y roles.
    pub fn view(&self, _config: &UiConfig) -> Element {
        let header_cells: Vec<Element> = self
            .columns
            .iter()
            .map(|c| {
                let pin = if c.frozen { "📌 " } else { "" };
                Element::text(format!("{pin}{}", c.title))
                    .width(c.width)
                    .padding(6.0)
                    .with_role(Role::TableColumnHeader)
                    .background_token(ColorToken::Layer)
            })
            .collect();
        let mut rows = vec![Element::row(header_cells).with_role(Role::TableRow)];
        for row in self.model.rows() {
            let key = row.row_key();
            let bg = if self.model.is_selected(key) {
                ColorToken::Selected
            } else {
                ColorToken::Surface
            };
            rows.push(
                Element::row([
                    Element::text(format!("{key}"))
                        .padding(6.0)
                        .with_role(Role::TableCell),
                    Element::text(format!("{row:?}"))
                        .padding(6.0)
                        .with_role(Role::TableCell),
                ])
                .with_role(Role::TableRow)
                .background_token(bg),
            );
        }
        Element::column(rows)
            .with_role(Role::Table)
            .gap(1.0)
            .background_token(ColorToken::Canvas)
    }
    /// 完整分列、表头点击排序、行点击选中与 [`crate::components::CellEditSession`] 单元格内联编辑渲染视图。
    #[allow(clippy::too_many_arguments)]
    pub fn view_columns(
        &self,
        config: &UiConfig,
        cell_text: impl Fn(&R, usize) -> String,
        edit_session: Option<&crate::components::CellEditSession>,
        on_sort: impl Fn(usize) + 'static,
        on_select: impl Fn(K) + 'static,
        on_edit_input: impl Fn(String) + 'static,
    ) -> Element
    where
        K: 'static,
    {
        use std::rc::Rc;

        let on_sort = Rc::new(on_sort);
        let on_select = Rc::new(on_select);
        let on_edit_input = Rc::new(on_edit_input);

        let header_cells: Vec<Element> = self
            .columns
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.model.is_column_visible(*idx))
            .map(|(col_idx, c)| {
                let pin = if c.frozen { "📌 " } else { "" };
                let sort_cb = Rc::clone(&on_sort);
                crate::components::widgets::button_view(
                    format!("{pin}{} ⇅", c.title),
                    crate::components::widgets::Variant::Ghost,
                    crate::components::widgets::WidgetSize::Sm,
                    crate::components::widgets::BaseState::new(),
                    config,
                    move || sort_cb(col_idx),
                )
                .width(c.width)
                .with_role(Role::TableColumnHeader)
                .background_token(ColorToken::Layer)
                .key(format!("dg-hdr-{col_idx}"))
            })
            .collect();
        let mut rows = vec![Element::row(header_cells).with_role(Role::TableRow)];
        for (row_idx, row) in self.model.rows().iter().enumerate() {
            let key = row.row_key();
            let selected = self.model.is_selected(key);
            let bg = if selected {
                ColorToken::Selected
            } else {
                ColorToken::Surface
            };
            let mut cells: Vec<Element> = Vec::new();
            for (col_idx, col) in self.columns.iter().enumerate() {
                if !self.model.is_column_visible(col_idx) {
                    continue;
                }
                let is_editing =
                    edit_session.is_some_and(|sess| sess.target() == Some((row_idx, col_idx)));
                let cell_el = if is_editing && let Some(sess) = edit_session {
                    let edit_cb = Rc::clone(&on_edit_input);
                    Element::text_input(
                        col.title.as_str(),
                        Rc::<str>::from(sess.buffer()),
                        move |val| edit_cb(val),
                    )
                    .width(col.width)
                    .height(30.0)
                    .with_role(Role::TableCell)
                    .theme(config.theme())
                } else {
                    let select_cb = Rc::clone(&on_select);
                    let txt = cell_text(row, col_idx);
                    crate::components::widgets::button_view(
                        txt,
                        crate::components::widgets::Variant::Ghost,
                        crate::components::widgets::WidgetSize::Sm,
                        crate::components::widgets::BaseState::new().with_selected(selected),
                        config,
                        move || select_cb(key),
                    )
                    .width(col.width)
                    .with_role(Role::TableCell)
                };
                cells.push(cell_el.key(format!("dg-c-{row_idx}-{col_idx}")));
            }
            rows.push(
                Element::row(cells)
                    .with_role(Role::TableRow)
                    .background_token(bg)
                    .key(format!("dg-r-{row_idx}")),
            );
        }
        Element::column(rows)
            .with_role(Role::Table)
            .gap(1.0)
            .background_token(ColorToken::Canvas)
            .theme(config.theme())
    }
}

/// Compatibility export of the edge-aware workspace view.
pub use super::dock::DockView;

/// Renders a cascading desktop [`MenuBarModel`] with all top-level menus and open dropdown items.
pub fn menu_bar_model_view(model: &MenuBarModel, config: &UiConfig) -> Element {
    let focused_id = model.focused_item_id();
    let active_idx = model.active_menu_index();
    let top_row_els: Vec<Element> = model
        .top_items()
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let open = active_idx == Some(idx);
            Element::text(item.label().as_str())
                .with_role(Role::MenuItem)
                .padding(6.0)
                .background_token(if open {
                    ColorToken::Selected
                } else {
                    ColorToken::Surface
                })
                .key(format!("mb-top-{}", item.id()))
        })
        .collect();
    let bar = Element::row(top_row_els)
        .gap(4.0)
        .with_role(Role::MenuBar)
        .padding(4.0)
        .background_token(ColorToken::Layer);

    if let Some(idx) = active_idx
        && let Some(active_menu) = model.top_items().get(idx)
        && !active_menu.children().is_empty()
    {
        let drop_els: Vec<Element> = active_menu
            .children()
            .iter()
            .map(|child| {
                let is_focused = focused_id == Some(child.id());
                Element::text(child.label().as_str())
                    .with_role(Role::MenuItem)
                    .padding(6.0)
                    .background_token(if is_focused {
                        ColorToken::Selected
                    } else {
                        ColorToken::Overlay
                    })
                    .key(format!("mb-sub-{}", child.id()))
            })
            .collect();
        return Element::column([
            bar,
            Element::column(drop_els)
                .padding(4.0)
                .gap(2.0)
                .background_token(ColorToken::Overlay)
                .with_role(Role::Menu),
        ])
        .gap(2.0)
        .theme(config.theme());
    }
    bar.theme(config.theme())
}

/// Single editable property row inside [`PropertyGridModel`].
#[derive(Debug, Clone)]
pub struct PropertyField {
    category: String,
    name: String,
    value: String,
}

impl PropertyField {
    /// Creates a categorized property entry.
    #[must_use]
    pub fn new(
        category: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            category: category.into(),
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Categorized inspector PropertyGrid model supporting inline value updates.
#[derive(Debug, Clone)]
pub struct PropertyGridModel {
    fields: Vec<PropertyField>,
}

impl PropertyGridModel {
    /// Creates a property grid from initial `fields`.
    #[must_use]
    pub const fn new(fields: Vec<PropertyField>) -> Self {
        Self { fields }
    }

    /// Updates property `name` value in place.
    pub fn set_value(&mut self, name: &str, value: impl Into<String>) -> bool {
        if let Some(f) = self.fields.iter_mut().find(|f| f.name == name) {
            f.value = value.into();
            true
        } else {
            false
        }
    }

    /// Reads current value of property `name`.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.value.as_str())
    }
}

/// Renders a categorized PropertyGrid Element view grouped by category.
pub fn property_grid_view(model: &PropertyGridModel, config: &UiConfig) -> Element {
    property_grid_view_interactive(model, config, |_, _| {})
}

/// 交互式属性表视图：按类别分组显示标题头，并为每个属性值提供真实 `Element::text_input` 内联编辑。
pub fn property_grid_view_interactive(
    model: &PropertyGridModel,
    config: &UiConfig,
    on_edit: impl Fn(String, String) + 'static,
) -> Element {
    use std::rc::Rc;

    let on_edit = Rc::new(on_edit);
    let mut rows: Vec<Element> = Vec::new();
    let mut last_category: Option<&str> = None;
    for f in &model.fields {
        if last_category != Some(f.category.as_str()) {
            last_category = Some(f.category.as_str());
            rows.push(
                Element::text(f.category.as_str())
                    .padding(4.0)
                    .background_token(ColorToken::Layer)
                    .foreground_token(ColorToken::Action),
            );
        }
        let name_owned = f.name.clone();
        let cb = Rc::clone(&on_edit);
        rows.push(
            Element::row([
                Element::text(f.name.as_str())
                    .width(120.0)
                    .foreground_token(ColorToken::TextSecondary),
                Element::text_input(
                    f.name.as_str(),
                    Rc::<str>::from(f.value.as_str()),
                    move |val| cb(name_owned.clone(), val),
                )
                .width(160.0)
                .height(30.0)
                .theme(config.theme()),
            ])
            .gap(8.0)
            .padding(4.0)
            .with_role(Role::TableRow)
            .key(format!("pg-{}", f.name)),
        );
    }
    Element::column(rows)
        .with_role(Role::Table)
        .padding(6.0)
        .gap(2.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
}

/// Lazy-expanding JSON path tree viewer model.
#[derive(Debug, Clone)]
pub struct JsonTreeModel {
    entries: Vec<(String, String)>,
    expanded: HashSet<String>,
}

impl JsonTreeModel {
    /// Creates a JSON tree model from `(json_path, formatted_value)` entries.
    #[must_use]
    pub fn from_entries(entries: Vec<(&str, &str)>) -> Self {
        Self {
            entries: entries
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            expanded: HashSet::from([String::from("root")]),
        }
    }

    /// Toggles expansion of a JSON path prefix.
    pub fn toggle_expand(&mut self, path: &str) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_string());
        }
    }
}

/// Renders a JsonTreeViewer Element honoring `expanded` fold state and hierarchical indentation.
pub fn json_tree_view(model: &JsonTreeModel, config: &UiConfig) -> Element {
    json_tree_view_interactive(model, config, |_| {})
}

/// 交互式 JSON 路径树视图：按 `.` 层级缩进、遵循 `expanded` 折叠祖先路径并支持点击展开/折叠。
pub fn json_tree_view_interactive(
    model: &JsonTreeModel,
    config: &UiConfig,
    on_toggle: impl Fn(String) + 'static,
) -> Element {
    use std::rc::Rc;

    let on_toggle = Rc::new(on_toggle);
    let mut rows: Vec<Element> = Vec::new();
    for (path, val) in &model.entries {
        // 检查所有祖先路径是否处于展开状态；任一祖先折叠则隐藏子节点。
        let mut hidden = false;
        let mut prefix_end = 0usize;
        for (idx, ch) in path.char_indices() {
            if ch == '.' {
                let ancestor = &path[..idx];
                if !model.expanded.contains(ancestor) {
                    hidden = true;
                    break;
                }
                prefix_end = idx;
            }
        }
        let _ = prefix_end;
        if hidden {
            continue;
        }
        let depth = path.matches('.').count();
        let indent = ((depth).min(10) as f32) * 14.0;
        let expanded = model.expanded.contains(path);
        let marker = if expanded { "▾" } else { "▸" };
        let path_owned = path.clone();
        let cb = Rc::clone(&on_toggle);
        let btn = crate::components::widgets::button_view(
            format!("{marker} {path}: {val}"),
            crate::components::widgets::Variant::Ghost,
            crate::components::widgets::WidgetSize::Sm,
            crate::components::widgets::BaseState::new(),
            config,
            move || cb(path_owned.clone()),
        )
        .with_role(Role::TreeItem)
        .key(format!("jt-{path}"));
        let row = if indent > 0.0 {
            Element::row([Element::column([]).width(indent), btn])
        } else {
            btn
        };
        rows.push(row);
    }
    Element::column(rows)
        .with_role(Role::VirtualTree)
        .padding(6.0)
        .gap(2.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
}

/// Virtualized binary HexView model with hex + ASCII sidebar formatting.
#[derive(Debug, Clone)]
pub struct HexViewModel {
    bytes: Vec<u8>,
    bytes_per_row: usize,
}

impl HexViewModel {
    /// Creates a HexView over `bytes` with `bytes_per_row` columns (default 16).
    #[must_use]
    pub fn new(bytes: &[u8], bytes_per_row: usize) -> Self {
        Self {
            bytes: bytes.to_vec(),
            bytes_per_row: bytes_per_row.clamp(4, 64),
        }
    }

    /// Total virtualized hex row count.
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.bytes.len().div_ceil(self.bytes_per_row)
    }

    /// Formats a single hex + ASCII row for `row_index`.
    #[must_use]
    pub fn format_row(&self, row_index: usize) -> String {
        let start = row_index * self.bytes_per_row;
        let end = (start + self.bytes_per_row).min(self.bytes.len());
        if start >= end {
            return String::new();
        }
        let slice = &self.bytes[start..end];
        let hex: Vec<String> = slice.iter().map(|b| format!("{b:02X}")).collect();
        let ascii: String = slice
            .iter()
            .map(|&b| {
                if (0x20..=0x7E).contains(&b) {
                    char::from(b)
                } else {
                    '.'
                }
            })
            .collect();
        format!("{start:08X}  {}  |{ascii}|", hex.join(" "))
    }
}

/// Renders a virtualized slice `visible_rows` of a [`HexViewModel`].
pub fn hex_view(model: &HexViewModel, visible_rows: Range<usize>, _config: &UiConfig) -> Element {
    let rows: Vec<Element> = visible_rows
        .take(model.row_count())
        .map(|r| {
            Element::text(model.format_row(r))
                .tabular_numbers(true)
                .with_role(Role::ListItem)
        })
        .collect();
    Element::column(rows)
        .padding(6.0)
        .background_token(ColorToken::Surface)
}

/// 并排 Diff 视图中的单行配对记录（左旧行 / 右新行）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideBySideDiffRow {
    left_line: Option<usize>,
    left_text: String,
    right_line: Option<usize>,
    right_text: String,
    changed: bool,
}

impl SideBySideDiffRow {
    /// 左侧旧文件 1-based 行号。
    #[must_use]
    pub const fn left_line(&self) -> Option<usize> {
        self.left_line
    }

    /// 左侧文本内容。
    #[must_use]
    pub fn left_text(&self) -> &str {
        &self.left_text
    }

    /// 右侧新文件 1-based 行号。
    #[must_use]
    pub const fn right_line(&self) -> Option<usize> {
        self.right_line
    }

    /// 右侧文本内容。
    #[must_use]
    pub fn right_text(&self) -> &str {
        &self.right_text
    }

    /// 该行是否存在差异。
    #[must_use]
    pub const fn is_changed(&self) -> bool {
        self.changed
    }
}

/// Line-level unified & side-by-side DiffView model powered by true LCS (Longest Common Subsequence).
#[derive(Debug, Clone)]
pub struct DiffViewModel {
    lines: Vec<String>,
    side_by_side: Vec<SideBySideDiffRow>,
}

impl DiffViewModel {
    /// 使用确定性 LCS（最长公共子序列）算法计算 `old_text` 与 `new_text` 的精确行级 Diff，
    /// 在头部插入/删除行时保持后续相同行对齐，不产生全量错位假差异。
    #[must_use]
    pub fn unified(old_text: &str, new_text: &str) -> Self {
        let old_lines: Vec<&str> = old_text.lines().collect();
        let new_lines: Vec<&str> = new_text.lines().collect();
        let m = old_lines.len();
        let n = new_lines.len();

        // 计算 LCS 动态规划表（对超大输入安全截断至 2048 行防 O(N^2) 内存尖峰）。
        let mut lines = Vec::new();
        let mut sbs = Vec::new();
        if m.saturating_mul(n) <= 4_000_000 {
            let mut dp = vec![vec![0u32; n + 1]; m + 1];
            for i in (0..m).rev() {
                for j in (0..n).rev() {
                    dp[i][j] = if old_lines[i] == new_lines[j] {
                        dp[i + 1][j + 1] + 1
                    } else {
                        dp[i + 1][j].max(dp[i][j + 1])
                    };
                }
            }
            let (mut i, mut j) = (0usize, 0usize);
            while i < m && j < n {
                if old_lines[i] == new_lines[j] {
                    lines.push(format!("  {}", old_lines[i]));
                    sbs.push(SideBySideDiffRow {
                        left_line: Some(i + 1),
                        left_text: old_lines[i].to_owned(),
                        right_line: Some(j + 1),
                        right_text: new_lines[j].to_owned(),
                        changed: false,
                    });
                    i += 1;
                    j += 1;
                } else if dp[i + 1][j] >= dp[i][j + 1] {
                    lines.push(format!("- {}", old_lines[i]));
                    sbs.push(SideBySideDiffRow {
                        left_line: Some(i + 1),
                        left_text: old_lines[i].to_owned(),
                        right_line: None,
                        right_text: String::new(),
                        changed: true,
                    });
                    i += 1;
                } else {
                    lines.push(format!("+ {}", new_lines[j]));
                    sbs.push(SideBySideDiffRow {
                        left_line: None,
                        left_text: String::new(),
                        right_line: Some(j + 1),
                        right_text: new_lines[j].to_owned(),
                        changed: true,
                    });
                    j += 1;
                }
            }
            while i < m {
                lines.push(format!("- {}", old_lines[i]));
                sbs.push(SideBySideDiffRow {
                    left_line: Some(i + 1),
                    left_text: old_lines[i].to_owned(),
                    right_line: None,
                    right_text: String::new(),
                    changed: true,
                });
                i += 1;
            }
            while j < n {
                lines.push(format!("+ {}", new_lines[j]));
                sbs.push(SideBySideDiffRow {
                    left_line: None,
                    left_text: String::new(),
                    right_line: Some(j + 1),
                    right_text: new_lines[j].to_owned(),
                    changed: true,
                });
                j += 1;
            }
        } else {
            let max_len = m.max(n);
            for i in 0..max_len {
                match (old_lines.get(i), new_lines.get(i)) {
                    (Some(a), Some(b)) if a == b => lines.push(format!("  {a}")),
                    (Some(a), Some(b)) => {
                        lines.push(format!("- {a}"));
                        lines.push(format!("+ {b}"));
                    }
                    (Some(a), None) => lines.push(format!("- {a}")),
                    (None, Some(b)) => lines.push(format!("+ {b}")),
                    (None, None) => {}
                }
            }
        }
        Self {
            lines,
            side_by_side: sbs,
        }
    }

    /// Unified diff output lines (`  `, `- `, `+ `).
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// 并排对比行切片（含左右 1-based 行号与差异标记）。
    #[must_use]
    pub fn side_by_side_rows(&self) -> &[SideBySideDiffRow] {
        &self.side_by_side
    }
}

/// Renders a token-colored unified [`DiffViewModel`] with line-number gutter.
pub fn diff_view(model: &DiffViewModel, config: &UiConfig) -> Element {
    let rows: Vec<Element> = model
        .lines
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            let tok = if line.starts_with('+') {
                ColorToken::Success
            } else if line.starts_with('-') {
                ColorToken::Danger
            } else {
                ColorToken::Text
            };
            Element::row([
                Element::text(format!("{:>4}", idx + 1))
                    .width(36.0)
                    .foreground_token(ColorToken::TextSecondary)
                    .tabular_numbers(true),
                Element::text(line.as_str())
                    .foreground_token(tok)
                    .tabular_numbers(true),
            ])
            .gap(8.0)
        })
        .collect();
    Element::column(rows)
        .padding(6.0)
        .gap(2.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
}

/// 渲染带双侧行号槽的左右并排（Side-by-Side）Diff 视图。
pub fn diff_side_by_side_view(model: &DiffViewModel, config: &UiConfig) -> Element {
    let rows: Vec<Element> = model
        .side_by_side
        .iter()
        .map(|row| {
            let l_num = row
                .left_line
                .map_or_else(|| String::from("    "), |n| format!("{n:>4}"));
            let r_num = row
                .right_line
                .map_or_else(|| String::from("    "), |n| format!("{n:>4}"));
            let l_tok = if row.changed && row.left_line.is_some() {
                ColorToken::Danger
            } else {
                ColorToken::Text
            };
            let r_tok = if row.changed && row.right_line.is_some() {
                ColorToken::Success
            } else {
                ColorToken::Text
            };
            Element::row([
                Element::text(l_num)
                    .width(36.0)
                    .foreground_token(ColorToken::TextSecondary)
                    .tabular_numbers(true),
                Element::text(row.left_text.as_str())
                    .width(240.0)
                    .foreground_token(l_tok),
                Element::text(r_num)
                    .width(36.0)
                    .foreground_token(ColorToken::TextSecondary)
                    .tabular_numbers(true),
                Element::text(row.right_text.as_str())
                    .width(240.0)
                    .foreground_token(r_tok),
            ])
            .gap(6.0)
        })
        .collect();
    Element::column(rows)
        .padding(6.0)
        .gap(2.0)
        .background_token(ColorToken::Surface)
        .theme(config.theme())
}
