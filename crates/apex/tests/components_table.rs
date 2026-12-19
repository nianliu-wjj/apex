//! Column validation, resize boundaries, multi-sort and pagination.

use apex::components::{ColumnResizeState, Element, SortOrder, TableColumn, TableQuery, UiError};

#[test]
fn column_resize_ignores_invalid_input_and_clamps_width() {
    let mut columns = [TableColumn::new("Name", 100.0).pinned(true)];
    assert_eq!(columns[0].heading(), "Name");
    assert!(columns[0].is_pinned());
    for width in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        columns[0].set_width(width);
    }
    assert_eq!(columns[0].width(), 100.0);
    let mut drag = ColumnResizeState::default();
    assert_eq!(drag.drag(&mut columns, 10.0, 20.0, 200.0), None);
    for (width, start) in [(f32::NAN, 0.0), (100.0, f32::INFINITY)] {
        drag.begin(0, width, start);
        assert!(!drag.is_active());
    }
    drag.begin(0, 100.0, 10.0);
    assert_eq!(drag.active_column(), Some(0));
    assert_eq!(drag.drag(&mut columns, f32::NAN, 20.0, 200.0), None);
    assert_eq!(drag.drag(&mut columns, -100.0, 20.0, 200.0), Some(20.0));
    assert_eq!(drag.drag(&mut columns, 300.0, 20.0, 200.0), Some(200.0));
    assert_eq!(drag.drag(&mut columns, 40.0, 200.0, 20.0), Some(200.0));
    drag.begin(2, 100.0, 0.0);
    assert_eq!(drag.drag(&mut columns, 10.0, 20.0, 200.0), None);
    drag.end();
    assert!(!drag.is_active());
    assert_eq!(drag.active_column(), None);
}

#[test]
fn table_query_orders_ties_stably_and_paginates_after_filtering() {
    let rows = [(2, 1), (1, 3), (1, 2), (1, 2), (3, 0)];
    let sorted = TableQuery::new(rows.len())
        .sort_by(|a, b| rows[*a].0.cmp(&rows[*b].0), SortOrder::Asc)
        .then_by(|a, b| rows[*a].1.cmp(&rows[*b].1), SortOrder::Desc)
        .collect_indices();
    assert_eq!(sorted, [1, 2, 3, 0, 4]);
    assert_eq!(
        TableQuery::new(5)
            .filter(|i| *i != 4)
            .sort_by(|a, b| b.cmp(a), SortOrder::Asc)
            .page(1, 2)
            .collect_indices(),
        [1, 0]
    );
    assert_eq!(
        TableQuery::new(3)
            .sort_by(|a, b| b.cmp(a), SortOrder::Asc)
            .sort_by(|a, b| a.cmp(b), SortOrder::Asc)
            .collect_indices(),
        [0, 1, 2]
    );
    assert_eq!(TableQuery::new(3).page(0, 10).collect_indices(), [0, 1, 2]);
    for (page, size) in [(0, 0), (3, 1), (usize::MAX, usize::MAX)] {
        assert!(
            TableQuery::new(3)
                .page(page, size)
                .collect_indices()
                .is_empty()
        );
    }
    assert!(TableQuery::new(0).collect_indices().is_empty());
}

#[test]
fn table_constructors_reject_invalid_headings_widths_pinning_and_viewports() {
    for columns in [
        vec![],
        vec![TableColumn::new("", 20.0)],
        vec![TableColumn::new("valid", 0.0)],
        vec![TableColumn::new("valid", f32::NAN)],
    ] {
        assert!(matches!(
            Element::virtual_table(1, 20.0, &columns, |_, _| Element::text("cell")),
            Err(UiError::TableColumns)
        ));
        assert!(matches!(
            Element::virtual_table_windowed(1, 20.0, &columns, 100.0, 0.0, |_, _| Element::text(
                "cell"
            )),
            Err(UiError::TableColumns)
        ));
    }
    let columns = [
        TableColumn::new("a", 20.0),
        TableColumn::new("b", 20.0).pinned(true),
    ];
    assert!(matches!(
        Element::virtual_table_windowed(1, 20.0, &columns, 100.0, 0.0, |_, _| Element::text(
            "cell"
        )),
        Err(UiError::TableColumns)
    ));
    let columns = [TableColumn::new("valid", 20.0)];
    for (width, scroll) in [(0.0, 0.0), (f32::INFINITY, 0.0), (100.0, f32::NAN)] {
        assert!(matches!(
            Element::virtual_table_windowed(
                1,
                20.0,
                &columns,
                width,
                scroll,
                |_, _| Element::text("cell")
            ),
            Err(UiError::TableColumns)
        ));
    }
    assert!(matches!(
        Element::virtual_table(1, 0.0, &columns, |_, _| Element::text("cell")),
        Err(UiError::VirtualDimensions { .. })
    ));
}
