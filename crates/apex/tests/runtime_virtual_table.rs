//! Virtual table alignment, bounded work and semantic coordinates.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::Context as _;
use apex::runtime::accesskit::Role;
use apex::runtime::{
    Accessibility, Color, Element, HeadlessWindow, PhysicalSize, Point, Reactive, TableColumn,
    UiError, ViewHost,
};

const SIZE: PhysicalSize = PhysicalSize::new(384, 240);
const COUNT: usize = 100_000;

#[test]
fn header_stays_pinned_and_tracks_column_widths_while_rows_are_windowed() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let first_width = graph.signal(56.0);
    let builds = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(graph, {
        let first_width = first_width.clone();
        let builds = Rc::clone(&builds);
        move || {
            let (first_width, builds) = (first_width.clone(), Rc::clone(&builds));
            Element::component(move |_| {
                let columns = [
                    TableColumn::new("ID", first_width.get()),
                    TableColumn::new("Value", 140.0),
                ];
                let builds = Rc::clone(&builds);
                Ok(
                    Element::virtual_table(COUNT, 20.0, &columns, move |row, column| {
                        builds.set(builds.get() + 1);
                        Element::text(format!("{}:{column}", row + 1))
                    })?
                    .height(120.0),
                )
            })
        }
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("UI")?;
    let table = ui.children(ui.view().context("root")?).context("table")?[0];
    let [header, body] = *<&[_; 2]>::try_from(ui.children(table).context("header/body")?)?;
    assert_eq!(ui.table_dimensions(table), Some((COUNT + 1, 2)));
    assert_eq!(ui.children(body).context("first viewport")?.len(), 9);
    assert_eq!(builds.get(), 18);
    let header_bounds = ui.bounds(header).context("header bounds")?;
    assert_eq!(header_bounds.edges()[1..4], [0.0, 256.0, 20.0]);
    assert!(!ui.scroll_by(Point::new(5.0, 5.0), 20.0));
    assert!(ui.scroll_by(Point::new(5.0, 50.0), 20.0));
    assert_eq!(ui.scroll_position(body), Some((20.0, 1_999_900.0)));
    assert!(ui.scroll_to(body, f64::MAX));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui().context("last viewport")?;
    assert_eq!(ui.bounds(header), Some(header_bounds));
    assert_eq!(builds.get(), 36);
    let (mut bridge, heading) = (
        Accessibility::default(),
        ui.children(header).context("headings")?[1],
    );
    assert_eq!(
        ui.bounds(heading).context("heading bounds")?.edges()[0],
        56.0
    );
    let snapshot = bridge.update(ui, "Apex", 1.5).context("semantics")?;
    let nodes = snapshot
        .nodes
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let table_node = nodes
        .values()
        .find(|node| node.role() == Role::Table)
        .context("table role")?;
    assert_eq!(table_node.row_count(), Some(COUNT + 1));
    assert_eq!(table_node.column_count(), Some(2));
    let row = nodes
        .values()
        .find(|node| node.row_index() == Some(COUNT))
        .context("last row role")?;
    assert_eq!(row.role(), Role::Row);
    assert_eq!(row.children().len(), 2);
    let cell = nodes.get(&row.children()[1]).context("second cell")?;
    assert_eq!(cell.role(), Role::Cell);
    assert_eq!(cell.column_index(), Some(1));
    assert_eq!(
        nodes.get(&cell.children()[0]).context("cell text")?.value(),
        Some("100000:1")
    );

    first_width.set(90.0);
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui().context("resized columns")?;
    let last = *ui
        .children(body)
        .context("last rows")?
        .last()
        .context("last row")?;
    let cell = ui.children(last).context("resized cells")?[1];
    let header_x = ui.bounds(heading).context("resized heading")?.edges()[0];
    assert_eq!(header_x, 90.0);
    assert_eq!(
        ui.bounds(cell).context("resized cell")?.edges()[0],
        header_x
    );
    assert_eq!(ui.table_row_index(last), Some(COUNT));
    assert_eq!(ui.scroll_position(body), Some((1_999_900.0, 1_999_900.0)));
    Ok(())
}

#[test]
fn rejects_invalid_columns_before_calling_the_cell_factory() {
    for columns in [
        vec![],
        vec![TableColumn::new("", 60.0)],
        vec![TableColumn::new("ID", f32::NAN)],
    ] {
        let built = Rc::new(Cell::new(false));
        let called = Rc::clone(&built);
        let result = Element::virtual_table(0, 24.0, &columns, move |_, _| {
            called.set(true);
            Element::column([])
        });
        assert!(matches!(result, Err(UiError::TableColumns)));
        assert!(!built.get());
    }
}

#[test]
fn windowed_table_pins_leading_columns_and_windows_horizontal_cells() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let scroll_x = graph.signal(0.0_f32);
    let builds = Rc::new(Cell::new(0usize));
    let columns: Vec<TableColumn> = (0..500)
        .map(|idx| TableColumn::new(format!("C{idx}"), 60.0).pinned(idx < 2))
        .collect();

    let mut host = ViewHost::new(graph, {
        let scroll_x = scroll_x.clone();
        let builds = Rc::clone(&builds);
        let columns = columns.clone();
        move || {
            let scroll_x = scroll_x.clone();
            let builds = Rc::clone(&builds);
            let columns = columns.clone();
            Element::component(move |_| {
                let builds = Rc::clone(&builds);
                Ok(Element::virtual_table_windowed(
                    COUNT,
                    20.0,
                    &columns,
                    256.0,
                    scroll_x.get(),
                    move |row, col| {
                        builds.set(builds.get() + 1);
                        Element::text(format!("{row}:{col}"))
                    },
                )?
                .height(120.0))
            })
        }
    });

    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;

    let ui = host.ui().context("UI")?;
    let table = ui.children(ui.view().context("root")?).context("table")?[0];
    assert_eq!(ui.table_dimensions(table), Some((COUNT + 1, 500)));

    let [header, body] = *<&[_; 2]>::try_from(ui.children(table).context("parts")?)?;
    let mounted_header_count = ui.children(header).context("headers")?.len();
    assert!(
        mounted_header_count < 16,
        "only pinned + visible/overscan columns should mount, got {mounted_header_count}"
    );
    assert!(
        builds.get() < 200,
        "first viewport should build far fewer than 500 columns per row, built {}",
        builds.get()
    );

    // Scroll horizontally far to the right; columns 0 and 1 stay pinned while scrollable columns advance.
    scroll_x.set(12_000.0);
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui().context("scrolled UI")?;
    let headers = ui.children(header).context("scrolled headers")?;
    assert_eq!(ui.table_column_index(headers[0]), Some(0));
    assert_eq!(ui.table_column_index(headers[1]), Some(1));
    let first_scrollable = ui
        .table_column_index(headers[2])
        .context("scrollable col")?;
    assert!(
        first_scrollable >= 190,
        "expected far-right scrollable column index, got {first_scrollable}"
    );

    let first_row = ui.children(body).context("rows")?[0];
    let first_row_cells = ui.children(first_row).context("cells")?;
    assert_eq!(ui.table_column_index(first_row_cells[0]), Some(0));
    assert_eq!(ui.table_column_index(first_row_cells[1]), Some(1));
    assert_eq!(
        ui.table_column_index(first_row_cells[2]),
        Some(first_scrollable)
    );

    // Reject non-contiguous pinned columns.
    let bad_pins = [
        TableColumn::new("A", 50.0).pinned(false),
        TableColumn::new("B", 50.0).pinned(true),
    ];
    let invalid =
        Element::virtual_table_windowed(10, 20.0, &bad_pins, 200.0, 0.0, |_, _| Element::text("x"));
    assert!(matches!(invalid, Err(UiError::TableColumns)));
    Ok(())
}

#[test]
fn table_column_resize_and_pure_query_pipeline_work_deterministically() {
    use apex::runtime::{ColumnResizeState, SortOrder, TableQuery};

    // 1. 列宽拖拽调整模型，带最小/最大宽度夹取。
    let mut columns = vec![
        TableColumn::new("ID", 80.0),
        TableColumn::new("Name", 160.0),
    ];
    let mut resize = ColumnResizeState::default();
    resize.begin(1, columns[1].width(), 240.0);
    let updated = resize.drag(&mut columns, 300.0, 40.0, 400.0);
    assert_eq!(updated, Some(220.0));
    assert_eq!(columns[1].width(), 220.0);
    let clamped = resize.drag(&mut columns, 50.0, 40.0, 400.0);
    assert_eq!(clamped, Some(40.0));
    resize.end();
    assert!(!resize.is_active());

    // 2. 纯函数数据管线：过滤 + 多列排序 + 分页，与 UI 渲染完全解耦。
    let rows = [
        ("beta", 20_u32),
        ("alpha", 30_u32),
        ("alpha", 10_u32),
        ("gamma", 5_u32),
    ];
    let indices = TableQuery::new(rows.len())
        .filter(|&i| rows[i].1 >= 10)
        .sort_by(|&a, &b| rows[a].0.cmp(rows[b].0), SortOrder::Asc)
        .then_by(|&a, &b| rows[a].1.cmp(&rows[b].1), SortOrder::Desc)
        .page(0, 2)
        .collect_indices();
    assert_eq!(indices, vec![1, 2]);
    let last_page = TableQuery::new(10)
        .filter(|index| index % 2 == 0)
        .sort_by(|_, _| std::cmp::Ordering::Equal, SortOrder::Desc)
        .page(1, 3)
        .collect_indices();
    assert_eq!(last_page, [6, 8]);
    assert!(
        TableQuery::new(10)
            .page(usize::MAX, 3)
            .collect_indices()
            .is_empty()
    );
}
