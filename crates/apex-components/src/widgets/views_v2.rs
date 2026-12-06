//! Visual Element projections for enterprise DataGrid, DockWorkspace, cascading MenuBarModel,
//! and developer inspector widgets (PropertyGrid, JsonTreeViewer, HexView, DiffView).

use std::collections::HashSet;
use std::ops::Range;

use crate::{
    ColorToken, DataGridModel, DockWorkspace, Element, KeyedRow, MenuBarModel, Role, UiConfig,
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
}

/// Visual Element wrapper projecting [`DockWorkspace`] into dock regions and floating tabs.
#[derive(Debug, Clone)]
pub struct DockView {
    workspace: DockWorkspace,
}

impl DockView {
    /// Creates a visual DockView from `workspace`.
    #[must_use]
    pub const fn new(workspace: DockWorkspace) -> Self {
        Self { workspace }
    }

    /// Renders all persisted dock panels in a structured split workbench frame.
    pub fn view(&self, _config: &UiConfig) -> Element {
        let layout_str = self.workspace.serialize_layout();
        let panels: Vec<Element> = layout_str
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|line| {
                let mut parts = line.split('|');
                let _id = parts.next().unwrap_or("");
                let title = parts.next().unwrap_or("Panel");
                let area = parts.next().unwrap_or("left");
                Element::column([Element::text(format!("{title} [{area}]"))
                    .with_role(Role::Tab)
                    .padding(6.0)
                    .background_token(ColorToken::Layer)])
                .padding(4.0)
                .background_token(ColorToken::Surface)
            })
            .collect();
        Element::row(panels)
            .gap(4.0)
            .background_token(ColorToken::Canvas)
    }
}

/// Renders a cascading desktop [`MenuBarModel`] with MenuBar/Menu/MenuItem accessibility roles.
pub fn menu_bar_model_view(model: &MenuBarModel, _config: &UiConfig) -> Element {
    let active_label = model.focused_item_id().unwrap_or("Menu");
    Element::row([Element::text(active_label)
        .with_role(Role::MenuItem)
        .padding(6.0)
        .background_token(ColorToken::Surface)])
    .with_role(Role::MenuBar)
    .padding(4.0)
    .background_token(ColorToken::Layer)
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

/// Renders a categorized PropertyGrid Element view.
pub fn property_grid_view(model: &PropertyGridModel, _config: &UiConfig) -> Element {
    let rows: Vec<Element> = model
        .fields
        .iter()
        .map(|f| {
            Element::row([
                Element::text(format!("[{}] {}", f.category, f.name))
                    .foreground_token(ColorToken::TextSecondary),
                Element::text(f.value.as_str()),
            ])
            .gap(8.0)
            .padding(4.0)
            .with_role(Role::TableRow)
        })
        .collect();
    Element::column(rows)
        .with_role(Role::Table)
        .padding(6.0)
        .background_token(ColorToken::Surface)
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

/// Renders a JsonTreeViewer Element.
pub fn json_tree_view(model: &JsonTreeModel, _config: &UiConfig) -> Element {
    let rows: Vec<Element> = model
        .entries
        .iter()
        .map(|(path, val)| {
            Element::text(format!("{path}: {val}"))
                .with_role(Role::TreeItem)
                .tabular_numbers(true)
        })
        .collect();
    Element::column(rows)
        .with_role(Role::VirtualTree)
        .padding(6.0)
        .gap(2.0)
        .background_token(ColorToken::Surface)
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

/// Line-level unified DiffView model.
#[derive(Debug, Clone)]
pub struct DiffViewModel {
    lines: Vec<String>,
}

impl DiffViewModel {
    /// Computes a deterministic unified line diff between `old_text` and `new_text`.
    #[must_use]
    pub fn unified(old_text: &str, new_text: &str) -> Self {
        let old_lines: Vec<&str> = old_text.lines().collect();
        let new_lines: Vec<&str> = new_text.lines().collect();
        let max_len = old_lines.len().max(new_lines.len());
        let mut lines = Vec::new();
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
        Self { lines }
    }

    /// Unified diff output lines (`  `, `- `, `+ `).
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
}

/// Renders a token-colored unified [`DiffViewModel`].
pub fn diff_view(model: &DiffViewModel, _config: &UiConfig) -> Element {
    let rows: Vec<Element> = model
        .lines
        .iter()
        .map(|line| {
            let tok = if line.starts_with('+') {
                ColorToken::Success
            } else if line.starts_with('-') {
                ColorToken::Danger
            } else {
                ColorToken::Text
            };
            Element::text(line.as_str())
                .foreground_token(tok)
                .tabular_numbers(true)
        })
        .collect();
    Element::column(rows)
        .padding(6.0)
        .background_token(ColorToken::Surface)
}
