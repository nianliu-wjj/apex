use std::rc::Rc;

use apex_core::NodeId;
use apex_layout::style_helpers::length;

use crate::{Element, Role, Ui, UiError};

/// The header label and authored width of a data-table column.
#[derive(Clone, Debug, PartialEq)]
pub struct TableColumn {
    heading: Rc<str>,
    width: f32,
}

impl TableColumn {
    /// Declares a named column with a width in logical pixels.
    /// [`Element::virtual_table`] validates the dimensions.
    pub fn new(heading: impl Into<Rc<str>>, width: f32) -> Self {
        Self {
            heading: heading.into(),
            width,
        }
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
        // shortcut: vertical window only; share a horizontal window between header and rows
        // when tables with more columns than the viewport are supported.
        let header = columns.iter().map(|column| {
            let mut label = Self::text(Rc::clone(&column.heading));
            label.role = Role::TableColumnHeader;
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
        Some((self.list_size(*body)? + 1, self.children(*header)?.len()))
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

    /// Zero-based column of a mounted cell or heading.
    #[must_use]
    pub fn table_column_index(&self, id: NodeId) -> Option<usize> {
        let cell = self.nodes.get(&id)?;
        if !matches!(cell.role, Role::TableCell | Role::TableColumnHeader) {
            return None;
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
