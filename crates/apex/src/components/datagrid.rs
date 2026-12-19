//! Enterprise DataGrid state model (business-key selection surviving sort/filter, frozen columns,
//! row details, cell range selection, per-column role styles & delegates), 4-edge/floating
//! DockWorkspace with layout persistence, keystroke InputMask/Validator with IME passthrough,
//! and cascading keyboard-navigable MenuBarModel.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::hash::Hash;

use apex::core::Color;
use apex_macros::Getter;

/// 行选择模式（对齐 Fluent-Qt / §6.8.3 v1.5 `DataGridOptions`）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowSelectionMode {
    /// 禁止行选择。
    None,
    /// 单行选择。
    #[default]
    Single,
    /// 多行独立切换选择。
    Multiple,
    /// 扩展多选（支持 Shift 区间 + Ctrl 切换）。
    Extended,
}

/// DataGrid 交互能力矩阵开关（对齐 §6.8.3 v1.5 `DataGridOptions`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, apex_macros::Getter, apex_macros::Setter)]
pub struct DataGridOptions {
    sortable: bool,
    filterable: bool,
    editable: bool,
    column_resize: bool,
    column_toggle: bool,
    row_selection: RowSelectionMode,
}

impl Default for DataGridOptions {
    fn default() -> Self {
        Self {
            sortable: true,
            filterable: true,
            editable: true,
            column_resize: true,
            column_toggle: true,
            row_selection: RowSelectionMode::Extended,
        }
    }
}

/// 分组聚合算子（对齐 `docs/REQUIREMENTS.md` §4 `F-L03`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AggregateOp {
    /// 计数。
    Count,
    /// 求和。
    Sum,
    /// 均值。
    Avg,
    /// 最小值。
    Min,
    /// 最大值。
    Max,
}

/// 单个分组的聚合汇总记录。
#[derive(Debug, Clone, PartialEq)]
pub struct GroupSummary {
    group_key: String,
    row_count: usize,
    aggregate_value: f64,
}

impl GroupSummary {
    /// 分组键值。
    #[must_use]
    pub fn group_key(&self) -> &str {
        &self.group_key
    }

    /// 该分组内行数。
    #[must_use]
    pub const fn row_count(&self) -> usize {
        self.row_count
    }

    /// 聚合结果值。
    #[must_use]
    pub const fn aggregate_value(&self) -> f64 {
        self.aggregate_value
    }
}

/// 对任意行切片按分组键与数值列执行 GroupBy + Aggregate 计算。
#[must_use]
pub fn group_and_aggregate<R>(
    rows: &[R],
    group_key: impl Fn(&R) -> String,
    metric: impl Fn(&R) -> f64,
    op: AggregateOp,
) -> Vec<GroupSummary> {
    let mut buckets: std::collections::BTreeMap<String, Vec<f64>> =
        std::collections::BTreeMap::new();
    for row in rows {
        let key = group_key(row);
        let val = metric(row);
        if val.is_finite() {
            buckets.entry(key).or_default().push(val);
        } else {
            buckets.entry(key).or_default();
        }
    }
    buckets
        .into_iter()
        .map(|(k, vals)| {
            let count = vals.len();
            let agg = match op {
                AggregateOp::Count => count as f64,
                AggregateOp::Sum => vals.iter().sum(),
                AggregateOp::Avg => {
                    if count == 0 {
                        0.0
                    } else {
                        vals.iter().sum::<f64>() / (count as f64)
                    }
                }
                AggregateOp::Min => vals.iter().copied().fold(f64::INFINITY, f64::min),
                AggregateOp::Max => vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            };
            GroupSummary {
                group_key: k,
                row_count: count,
                aggregate_value: if agg.is_finite() { agg } else { 0.0 },
            }
        })
        .collect()
}

/// Per-column visual role styling (foreground, background, text alignment).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Getter)]
pub struct CellRoleStyle {
    foreground: Color,
    background: Color,
}

impl CellRoleStyle {
    /// Creates a column/cell visual role style.
    #[must_use]
    pub const fn new(foreground: Color, background: Color) -> Self {
        Self {
            foreground,
            background,
        }
    }
}

/// Delegate editing lifecycle protocol (`paint_role` / `size_hint` / `create_editor` /
/// `set_editor_data` / `set_model_data`) decoupled from immediate DOM widgets.
pub trait CellDelegate<R> {
    /// Returns optional visual role styling for `(row, column)`.
    fn paint_role(&self, row: &R, column: usize) -> Option<CellRoleStyle>;
    /// Returns preferred cell `(width, height)` hint.
    fn size_hint(&self, row: &R, column: usize) -> [f32; 2];
    /// Creates initial serialized editor payload when entering edit mode.
    fn create_editor(&self, row: &R, column: usize) -> String;
    /// Loads current model data into an active editor buffer.
    fn set_editor_data(&self, row: &R, column: usize, editor_buffer: &mut String);
    /// Commits edited text back into the backing row model; returns `true` if accepted.
    fn set_model_data(&self, row: &mut R, column: usize, editor_buffer: &str) -> bool;
}

/// Inclusive rectangular cell selection range inside a [`DataGridModel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Getter)]
pub struct CellSelectionRange {
    start_row: usize,
    start_col: usize,
    end_row: usize,
    end_col: usize,
}

impl CellSelectionRange {
    /// Creates a normalized cell range ordering min..=max on both axes.
    #[must_use]
    pub const fn new(r0: usize, c0: usize, r1: usize, c1: usize) -> Self {
        let (start_row, end_row) = if r0 <= r1 { (r0, r1) } else { (r1, r0) };
        let (start_col, end_col) = if c0 <= c1 { (c0, c1) } else { (c1, c0) };
        Self {
            start_row,
            start_col,
            end_row,
            end_col,
        }
    }
}

/// Keyed row tuple extractor used by [`DataGridModel`].
pub trait KeyedRow<K> {
    /// Returns the stable business key of this row.
    fn row_key(&self) -> K;
}

impl<K: Copy, A, B> KeyedRow<K> for (K, A, B) {
    fn row_key(&self) -> K {
        self.0
    }
}

/// High-density DataGrid model with stable business-key selection preserved across sorting and
/// filtering, automatic selection pruning on row deletion, frozen columns, expandable row details,
/// column reordering, and rectangular cell selection.
#[derive(Debug, Clone)]
pub struct DataGridModel<K, R> {
    rows: Vec<R>,
    selected_keys: HashSet<K>,
    expanded_details: HashSet<K>,
    frozen_columns: usize,
    column_order: Vec<usize>,
    hidden_columns: HashSet<usize>,
    cell_selection: Option<CellSelectionRange>,
}

impl<K, R> DataGridModel<K, R>
where
    K: Eq + Hash + Copy,
    R: KeyedRow<K>,
{
    /// Creates a DataGrid model initialized with `rows`.
    #[must_use]
    pub fn new(rows: Vec<R>) -> Self {
        Self {
            rows,
            selected_keys: HashSet::new(),
            expanded_details: HashSet::new(),
            frozen_columns: 0,
            column_order: Vec::new(),
            hidden_columns: HashSet::new(),
            cell_selection: None,
        }
    }

    /// 设置第 `col` 列的显示或隐藏状态（`CREMA-PARITY.md` 列可见性对标）。
    pub fn set_column_visible(&mut self, col: usize, visible: bool) {
        if visible {
            self.hidden_columns.remove(&col);
        } else {
            self.hidden_columns.insert(col);
        }
    }

    /// 查询第 `col` 列当前是否可见。
    #[must_use]
    pub fn is_column_visible(&self, col: usize) -> bool {
        !self.hidden_columns.contains(&col)
    }

    /// 返回按 `page`（1-based）与 `page_size` 切片后的分页数据行。
    #[must_use]
    pub fn page_rows(&self, page: usize, page_size: usize) -> &[R] {
        let size = page_size.max(1);
        let start = page.saturating_sub(1).saturating_mul(size);
        if start >= self.rows.len() {
            return &[];
        }
        let end = (start + size).min(self.rows.len());
        &self.rows[start..end]
    }

    /// 按每页 `page_size` 计算总页数（至少返回 1）。
    #[must_use]
    pub fn total_pages(&self, page_size: usize) -> usize {
        self.rows.len().div_ceil(page_size.max(1)).max(1)
    }

    /// 导出可见列为 RFC 4180 CSV 文本（自动双引号转义逗号、换行与引号）。
    #[must_use]
    pub fn export_csv(
        &self,
        headers: &[&str],
        mut row_cells: impl FnMut(&R) -> Vec<String>,
    ) -> String {
        fn escape_csv(cell: &str) -> String {
            if cell.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", cell.replace('"', "\"\""))
            } else {
                cell.to_owned()
            }
        }
        let visible_cols: Vec<usize> = (0..headers.len())
            .filter(|&c| self.is_column_visible(c))
            .collect();
        let mut out = String::new();
        let head_line: Vec<String> = visible_cols
            .iter()
            .map(|&c| escape_csv(headers[c]))
            .collect();
        out.push_str(&head_line.join(","));
        out.push('\n');
        for row in &self.rows {
            let cells = row_cells(row);
            let line: Vec<String> = visible_cols
                .iter()
                .map(|&c| escape_csv(cells.get(c).map_or("", String::as_str)))
                .collect();
            out.push_str(&line.join(","));
            out.push('\n');
        }
        out
    }

    /// Sets the number of leading frozen columns kept pinned during horizontal scrolling.
    pub fn set_frozen_columns(&mut self, count: usize) {
        self.frozen_columns = count;
    }

    /// Number of leading frozen columns.
    #[must_use]
    pub const fn frozen_columns(&self) -> usize {
        self.frozen_columns
    }

    /// Initializes explicit column order (`0..col_count`) and moves column `from` to `to`.
    pub fn move_column(&mut self, col_count: usize, from: usize, to: usize) {
        if self.column_order.len() != col_count {
            self.column_order = (0..col_count).collect();
        }
        if from < col_count && to < col_count && from != to {
            let item = self.column_order.remove(from);
            self.column_order.insert(to, item);
        }
    }

    /// Current display column order.
    #[must_use]
    pub fn column_order(&self) -> &[usize] {
        &self.column_order
    }

    /// Selects a row by its stable business `key`.
    pub fn select_key(&mut self, key: K) {
        self.selected_keys.insert(key);
    }

    /// Deselects a row by its business `key`.
    pub fn deselect_key(&mut self, key: K) {
        self.selected_keys.remove(&key);
    }

    /// Returns whether `key` is selected.
    #[must_use]
    pub fn is_selected(&self, key: K) -> bool {
        self.selected_keys.contains(&key)
    }

    /// Sorts rows in place without losing business-key selection or expanded detail state.
    pub fn sort_by(&mut self, compare: impl FnMut(&R, &R) -> Ordering) {
        self.rows.sort_by(compare);
    }

    /// Retains rows matching `predicate` and automatically prunes deleted keys from selection/details.
    pub fn retain_rows(&mut self, predicate: impl FnMut(&R) -> bool) {
        self.rows.retain(predicate);
        let live: HashSet<K> = self.rows.iter().map(KeyedRow::row_key).collect();
        self.selected_keys.retain(|k| live.contains(k));
        self.expanded_details.retain(|k| live.contains(k));
    }

    /// Toggles expandable row detail visibility for `key`.
    pub fn toggle_row_detail(&mut self, key: K) {
        if !self.expanded_details.remove(&key) {
            self.expanded_details.insert(key);
        }
    }

    /// Returns whether row detail pane for `key` is expanded.
    #[must_use]
    pub fn is_detail_expanded(&self, key: K) -> bool {
        self.expanded_details.contains(&key)
    }

    /// Updates rectangular cell range selection.
    pub fn set_cell_selection(&mut self, range: Option<CellSelectionRange>) {
        self.cell_selection = range;
    }

    /// Active rectangular cell selection range, if any.
    #[must_use]
    pub const fn cell_selection(&self) -> Option<CellSelectionRange> {
        self.cell_selection
    }

    /// Current ordered rows.
    #[must_use]
    pub fn rows(&self) -> &[R] {
        &self.rows
    }

    /// Mutable access to rows (for delegate edits).
    pub fn rows_mut(&mut self) -> &mut [R] {
        &mut self.rows
    }
}

/// Four-edge or floating dock zone for desktop workbench panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockArea {
    /// Docked to the left edge.
    Left,
    /// Docked to the right edge.
    Right,
    /// Docked to the top edge.
    Top,
    /// Docked to the bottom edge.
    Bottom,
    /// Detached floating panel window.
    Floating,
}

impl DockArea {
    fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Floating => "floating",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "top" => Some(Self::Top),
            "bottom" => Some(Self::Bottom),
            "floating" => Some(Self::Floating),
            _ => None,
        }
    }
}

/// Dockable workspace panel descriptor with custom title and preferred logical extent.
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct DockPanel {
    id: String,
    title: String,
    area: DockArea,
    extent: f32,
    fit: crate::components::DockFit,
}

impl DockPanel {
    /// Creates a dockable panel anchored at `area` with clamped positive `extent`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        area: DockArea,
        extent: f32,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            area,
            extent: if extent.is_finite() {
                extent.max(64.0)
            } else {
                200.0
            },
            fit: crate::components::DockFit::default(),
        }
    }

    /// Sets fitting constraints without changing the preferred extent or docking area.
    #[must_use]
    pub const fn with_fit(mut self, fit: crate::components::DockFit) -> Self {
        self.fit = fit;
        self
    }

    /// Uses a finite positive logical extent, including sizes below the legacy constructor's
    /// 64-pixel floor. Invalid values leave the existing extent unchanged. Extended persistence
    /// keeps this precise value; old four-field records retain their previous constructor behavior.
    #[must_use]
    pub fn with_preferred_extent(mut self, extent: f32) -> Self {
        if extent.is_finite() && extent > 0.0 {
            self.extent = extent;
        }
        self
    }
}

/// Four-edge + floating docking workspace manager supporting deterministic layout serialization.
#[derive(Debug, Default, Clone)]
pub struct DockWorkspace {
    panels: Vec<DockPanel>,
}

impl DockWorkspace {
    /// Creates an empty dock workspace.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or replaces a dockable panel by its id.
    pub fn add_panel(&mut self, panel: DockPanel) {
        if let Some(existing) = self.panels.iter_mut().find(|p| p.id == panel.id) {
            *existing = panel;
        } else {
            self.panels.push(panel);
        }
    }

    /// Moves panel `id` to a new [`DockArea`] (any of the 4 edges or `Floating`).
    pub fn move_panel(&mut self, id: &str, area: DockArea) -> bool {
        if let Some(panel) = self.panels.iter_mut().find(|p| p.id == id) {
            panel.area = area;
            return true;
        }
        false
    }

    /// Queries a panel descriptor by `id`.
    #[must_use]
    pub fn panel(&self, id: &str) -> Option<&DockPanel> {
        self.panels.iter().find(|p| p.id == id)
    }

    /// All panel descriptors in stable registration order.
    #[must_use]
    pub fn panels(&self) -> &[DockPanel] {
        &self.panels
    }

    /// Serializes placements deterministically. Legacy panels keep their original four fields;
    /// nondefault fit policies or extents below 64 use eight fields with lossless float values.
    #[must_use]
    pub fn serialize_layout(&self) -> String {
        let mut out = String::new();
        for p in &self.panels {
            if p.fit == crate::components::DockFit::default() && p.extent >= 64.0 {
                out.push_str(&format!(
                    "{}|{}|{}|{:.2}\n",
                    p.id,
                    p.title,
                    p.area.as_str(),
                    p.extent
                ));
            } else {
                out.push_str(&format!(
                    "{}|{}|{}|{}|{}|{}|{}|{}\n",
                    p.id,
                    p.title,
                    p.area.as_str(),
                    p.extent,
                    p.fit.minimum(),
                    p.fit.span(),
                    p.fit.keep(),
                    p.fit.rank()
                ));
            }
        }
        out
    }

    /// Restores a [`DockWorkspace`] from [`Self::serialize_layout`].
    ///
    /// # Errors
    /// Returns an error string if any line is malformed or contains an unknown dock area.
    pub fn deserialize_layout(raw: &str) -> Result<Self, String> {
        let mut ws = Self::new();
        for (idx, line) in raw.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let parts: Vec<&str> = trimmed.split('|').collect();
            if parts.len() != 4 && parts.len() != 8 {
                return Err(format!("invalid dock layout line {}", idx + 1));
            }
            let area = DockArea::parse(parts[2])
                .ok_or_else(|| format!("unknown dock area '{}' at line {}", parts[2], idx + 1))?;
            let extent: f32 = parts[3]
                .parse()
                .map_err(|_| format!("invalid dock extent '{}' at line {}", parts[3], idx + 1))?;
            if parts.len() == 8 && (!extent.is_finite() || extent <= 0.0) {
                return Err(format!("invalid extended dock extent at line {}", idx + 1));
            }
            let fit = if parts.len() == 8 {
                let parse = |field: usize| {
                    parts[field].parse::<f32>().map_err(|_| {
                        format!("invalid dock fit field {} at line {}", field, idx + 1)
                    })
                };
                let rank = parts[7]
                    .parse::<u8>()
                    .map_err(|_| format!("invalid dock rank at line {}", idx + 1))?;
                crate::components::DockFit::new(parse(4)?, parse(5)?, parse(6)?, rank)
            } else {
                crate::components::DockFit::default()
            };
            let panel = DockPanel::new(parts[0], parts[1], area, extent).with_fit(fit);
            ws.add_panel(if parts.len() == 8 {
                panel.with_preferred_extent(extent)
            } else {
                panel
            });
        }
        Ok(ws)
    }
}

/// Keystroke-stage input mask filtering invalid characters while remaining transparent during IME
/// composition so preedit sequences are never falsely rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMask {
    /// Accepts ASCII decimal digits up to `max_len` characters.
    DigitsOnly {
        /// Maximum permitted character length.
        max_len: usize,
    },
    /// Accepts ASCII alphanumeric characters up to `max_len`.
    Alphanumeric {
        /// Maximum permitted character length.
        max_len: usize,
    },
    /// Accepts hexadecimal characters (`0-9`, `a-f`, `A-F`) up to `max_len`.
    Hex {
        /// Maximum permitted character length.
        max_len: usize,
    },
}

impl InputMask {
    /// Creates a decimal-digit input mask bounded by `max_len`.
    #[must_use]
    pub const fn digits_only(max_len: usize) -> Self {
        Self::DigitsOnly { max_len }
    }

    /// Evaluates whether inserting `ch` into `current` is permitted; always returns `true` while
    /// `ime_composing` is active so IME preedit candidates are never interrupted.
    #[must_use]
    pub fn accepts_keystroke(self, current: &str, ch: char, ime_composing: bool) -> bool {
        if ime_composing {
            return true;
        }
        match self {
            Self::DigitsOnly { max_len } => {
                current.chars().count() < max_len && ch.is_ascii_digit()
            }
            Self::Alphanumeric { max_len } => {
                current.chars().count() < max_len && ch.is_ascii_alphanumeric()
            }
            Self::Hex { max_len } => current.chars().count() < max_len && ch.is_ascii_hexdigit(),
        }
    }
}

/// Keystroke validator wrapping an [`InputMask`] for live text-input filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeystrokeValidator {
    mask: InputMask,
}

impl KeystrokeValidator {
    /// Creates a keystroke validator backed by `mask`.
    #[must_use]
    pub const fn new(mask: InputMask) -> Self {
        Self { mask }
    }

    /// Validates a single typed character against the mask with IME-composition immunity.
    #[must_use]
    pub fn validate_char(self, current: &str, ch: char, ime_composing: bool) -> bool {
        self.mask.accepts_keystroke(current, ch, ime_composing)
    }
}

/// Entry in a cascading desktop menu bar.
#[derive(Debug, Clone, PartialEq, Eq, Getter)]
pub struct MenuBarItem {
    id: String,
    label: String,
    children: Vec<MenuBarItem>,
}

impl MenuBarItem {
    /// Creates a leaf menu bar item.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
        }
    }

    /// Attaches cascading submenu children.
    #[must_use]
    pub fn with_children(mut self, children: Vec<Self>) -> Self {
        self.children = children;
        self
    }
}

/// Cascading keyboard-navigable menu bar state model.
#[derive(Debug, Clone)]
pub struct MenuBarModel {
    top_items: Vec<MenuBarItem>,
    active_menu: Option<usize>,
    focused_child: usize,
}

impl MenuBarModel {
    /// Creates a closed menu bar with `top_items`.
    #[must_use]
    pub const fn new(top_items: Vec<MenuBarItem>) -> Self {
        Self {
            top_items,
            active_menu: None,
            focused_child: 0,
        }
    }

    /// 全部顶层菜单项切片（供 `menu_bar_model_view` 完整渲染）。
    #[must_use]
    pub fn top_items(&self) -> &[MenuBarItem] {
        &self.top_items
    }

    /// Opens top-level menu `index` and focuses its first child.
    pub fn open_menu(&mut self, index: usize) {
        if index < self.top_items.len() {
            self.active_menu = Some(index);
            self.focused_child = 0;
        }
    }

    /// Closes any active menu dropdown.
    pub fn close(&mut self) {
        self.active_menu = None;
        self.focused_child = 0;
    }

    /// Moves focus downward within the open submenu (wrapping around).
    pub fn move_down(&mut self) {
        if let Some(menu_idx) = self.active_menu {
            let count = self.top_items[menu_idx].children.len();
            if count > 0 {
                self.focused_child = (self.focused_child + 1) % count;
            }
        }
    }

    /// Moves focus upward within the open submenu (wrapping around).
    pub fn move_up(&mut self) {
        if let Some(menu_idx) = self.active_menu {
            let count = self.top_items[menu_idx].children.len();
            if count > 0 {
                self.focused_child = (self.focused_child + count - 1) % count;
            }
        }
    }

    /// Moves horizontally to the next top-level menu.
    pub fn move_right(&mut self) {
        if let Some(menu_idx) = self.active_menu
            && !self.top_items.is_empty()
        {
            self.active_menu = Some((menu_idx + 1) % self.top_items.len());
            self.focused_child = 0;
        }
    }

    /// Moves horizontally to the previous top-level menu.
    pub fn move_left(&mut self) {
        if let Some(menu_idx) = self.active_menu
            && !self.top_items.is_empty()
        {
            self.active_menu = Some((menu_idx + self.top_items.len() - 1) % self.top_items.len());
            self.focused_child = 0;
        }
    }

    /// Currently active top-level menu index.
    #[must_use]
    pub const fn active_menu_index(&self) -> Option<usize> {
        self.active_menu
    }

    /// Identifier of the currently focused submenu item (or top-level item if it has no children).
    #[must_use]
    pub fn focused_item_id(&self) -> Option<&str> {
        let menu_idx = self.active_menu?;
        let top = self.top_items.get(menu_idx)?;
        if let Some(child) = top.children.get(self.focused_child) {
            Some(child.id.as_str())
        } else {
            Some(top.id.as_str())
        }
    }
}
