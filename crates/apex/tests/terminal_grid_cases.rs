//! Dirty rows, out of bounds writes, sparse metadata, and stable image/search anchors.
use apex::terminal::{
    BufferLineId, Cell, CellFlags, DirtyRows, ExtendedCell, Grid, TerminalImeOverlay,
};

#[test]
fn grid_dirty_metadata_and_invalid_coordinates() -> Result<(), Box<dyn std::error::Error>> {
    let mut dirty = DirtyRows::default();
    dirty.mark_all(0);
    assert!(!dirty.is_dirty());
    dirty.mark(3);
    dirty.mark(1);
    dirty.mark(2);
    assert_eq!(dirty.take(), Some((1, 3)));
    assert_eq!(dirty.take(), None);
    let mut grid = Grid::new(0, 0, 0);
    assert_eq!((grid.rows(), grid.cols()), (1, 1));
    assert_eq!(grid.take_dirty_rows(), Some((0, 0)));
    grid.set_cell(0, 0, Cell::default());
    assert_eq!(grid.take_dirty_rows(), None);
    grid.set_cell(8, 8, Cell::default());
    grid.set_extended(8, 8, ExtendedCell::new("x", None));
    assert!(grid.cell(8, 8).is_none());
    assert_eq!(grid.row_text(8), "");
    assert!(grid.line_id(8).is_none());
    assert!(grid.attach_image(8, 0, 1, 1, 1).is_none());
    grid.set_extended(0, 0, ExtendedCell::new("x", None));
    assert!(grid.extended(0, 0).is_some());
    grid.set_cell(0, 0, Cell::default());
    assert!(grid.extended(0, 0).is_none());
    let id = grid.attach_image(0, 0, 42, 0, 0).ok_or("image")?;
    let image = grid.image_anchors()[0];
    assert_eq!(
        (
            image.id(),
            image.line_id(),
            image.col(),
            image.width_cells(),
            image.height_cells(),
            image.asset_id()
        ),
        (id, BufferLineId::new(1), 0, 1, 1, 42)
    );
    assert_eq!(image.line_id().raw(), 1);
    grid.scroll_up();
    assert!(grid.image_anchors().is_empty());
    assert_eq!(grid.scrollback_len(), 0);
    assert!(grid.scrollback_line(0).is_none());
    let ime = TerminalImeOverlay::new(2, 3, "中");
    assert_eq!((ime.row(), ime.col(), ime.preedit()), (2, 3, "中"));
    Ok(())
}

#[test]
fn wide_cell_edits_clear_both_halves_and_their_metadata() {
    let mut grid = Grid::new(1, 5, 0);
    let wide = Cell::from_char('\u{754c}', 2, CellFlags::NONE, 1, 2);
    let narrow = Cell::from_char('x', 1, CellFlags::NONE, 1, 2);
    grid.set_cell(0, 0, wide);
    grid.set_cell(0, 2, wide);
    grid.set_extended(0, 0, ExtendedCell::new("link", Some("test".into())));
    grid.set_cell(0, 1, wide);
    assert_eq!(grid.cell(0, 2).map(Cell::width), Some(0));
    assert_eq!(grid.cell(0, 3), Some(Cell::default()));
    assert_eq!(grid.row_text(0), " \u{754c}");
    assert!(grid.extended(0, 0).is_none());

    grid.set_cell(0, 2, narrow);
    assert_eq!(grid.row_text(0), "  x");
    grid.set_cell(0, 1, wide);
    grid.set_cell(0, 1, narrow);
    assert_eq!(grid.cell(0, 2), Some(Cell::default()));
    grid.set_cell(0, 1, wide);
    grid.clear_line_from(0, 2);
    assert_eq!(grid.row_text(0), "");

    grid.set_cell(0, 4, wide);
    assert_eq!(grid.cell(0, 4).map(Cell::width), Some(1));
}

#[test]
fn wide_search_and_scrollback_ids_remain_correct() -> Result<(), Box<dyn std::error::Error>> {
    let mut grid = Grid::new(2, 6, 1);
    let id = grid.line_id(0).ok_or("line id")?;
    grid.set_cell(0, 0, Cell::from_char('界', 2, CellFlags::NONE, 1, 2));
    grid.set_cell(0, 2, Cell::from_char('A', 1, CellFlags::NONE, 1, 2));
    grid.set_extended(1, 0, ExtendedCell::new("x", None));
    assert!(grid.search("", false).is_empty());
    let hit = grid.search("界a", false)[0];
    assert_eq!((hit.line_id(), hit.col_start(), hit.col_end()), (id, 0, 3));
    grid.scroll_up();
    assert_eq!(grid.scrollback_line_id(0), Some(id));
    assert!(grid.row_for_line_id(id).is_none());
    assert!(grid.extended(0, 0).is_some());
    assert_eq!(grid.search("界A", true).len(), 1);
    grid.clear_line_from(0, 0);
    assert!(grid.extended(0, 0).is_none());
    grid.clear_line_from(99, 0);
    grid.clear_screen();
    assert_eq!(grid.row_text(0), "");
    Ok(())
}
