//! Windowed DataGrid projection using the existing model and virtual row host.

use std::rc::Rc;

use apex::layout::style::Position;
use apex::layout::style_helpers::length;
use apex::r#virtual::ColumnLayout;

use super::{DataGridView, GridColumnSpec};
use crate::components::{
    AccessibilityState, ColorToken, DataGridModel, Element, KeyedRow, Role, UiConfig, UiError,
};

/// Definite logical viewport and fixed row height for a windowed DataGrid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataGridViewport {
    width: f32,
    height: f32,
    row_height: f32,
    scroll_x: f32,
}

impl DataGridViewport {
    /// Declares a viewport including its stationary header row.
    /// Dimensions are validated by [`DataGridView::into_windowed`].
    #[must_use]
    pub const fn new(width: f32, height: f32, row_height: f32) -> Self {
        Self {
            width,
            height,
            row_height,
            scroll_x: 0.0,
        }
    }

    /// Sets horizontal displacement of non-frozen columns; valid offsets are clamped.
    #[must_use]
    pub const fn scroll_x(mut self, scroll_x: f32) -> Self {
        self.scroll_x = scroll_x;
        self
    }
}

#[derive(Clone, Copy)]
struct ColumnPlacement {
    source: usize,
    display: usize,
    width: f32,
    left: f32,
    clipped_left: f32,
    clipped_width: f32,
}

impl<K, R> DataGridView<K, R>
where
    K: Eq + std::hash::Hash + Copy + std::fmt::Display + 'static,
    R: KeyedRow<K> + 'static,
{
    /// Reads the existing backing model before creating a projection.
    #[must_use]
    pub const fn model(&self) -> &DataGridModel<K, R> {
        &self.model
    }

    /// Changes sorting, selection, column order or rows in the existing model.
    pub const fn model_mut(&mut self) -> &mut DataGridModel<K, R> {
        &mut self.model
    }

    /// Moves the existing model into a lazy two-axis projection without cloning rows.
    ///
    /// `cell` receives the actual row and its original source column index, while
    /// semantic column coordinates reflect `model.column_order()`. Business keys
    /// must have distinct stable Display forms. Mounted row/cell identities survive
    /// reordering; rows outside the overscan window dispose their local state.
    /// Keep editing state above this immutable projection and rebuild after commit.
    ///
    /// A nonzero model frozen count pins leading display columns. Otherwise column
    /// frozen flags must form a leading display prefix. Scrolling cells are clipped
    /// at that prefix, and each heading shares its cell's exact horizontal geometry.
    ///
    /// # Errors
    /// Rejects invalid viewport/column dimensions, non-leading frozen flags and
    /// invalid row dimensions. Mounting can reject duplicate keys or dense windows.
    pub fn into_windowed(
        self,
        viewport: DataGridViewport,
        cell: impl Fn(&R, usize) -> Element + 'static,
        _config: &UiConfig,
    ) -> Result<Element, UiError> {
        let count = self.model.rows().len();
        if !viewport.width.is_finite()
            || viewport.width <= 0.0
            || !viewport.height.is_finite()
            || viewport.height <= 0.0
            || !viewport.scroll_x.is_finite()
            || !(1..=1024).contains(&self.columns.len())
            || self
                .columns
                .iter()
                .any(|c| c.title.trim().is_empty() || !(1.0..=1_000_000.0).contains(&c.width))
        {
            return Err(UiError::TableColumns);
        }
        let order: Vec<usize> = if self.model.column_order().len() == self.columns.len() {
            self.model.column_order().to_vec()
        } else {
            (0..self.columns.len()).collect()
        };
        let pinned = if self.model.frozen_columns() > 0 {
            self.model.frozen_columns().min(order.len())
        } else {
            let leading = order
                .iter()
                .take_while(|&&i| self.columns[i].frozen)
                .count();
            if order[leading..].iter().any(|&i| self.columns[i].frozen) {
                return Err(UiError::TableColumns);
            }
            leading
        };
        let widths: Vec<f64> = order
            .iter()
            .map(|&i| f64::from(self.columns[i].width))
            .collect();
        let layout = ColumnLayout::new(&widths, pinned).map_err(|_| UiError::TableColumns)?;
        let scroll =
            f64::from(viewport.scroll_x).clamp(0.0, layout.max_scroll_x(f64::from(viewport.width)));
        let visible = layout.visible_scrollable_range(scroll, f64::from(viewport.width), 2);
        let boundary = layout.pinned_width().min(f64::from(viewport.width));
        let placements: Rc<[ColumnPlacement]> = (0..pinned)
            .chain(visible)
            .map(|display| {
                let source = order[display];
                let width = self.columns[source].width;
                let left = layout.offset_of(display).unwrap_or(0.0)
                    - if display < pinned { 0.0 } else { scroll };
                let clipped_left = left
                    .max(if display < pinned { 0.0 } else { boundary })
                    .min(f64::from(viewport.width));
                let right =
                    (left + f64::from(width)).clamp(clipped_left, f64::from(viewport.width));
                ColumnPlacement {
                    source,
                    display,
                    width,
                    left: left as f32,
                    clipped_left: clipped_left as f32,
                    clipped_width: (right - clipped_left) as f32,
                }
            })
            .collect();
        let mut header = Element::row(placements.iter().map(|&placement| {
            let GridColumnSpec { title, .. } = &self.columns[placement.source];
            placed_cell(
                Element::text(title.clone()),
                placement,
                viewport.row_height,
                Role::TableColumnHeader,
                ColorToken::Layer,
            )
            .key(format!("h:{}", placement.source))
            .accessibility_label(title.clone())
        }))
        .width(viewport.width)
        .height(viewport.row_height)
        .flex_shrink(0.0)
        .with_role(Role::TableRow)
        .key("headers")
        .clip(true);
        header.style.position = Position::Relative;
        let mounted_columns = placements.len();
        let model = Rc::new(self.model);
        let body = Element::virtual_list(count, viewport.row_height, move |index| {
            let row = &model.rows()[index];
            let key = row.row_key();
            let selected = model.is_selected(key);
            let background = if selected {
                ColorToken::Selected
            } else {
                ColorToken::Surface
            };
            let mut row = Element::row(placements.iter().map(|&placement| {
                placed_cell(
                    cell(row, placement.source),
                    placement,
                    viewport.row_height,
                    Role::TableCell,
                    background,
                )
                .key(format!("c:{}", placement.source))
            }))
            .width(viewport.width)
            .key(format!("r:{key}"))
            .accessibility_state(AccessibilityState::Selected(selected))
            .background_token(background);
            row.style.position = Position::Relative;
            row
        })?
        .with_role(Role::TableBody)
        .key("rows");
        let mut body = body.width(viewport.width).clip(true);
        if let Some(rows) = body.rows.as_mut() {
            rows.mounted_columns = mounted_columns;
        }
        body.style.flex_grow = 1.0;
        body.style.flex_basis = length(0.0);
        body.style.min_size.height = length(0.0);
        let mut table = Element::column([header, body])
            .width(viewport.width)
            .height(viewport.height)
            .with_role(Role::Table)
            .background_token(ColorToken::Canvas)
            .clip(true);
        table.table_column_count = Some(self.columns.len());
        Ok(table)
    }
}

fn placed_cell(
    content: Element,
    placement: ColumnPlacement,
    height: f32,
    role: Role,
    background: ColorToken,
) -> Element {
    let mut inner = Element::column([content])
        .width(placement.width)
        .height(height);
    inner.style.position = Position::Absolute;
    inner.style.inset.left = length(placement.left - placement.clipped_left);
    inner.style.inset.top = length(0.0);
    let mut outer = Element::column([inner])
        .width(placement.clipped_width)
        .height(height)
        .with_role(role)
        .background_token(background)
        .clip(true);
    outer.logical_column = Some(placement.display);
    outer.style.position = Position::Absolute;
    outer.style.inset.left = length(placement.clipped_left);
    outer.style.inset.top = length(0.0);
    outer
}
