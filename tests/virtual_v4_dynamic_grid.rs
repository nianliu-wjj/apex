//! V4 tests for `DynamicSizeGrid` and `VirtualDropdownWindow` (4-quadrant virtualization).

use apex::r#virtual::{DynamicSizeGrid, SizeError, VirtualDropdownWindow};

#[test]
fn dynamic_size_grid_measures_rows_and_cols_with_stable_anchor() -> Result<(), SizeError> {
    let mut grid = DynamicSizeGrid::new(500, 100, 30.0, 80.0)?;
    assert_eq!(grid.row_count(), 500);
    assert_eq!(grid.col_count(), 100);
    assert_eq!(grid.total_height(), 15_000.0);
    assert_eq!(grid.total_width(), 8_000.0);

    let Some(anchor) = grid.anchor_at(820.0, 910.0) else {
        return Err(SizeError::MissingRow(0));
    };
    assert!(grid.measure_row(2, 90.0)?);
    assert!(grid.measure_col(1, 160.0)?);
    assert_eq!(grid.total_height(), 15_060.0);
    assert_eq!(grid.total_width(), 8_080.0);

    let Some((restored_x, restored_y)) = grid.offset_for(anchor) else {
        return Err(SizeError::MissingRow(0));
    };
    assert_eq!(restored_x, 900.0);
    assert_eq!(restored_y, 970.0);

    let win = grid.visible_window(restored_x, restored_y, 320.0, 180.0, 1, 1);
    assert!(win.rows().start < win.rows().end);
    assert!(win.cols().start < win.cols().end);
    assert!(win.cell_count() > 0);
    assert!(grid.cell_rect(2, 1).is_some());
    Ok(())
}

#[test]
fn virtual_dropdown_window_caps_viewport_and_scrolls_active_item_into_view() {
    let dropdown = VirtualDropdownWindow::new(10_000, 28.0, 8);
    assert_eq!(dropdown.viewport_height(), 224.0);
    assert_eq!(dropdown.total_height(), 280_000.0);
    let visible = dropdown.visible_range(0.0);
    assert_eq!(visible, 0..10);

    let scrolled = dropdown.scroll_into_view(0.0, 20);
    assert!(scrolled > 0.0);
    let visible_after = dropdown.visible_range(scrolled);
    assert!(visible_after.contains(&20));
}
