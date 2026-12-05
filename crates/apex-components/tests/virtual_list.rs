//! Virtual list/grid dimensions are checked before invoking builders.

use apex_components::{Element, UiError};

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
