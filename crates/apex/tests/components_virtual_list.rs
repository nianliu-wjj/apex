//! Virtual list/grid dimensions are checked before invoking builders.

use apex::components::{Element, Ui, UiError};
use apex::core::PhysicalSize;
use apex::scene::Scene;
use apex::text::TextSystem;
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn virtual_lists_reject_out_of_bounds_counts_and_heights_before_building() {
    for (count, height) in [
        (10_000_001, 20.0),
        (1, 0.0),
        (1, 1_000_001.0),
        (1, f32::NAN),
        (1, f32::INFINITY),
    ] {
        assert!(matches!(
            Element::virtual_list(count, height, |_| Element::text("row")),
            Err(UiError::VirtualDimensions { .. })
        ));
        assert!(matches!(
            Element::virtual_list_dynamic(count, height, |_| Element::text("row")),
            Err(UiError::VirtualDimensions { .. })
        ));
    }
    for (count, height) in [(0, 1.0), (10_000_000, 1_000_000.0)] {
        assert!(Element::virtual_list(count, height, |_| Element::text("row")).is_ok());
        assert!(Element::virtual_list_dynamic(count, height, |_| Element::text("row")).is_ok());
    }
}

#[test]
fn virtual_grids_reject_invalid_columns_and_cell_widths() {
    for (columns, width) in [
        (0, 20.0),
        (10_000_001, 20.0),
        (1, 0.0),
        (1, f32::NAN),
        (1, 1_000_001.0),
    ] {
        assert!(matches!(
            Element::virtual_grid(1, columns, 20.0, width, |_, _| Element::text("cell")),
            Err(UiError::GridColumns { .. })
        ));
    }
    assert!(Element::virtual_grid(0, 1, 1.0, 1.0, |_, _| Element::text("cell")).is_ok());
    assert!(
        Element::virtual_grid(10_000_000, 10_000_000, 1_000_000.0, 1_000_000.0, |_, _| {
            Element::text("cell")
        })
        .is_ok()
    );
}

#[test]
fn dense_list_and_grid_windows_fail_before_invoking_builders() -> Result<(), UiError> {
    for grid in [false, true] {
        let built = Rc::new(Cell::new(0));
        let record = Rc::clone(&built);
        let view = if grid {
            Element::virtual_grid(100, 100, 1.0, 1.0, move |_, _| {
                record.set(record.get() + 1);
                Element::text("cell")
            })?
            .width(100.0)
            .height(100.0)
        } else {
            Element::virtual_list(3000, 1.0, move |_| {
                record.set(record.get() + 1);
                Element::text("row")
            })?
            .height(2000.0)
        };
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(&mut scene, view)?;
        assert!(matches!(
            ui.sync(&mut scene, PhysicalSize::new(200, 2000), 1.0),
            Err(UiError::VirtualWindowLimit)
        ));
        assert_eq!(built.get(), 0);
    }
    Ok(())
}

#[test]
fn mounted_rows_validate_duplicate_authored_keys_and_input_values() -> Result<(), UiError> {
    for invalid_input in [false, true] {
        let view = Element::virtual_list(3, 20.0, move |_| {
            if invalid_input {
                Element::text_input("value", "bad\nvalue", |_| {})
            } else {
                Element::text("row").key("same")
            }
        })?
        .height(100.0);
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(&mut scene, view)?;
        let result = ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0);
        if invalid_input {
            assert!(matches!(result, Err(UiError::TextInputValue)));
        } else {
            assert!(matches!(result, Err(UiError::DuplicateKey(key)) if key == "k:same"));
        }
    }
    Ok(())
}

#[test]
fn empty_grid_has_no_cells_or_horizontal_overflow_and_metadata_rejects_normal_nodes()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::virtual_grid(0, 3, 20.0, 100.0, |_, _| Element::text("cell"))?
                .height(60.0)
                .key("grid"),
            Element::text("ordinary").key("ordinary"),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(100, 100), 1.0)?;
    let grid = ui.find_by_key("grid").ok_or("grid")?;
    let ordinary = ui.find_by_key("ordinary").ok_or("ordinary")?;
    assert_eq!(ui.grid_dimensions(grid), Some((0, 3)));
    assert_eq!(ui.list_size(grid), Some(0));
    assert_eq!(ui.children(grid).ok_or("grid children")?.len(), 0);
    assert_eq!(ui.scroll_x_position(grid), Some((0.0, 0.0)));
    assert!(!ui.scroll_to_x(grid, 100.0));
    assert_eq!(ui.list_item_position(grid), None);
    assert_eq!(ui.list_size(ordinary), None);
    assert_eq!(ui.grid_dimensions(ordinary), None);
    assert_eq!(ui.list_item_position(ordinary), None);
    Ok(())
}
