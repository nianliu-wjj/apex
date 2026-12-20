use std::collections::HashMap;
use std::rc::Rc;

use crate::components::{ColorToken, Direction, Element, UiError};

/// A sparse, fixed-size grid of single Unicode scalars, independent of the terminal emulator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellGrid {
    rows: usize,
    columns: usize,
    cells: Rc<HashMap<(usize, usize), char>>,
}

impl CellGrid {
    /// Creates a blank grid without allocating storage for each cell.
    #[must_use]
    pub fn new(rows: usize, columns: usize) -> Self {
        Self {
            rows,
            columns,
            cells: Rc::default(),
        }
    }

    /// Reads a zero-based cell; an unoccupied cell is a space. Returns `None` out of bounds.
    #[must_use]
    pub fn get(&self, row: usize, column: usize) -> Option<char> {
        (row < self.rows && column < self.columns)
            .then(|| self.cells.get(&(row, column)).copied().unwrap_or(' '))
    }

    /// Writes a zero-based cell; a space clears it. Returns `false` for an invalid position,
    /// control character, or line separator, without changing the model.
    pub fn set(&mut self, row: usize, column: usize, value: char) -> bool {
        let Some(previous) = self.get(row, column) else {
            return false;
        };
        if value.is_control() || matches!(value, '\u{2028}' | '\u{2029}') {
            return false;
        }
        if previous != value {
            let cells = Rc::make_mut(&mut self.cells);
            if value == ' ' {
                cells.remove(&(row, column));
            } else {
                cells.insert((row, column), value);
            }
        }
        true
    }

    /// Displays a named grid with `[width, height]` logical pixels per cell. Give it a definite
    /// viewport size or constrain it with a parent. A new view reflects the current model snapshot.
    /// Only nearby cells are mounted; glyphs are shaped and clipped individually, never reflowed
    /// across adjacent cells. Column indices run left to right regardless of the outer direction.
    ///
    /// # Errors
    /// Returns the same dimension errors as [`Element::virtual_grid`]. A grid with zero rows and
    /// a valid column count is empty.
    pub fn view(
        &self,
        name: impl Into<Rc<str>>,
        [width, height]: [f32; 2],
    ) -> Result<Element, UiError> {
        let source = self.clone();
        let grid =
            Element::virtual_grid(self.rows, self.columns, height, width, move |row, col| {
                match source.get(row, col) {
                    None | Some(' ') => Element::column([]),
                    Some(ch) => Element::fixed_text(ch.to_string(), width, height)
                        .font_family("monospace")
                        .font_size(height.min(16.0))
                        .foreground_token(ColorToken::Text),
                }
            })?;
        Ok(grid
            .direction(Direction::Ltr)
            .accessibility_label(name)
            .background_token(ColorToken::Canvas))
    }
}
