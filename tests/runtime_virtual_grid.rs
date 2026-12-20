//! Integration tests for two-axis virtualization, input, and accessibility.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::Context as _;
use apex::runtime::accesskit::{self, Action, ActionData, ActionRequest, Role, ScrollUnit, TreeId};
use apex::runtime::{
    Accessibility, Color, Element, HeadlessWindow, PhysicalSize, Point, PointerInput, Reactive,
    ScrollStep, UiError, ViewHost,
};

const SIZE: PhysicalSize = PhysicalSize::new(384, 240);
const ROWS: usize = 100_000;
const COLUMNS: usize = 10_000_000;

#[test]
fn both_axes_mount_only_nearby_cells_and_keep_exact_end_geometry() -> anyhow::Result<()> {
    let builds = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(Reactive::default(), {
        let builds = Rc::clone(&builds);
        move || {
            let builds = Rc::clone(&builds);
            Element::component(move |_| {
                let builds = Rc::clone(&builds);
                Ok(
                    Element::virtual_grid(ROWS, COLUMNS, 20.0, 64.0, move |row, column| {
                        builds.set(builds.get() + 1);
                        Element::text(format!("{row}:{column}"))
                    })?
                    .width(250.0)
                    .height(118.0),
                )
            })
        }
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("UI")?;
    let grid = ui.children(ui.view().context("view")?).context("grid")?[0];
    assert_eq!(ui.grid_dimensions(grid), Some((ROWS, COLUMNS)));
    assert_eq!(ui.children(grid).context("mounted rows")?.len(), 10);
    assert_eq!(builds.get(), 10 * 8);
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(grid));
    assert!(ui.pointer_input(
        PointerInput::ScrollXY(Point::new(3.0, 1.0)),
        Some(Point::new(10.0, 10.0))
    )?);
    assert_eq!(ui.scroll_x_position(grid), Some((3.0, 639_999_750.0)));
    assert_eq!(ui.scroll_position(grid), Some((1.0, 1_999_882.0)));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    assert_eq!(builds.get(), 80);

    let ui = host.ui_mut().context("UI")?;
    let mut bridge = Accessibility::default();
    let update = bridge
        .update(ui, "Apex", 1.5)
        .context("initial semantics")?;
    let (id, semantics) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Grid)
        .context("grid role")?;
    assert_eq!(semantics.row_count(), Some(ROWS));
    assert_eq!(semantics.column_count(), Some(COLUMNS));
    assert_eq!(semantics.scroll_x(), Some(4.5));
    let request = |action, data| ActionRequest {
        action,
        data: Some(data),
        target_node: *id,
        target_tree: TreeId::ROOT,
    };
    assert!(bridge.perform(
        ui,
        request(
            Action::ScrollRight,
            ActionData::ScrollUnit(ScrollUnit::Page)
        )
    ));
    assert_eq!(ui.scroll_x_position(grid).map(|(x, _)| x), Some(253.0));
    assert!(bridge.perform(
        ui,
        request(
            Action::SetScrollOffset,
            ActionData::SetScrollOffset(accesskit::Point::new(1e10, 1e10))
        )
    ));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.5))?;
    let ui = host.ui_mut().context("UI")?;
    assert_eq!(builds.get(), 160);
    let last = *ui
        .children(grid)
        .context("tail rows")?
        .last()
        .context("last row")?;
    let cells = ui.children(last).context("tail columns")?;
    let cell = cells.last().copied().context("last column")?;
    assert_eq!(ui.table_row_index(last), Some(ROWS - 1));
    assert_eq!(ui.table_column_index(cell), Some(COLUMNS - 1));
    assert_eq!(
        ui.visible_bounds(cell)
            .context("visible tail cell")?
            .edges(),
        [186.0, 98.0, 250.0, 118.0]
    );
    let previous = ui.bounds(cells[cells.len() - 2]).context("previous cell")?;
    assert_eq!(previous.edges()[2], 186.0);
    assert!(ui.hit_test(Point::new(249.0, 117.0)).is_some_and(|id| {
        id == cell
            || ui
                .children(cell)
                .is_some_and(|children| children.contains(&id))
    }));
    assert!(!ui.scroll_step(grid, ScrollStep::Right));
    assert!(ui.scroll_step(grid, ScrollStep::Left));
    Ok(())
}

#[test]
fn validates_dimensions_and_bounds_dense_windows_before_building_cells() {
    assert!(matches!(
        Element::virtual_grid(1, 0, 20.0, 64.0, |_, _| Element::column([])),
        Err(UiError::GridColumns { .. })
    ));
    let built = Rc::new(Cell::new(false));
    let called = Rc::clone(&built);
    let mut host = ViewHost::new(Reactive::default(), move || {
        let called = Rc::clone(&called);
        Element::component(move |_| {
            let called = Rc::clone(&called);
            Ok(Element::virtual_grid(ROWS, COLUMNS, 1.0, 1.0, move |_, _| {
                called.set(true);
                Element::column([])
            })?
            .width(250.0)
            .height(118.0))
        })
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    assert!(matches!(
        window.update_scene(|scene| host.sync(scene, SIZE, 1.5)),
        Err(UiError::VirtualWindowLimit)
    ));
    assert!(!built.get());
}

#[test]
fn cell_grid_exposes_named_grid_rows_and_cell_content() -> anyhow::Result<()> {
    use apex::runtime::widgets::CellGrid;

    let mut cells = CellGrid::new(2, 3);
    assert!(cells.set(1, 2, 'X'));
    let mut host = ViewHost::new(Reactive::default(), move || {
        let cells = cells.clone();
        Element::component(move |_| {
            Ok(cells
                .view("Character map", [20.0, 20.0])?
                .width(60.0)
                .height(40.0))
        })
    });
    let mut window = HeadlessWindow::new(SIZE, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, SIZE, 1.0))?;
    let update = Accessibility::default()
        .update(host.ui().context("UI")?, "Apex", 1.0)
        .context("initial AccessKit update")?;
    let node = |id| {
        update
            .nodes
            .iter()
            .find_map(|(key, node)| (*key == id).then_some(node))
    };
    let (_, grid) = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Character map"))
        .context("named grid")?;
    assert_eq!(grid.role(), Role::Grid);
    assert_eq!((grid.row_count(), grid.column_count()), (Some(2), Some(3)));
    let row = node(grid.children()[1]).context("row")?;
    let cell = node(row.children()[2]).context("cell")?;
    assert_eq!((row.role(), row.row_index()), (Role::Row, Some(1)));
    assert_eq!((cell.role(), cell.column_index()), (Role::Cell, Some(2)));
    assert_eq!(
        node(cell.children()[0]).context("character label")?.value(),
        Some("X")
    );
    Ok(())
}
