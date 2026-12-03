use std::rc::Rc;

use apex_core::NodeId;
use apex_layout::style_helpers::length;
use apex_virtual::ColumnLayout;

use crate::{Element, Role, Ui, UiError};

const MAX_WINDOWED_COLUMNS: usize = 1024;
const COLUMN_OVERSCAN: usize = 2;

/// The header label, authored width, and optional left-pinning of a data-table column.
#[derive(Clone, Debug, PartialEq)]
pub struct TableColumn {
    heading: Rc<str>,
    width: f32,
    pinned: bool,
}

impl TableColumn {
    /// Declares a named column with a width in logical pixels.
    /// [`Element::virtual_table`] and [`Element::virtual_table_windowed`] validate the dimensions.
    #[must_use]
    pub fn new(heading: impl Into<Rc<str>>, width: f32) -> Self {
        Self {
            heading: heading.into(),
            width,
            pinned: false,
        }
    }

    /// Marks whether this leading column stays pinned on the left during horizontal scrolling.
    #[must_use]
    pub const fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Returns the column heading label.
    #[must_use]
    pub fn heading(&self) -> &str {
        &self.heading
    }

    /// Returns the column width in logical pixels.
    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    /// Returns whether this column is pinned to the leading edge.
    #[must_use]
    pub const fn is_pinned(&self) -> bool {
        self.pinned
    }
}

impl Element {
    /// Creates a read-only table with a stationary header and virtualized data rows.
    /// Set a definite height on the result and provide the cell by zero-based row
    /// and column index. The header and body share the same authored column widths.
    /// Rebuild the description to change a width. Keep row state in the data source.
    /// Columns extending past the viewport are clipped; only rows are virtualized.
    ///
    /// ```
    /// use apex_components::{Element, TableColumn, UiError};
    /// # fn main() -> Result<(), UiError> {
    /// let table = Element::virtual_table(
    ///     100_000, 28.0, &[TableColumn::new("Record", 120.0)],
    ///     |row, _| Element::text(format!("{}", row + 1)),
    /// )?.height(400.0);
    /// # let _ = table;
    /// # Ok(())
    /// # }
    /// ```
    /// # Errors
    /// Rejects invalid row dimensions and empty or oversized column specifications.
    pub fn virtual_table(
        count: usize,
        row_height: f32,
        columns: &[TableColumn],
        cell: impl Fn(usize, usize) -> Self + 'static,
    ) -> Result<Self, UiError> {
        if !(1..=64).contains(&columns.len())
            || columns.iter().any(|column| {
                column.heading.trim().is_empty() || !(1.0..=1_000_000.0).contains(&column.width)
            })
        {
            return Err(UiError::TableColumns);
        }
        let total_columns = columns.len();
        let header = columns.iter().enumerate().map(|(col_idx, column)| {
            let mut label = Self::text(Rc::clone(&column.heading));
            label.role = Role::TableColumnHeader;
            label.logical_column = Some(col_idx);
            label.style.flex_shrink = 0.0;
            label.width(column.width).clip(true)
        });
        let mut header = Self::row(header).height(row_height).clip(true);
        header.role = Role::TableRow;
        header.style.flex_shrink = 0.0;

        let columns = columns.to_vec();
        let mut body = Self::virtual_list(count, row_height, move |row| {
            Self::row(columns.iter().enumerate().map(|(index, column)| {
                let mut cell = Self::column([cell(row, index)])
                    .width(column.width)
                    .clip(true);
                cell.role = Role::TableCell;
                cell.logical_column = Some(index);
                cell.style.flex_shrink = 0.0;
                cell
            }))
        })?;
        body.role = Role::TableBody;
        body.style.flex_grow = 1.0;
        body.style.flex_basis = length(0.0);
        body.style.min_size.height = length(0.0);

        let mut table = Self::column([header, body]).clip(true);
        table.role = Role::Table;
        table.table_column_count = Some(total_columns);
        Ok(table)
    }

    /// Creates a two-axis windowed virtual table supporting pinned leading columns and
    /// horizontal scrolling across up to 1024 variable-width columns.
    ///
    /// Only leading pinned columns plus scrollable columns intersecting `[scroll_x, scroll_x + viewport_width]`
    /// (with overscan) are mounted in both the stationary header and visible rows. Each mounted header
    /// and cell carries its exact logical column index for AccessKit and hit routing.
    ///
    /// # Errors
    /// Rejects invalid row dimensions, non-contiguous pinned columns, empty/oversized columns,
    /// or non-finite viewport dimensions.
    pub fn virtual_table_windowed(
        count: usize,
        row_height: f32,
        columns: &[TableColumn],
        viewport_width: f32,
        scroll_x: f32,
        cell: impl Fn(usize, usize) -> Self + 'static,
    ) -> Result<Self, UiError> {
        if !(1..=MAX_WINDOWED_COLUMNS).contains(&columns.len())
            || !viewport_width.is_finite()
            || viewport_width <= 0.0
            || !scroll_x.is_finite()
            || columns.iter().any(|column| {
                column.heading.trim().is_empty() || !(1.0..=1_000_000.0).contains(&column.width)
            })
        {
            return Err(UiError::TableColumns);
        }

        // Pinned columns must form a contiguous leading prefix so they stay stationary on the left.
        let pinned_count = columns.iter().take_while(|c| c.pinned).count();
        if columns[pinned_count..].iter().any(|c| c.pinned) {
            return Err(UiError::TableColumns);
        }

        let widths: Vec<f64> = columns.iter().map(|c| f64::from(c.width)).collect();
        let layout = ColumnLayout::new(&widths, pinned_count).map_err(|_| UiError::TableColumns)?;
        let visible_scrollable = layout.visible_scrollable_range(
            f64::from(scroll_x.max(0.0)),
            f64::from(viewport_width),
            COLUMN_OVERSCAN,
        );

        let mut mounted_indices = Vec::with_capacity(pinned_count + visible_scrollable.len());
        for idx in 0..pinned_count {
            mounted_indices.push(idx);
        }
        for idx in visible_scrollable {
            mounted_indices.push(idx);
        }

        let total_columns = columns.len();
        let header_cells = mounted_indices.iter().map(|&col_idx| {
            let column = &columns[col_idx];
            let mut label = Self::text(Rc::clone(&column.heading)).key(format!("h:{col_idx}"));
            label.role = Role::TableColumnHeader;
            label.logical_column = Some(col_idx);
            label.style.flex_shrink = 0.0;
            label.width(column.width).clip(true)
        });
        let mut header = Self::row(header_cells).height(row_height).clip(true);
        header.role = Role::TableRow;
        header.style.flex_shrink = 0.0;

        let mounted_cols: Rc<[(usize, f32)]> = mounted_indices
            .iter()
            .map(|&idx| (idx, columns[idx].width))
            .collect();
        let mut body = Self::virtual_list(count, row_height, move |row| {
            Self::row(mounted_cols.iter().map(|&(col_idx, width)| {
                let mut cell_el = Self::column([cell(row, col_idx)])
                    .width(width)
                    .clip(true)
                    .key(format!("c:{col_idx}"));
                cell_el.role = Role::TableCell;
                cell_el.logical_column = Some(col_idx);
                cell_el.style.flex_shrink = 0.0;
                cell_el
            }))
        })?;
        body.role = Role::TableBody;
        body.style.flex_grow = 1.0;
        body.style.flex_basis = length(0.0);
        body.style.min_size.height = length(0.0);

        let mut table = Self::column([header, body])
            .width(viewport_width)
            .clip(true);
        table.role = Role::Table;
        table.table_column_count = Some(total_columns);
        Ok(table)
    }
}

impl Ui {
    /// Total logical rows (including the header) and columns of a mounted table.
    #[must_use]
    pub fn table_dimensions(&self, id: NodeId) -> Option<(usize, usize)> {
        let table = self.nodes.get(&id)?;
        if table.role != Role::Table {
            return None;
        }
        let [header, body] = table.children.as_slice() else {
            return None;
        };
        let columns = table
            .table_column_count
            .unwrap_or_else(|| self.children(*header).map_or(0, <[NodeId]>::len));
        Some((self.list_size(*body)? + 1, columns))
    }

    /// Zero-based logical table row index, where the header is index zero.
    #[must_use]
    pub fn table_row_index(&self, id: NodeId) -> Option<usize> {
        let row = self.nodes.get(&id)?;
        if row.role != Role::TableRow {
            return None;
        }
        match self.role(row.parent?)? {
            Role::Table => Some(0),
            Role::TableBody => self.virtual_row_position(id).map(|(position, _)| position),
            Role::VirtualGrid => self
                .virtual_row_position(id)
                .map(|(position, _)| position - 1),
            _ => None,
        }
    }

    /// Zero-based logical column of a mounted cell or heading.
    #[must_use]
    pub fn table_column_index(&self, id: NodeId) -> Option<usize> {
        let cell = self.nodes.get(&id)?;
        if !matches!(cell.role, Role::TableCell | Role::TableColumnHeader) {
            return None;
        }
        if let Some(logical) = cell.logical_column {
            return Some(logical);
        }
        let row = self.nodes.get(&cell.parent?)?;
        let slot = row.children.iter().position(|child| *child == id)?;
        let first = self
            .nodes
            .get(&row.parent?)?
            .rows
            .as_ref()
            .and_then(|rows| rows.first_column());
        Some(first.unwrap_or_default() + slot)
    }
}
