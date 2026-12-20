//! Fixed DataGrid fixtures exercise actual retained mounting, routing and identity.

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::Context as _;
use apex::components::widgets::views_v2::{DataGridView, DataGridViewport, GridColumnSpec};
use apex::components::{
    DataGridModel, Element, KeyedRow, PointerInput, Role, Ui, UiConfig, UiError,
};
use apex::core::{PhysicalSize, Point};
use apex::scene::Scene;
use apex::text::TextSystem;

#[derive(Debug)]
struct Row {
    key: u32,
    value: String,
}

impl KeyedRow<u32> for Row {
    fn row_key(&self) -> u32 {
        self.key
    }
}

fn grid() -> DataGridView<u32, Row> {
    DataGridView::new(
        (0..12)
            .map(|column| GridColumnSpec::new(format!("C{column}"), 60.0, column == 0))
            .collect(),
        DataGridModel::new(
            (0..1000)
                .map(|key| Row {
                    key,
                    value: format!("value-{key}"),
                })
                .collect(),
        ),
    )
}

fn projection(
    grid: DataGridView<u32, Row>,
    scroll_x: f32,
    built: Rc<RefCell<Vec<(u32, usize)>>>,
    clicks: Rc<RefCell<Vec<(u32, usize)>>>,
) -> Result<Element, UiError> {
    grid.into_windowed(
        DataGridViewport::new(240.0, 120.0, 20.0).scroll_x(scroll_x),
        move |row, column| {
            built.borrow_mut().push((row.key, column));
            let (key, clicked) = (row.key, Rc::clone(&clicks));
            Element::button(format!("{}:{column}", row.value), move || {
                clicked.borrow_mut().push((key, column))
            })
            .height(20.0)
            .key(format!("data:{key}:{column}"))
        },
        &UiConfig::new(),
    )
    .map(|table| table.key("grid"))
}

#[test]
fn mounts_only_fixed_visible_rows_and_real_declared_columns() -> anyhow::Result<()> {
    let built = Rc::new(RefCell::new(Vec::new()));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        projection(grid(), 0.0, Rc::clone(&built), Rc::default())?,
    )?;
    ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0)?;
    let table = ui.view().context("mounted table")?;
    let header = ui.find_by_key("headers").context("header")?;
    let body = ui.find_by_key("rows").context("body")?;
    assert_eq!(ui.role(table), Some(Role::Table));
    assert_eq!(ui.table_dimensions(table), Some((1001, 12)));
    assert_eq!(ui.children(header).context("headings")?.len(), 6);
    assert_eq!(ui.children(body).context("rows")?.len(), 9);
    assert_eq!(built.borrow().len(), 54);
    assert!(
        built
            .borrow()
            .iter()
            .all(|&(row, column)| row <= 8 && column <= 5)
    );
    assert_eq!(
        ui.label(ui.find_by_key("data:3:4").context("real cell")?),
        Some("value-3:4")
    );
    assert!(ui.find_by_key("data:20:0").is_none());
    let row = ui.find_by_key("k:r:3").context("business row key")?;
    assert_eq!(ui.table_row_index(row), Some(4));
    assert_eq!(ui.children(row).context("cells")?.len(), 6);
    for cell in ui.children(row).context("logical cells")? {
        let column = ui.table_column_index(*cell).context("column index")?;
        let heading = ui
            .find_by_key(&format!("h:{column}"))
            .context("heading key")?;
        // Fully clipped overscan cells have no positive rectangle in Apex.
        assert_eq!(
            ui.bounds(*cell)
                .map(|bounds| [bounds.edges()[0], bounds.size()[0]]),
            ui.bounds(heading)
                .map(|bounds| [bounds.edges()[0], bounds.size()[0]])
        );
    }
    assert!(ui.scroll_to(body, 10_000.0));
    ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0)?;
    assert!(ui.find_by_key("data:0:0").is_none());
    assert!(ui.find_by_key("data:500:0").is_some());
    assert!(ui.children(body).context("scrolled rows")?.len() <= 13);
    assert!(built.borrow().len() < 140);
    assert_eq!(
        ui.bounds(header).context("stationary header")?.edges()[1],
        0.0
    );
    Ok(())
}

#[test]
fn horizontal_offset_clips_cells_at_actual_frozen_edge_with_fractional_dpi() -> anyhow::Result<()> {
    let built = Rc::default();
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        projection(grid(), 330.0, built, Rc::clone(&clicks))?,
    )?;
    ui.sync(&mut scene, PhysicalSize::new(360, 180), 1.5)?;
    let header0 = ui.find_by_key("h:0").context("frozen header")?;
    let header6 = ui.find_by_key("h:6").context("partial scrolling header")?;
    let header7 = ui.find_by_key("h:7").context("scrolling header")?;
    let b0 = ui.bounds(header0).context("frozen bounds")?.edges();
    let b6 = ui.bounds(header6).context("partial bounds")?.edges();
    let b7 = ui.bounds(header7).context("scrolling bounds")?.edges();
    assert_eq!([b0[0], b0[2] - b0[0]], [0.0, 60.0]);
    assert_eq!([b6[0], b6[2] - b6[0]], [60.0, 30.0]);
    assert_eq!([b7[0], b7[2] - b7[0]], [90.0, 60.0]);
    let pinned_button = ui.find_by_key("data:0:0").context("pinned cell content")?;
    let scrolling_button = ui
        .find_by_key("data:0:7")
        .context("scrolling cell content")?;
    assert_eq!(ui.hit_test(Point::new(10.0, 30.0)), Some(pinned_button));
    assert_eq!(ui.hit_test(Point::new(100.0, 30.0)), Some(scrolling_button));
    for point in [Point::new(10.0, 30.0), Point::new(100.0, 30.0)] {
        ui.pointer_input(PointerInput::Down { extend: false }, Some(point))?;
        ui.pointer_input(PointerInput::Up, Some(point))?;
    }
    assert_eq!(*clicks.borrow(), [(0, 0), (0, 7)]);
    Ok(())
}

#[test]
fn sorting_and_column_reorder_keep_business_and_source_column_nodes() -> anyhow::Result<()> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        projection(grid(), 0.0, Rc::default(), Rc::default())?,
    )?;
    ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0)?;
    let row0 = ui.find_by_key("k:r:0").context("row 0")?;
    let heading2 = ui.find_by_key("h:2").context("heading 2")?;
    let cells = ui.children(row0).context("row cells")?;
    let cell2 = *cells
        .iter()
        .find(|&&id| ui.table_column_index(id) == Some(2))
        .context("cell 2")?;
    let mut next = grid();
    next.model_mut().select_key(0);
    next.model_mut().sort_by(|a, b| {
        let rank = |key| match key {
            0 => 1,
            1 => 0,
            other => other,
        };
        rank(a.key).cmp(&rank(b.key))
    });
    next.model_mut().move_column(12, 1, 2);
    assert_eq!(next.model().column_order()[..3], [0, 2, 1]);
    assert!(next.model().is_selected(0));
    ui.set_view(
        &mut scene,
        projection(next, 0.0, Rc::default(), Rc::default())?,
    )?;
    ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0)?;
    assert_eq!(ui.find_by_key("k:r:0"), Some(row0));
    assert_eq!(ui.find_by_key("h:2"), Some(heading2));
    assert!(
        ui.children(row0)
            .context("reordered cells")?
            .contains(&cell2)
    );
    assert_eq!(ui.table_row_index(row0), Some(2));
    assert_eq!(ui.table_column_index(cell2), Some(1));
    assert_eq!(ui.table_column_index(heading2), Some(1));
    assert_eq!(
        ui.bounds(heading2).context("reordered heading")?.edges()[0],
        60.0
    );
    Ok(())
}

#[test]
fn model_frozen_count_pins_leading_display_columns_after_reorder() -> anyhow::Result<()> {
    let mut grid = grid();
    grid.model_mut().set_frozen_columns(2);
    grid.model_mut().move_column(12, 0, 5);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        projection(grid, 300.0, Rc::default(), Rc::default())?,
    )?;
    ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0)?;
    assert_eq!(
        ui.bounds(ui.find_by_key("h:1").context("first display column")?)
            .context("first pin")?
            .edges()[0],
        0.0
    );
    assert_eq!(
        ui.bounds(ui.find_by_key("h:2").context("second display column")?)
            .context("second pin")?
            .edges()[0],
        60.0
    );
    Ok(())
}

#[test]
fn invalid_viewports_and_nonleading_flags_are_rejected_before_cells_build() {
    let built = Rc::new(RefCell::new(Vec::new()));
    for viewport in [
        DataGridViewport::new(0.0, 120.0, 20.0),
        DataGridViewport::new(240.0, f32::NAN, 20.0),
        DataGridViewport::new(240.0, 120.0, 20.0).scroll_x(f32::INFINITY),
    ] {
        let called = Rc::clone(&built);
        assert!(matches!(
            grid().into_windowed(
                viewport,
                move |row, column| {
                    called.borrow_mut().push((row.key, column));
                    Element::text("unexpected")
                },
                &UiConfig::new()
            ),
            Err(UiError::TableColumns)
        ));
    }
    assert!(matches!(
        grid().into_windowed(
            DataGridViewport::new(240.0, 120.0, 0.0),
            |_, _| Element::text("unexpected"),
            &UiConfig::new()
        ),
        Err(UiError::VirtualDimensions { .. })
    ));
    let nonleading = DataGridView::new(
        vec![
            GridColumnSpec::new("a", 60.0, false),
            GridColumnSpec::new("b", 60.0, true),
        ],
        DataGridModel::new(vec![(1u32, 2, 3)]),
    );
    assert!(matches!(
        nonleading.into_windowed(
            DataGridViewport::new(240.0, 120.0, 20.0),
            |_, _| Element::text("unexpected"),
            &UiConfig::new()
        ),
        Err(UiError::TableColumns)
    ));
    assert!(built.borrow().is_empty());
}

fn budget_projection(
    rows: u32,
    columns: usize,
    frozen: usize,
    built: Rc<RefCell<usize>>,
) -> Result<Element, UiError> {
    let mut model = DataGridModel::new(
        (0..rows)
            .map(|key| Row {
                key,
                value: String::new(),
            })
            .collect(),
    );
    model.set_frozen_columns(frozen);
    DataGridView::new(
        (0..columns)
            .map(|column| GridColumnSpec::new(format!("C{column}"), 60.0, false))
            .collect(),
        model,
    )
    .into_windowed(
        DataGridViewport::new(240.0, 120.0, 20.0),
        move |_, _| {
            *built.borrow_mut() += 1;
            Element::text("")
        },
        &UiConfig::new(),
    )
}

#[test]
fn actual_ui_accepts_8192_cells_and_rejects_1024_times_nine_before_building() -> anyhow::Result<()>
{
    for rows in [8, 9] {
        let built = Rc::new(RefCell::new(0));
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(
            &mut scene,
            budget_projection(rows, 1024, 1024, Rc::clone(&built))?,
        )?;
        let result = ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0);
        if rows == 8 {
            result?;
            assert_eq!(*built.borrow(), 8192);
            assert_eq!(
                ui.children(ui.find_by_key("rows").context("body")?)
                    .context("rows")?
                    .len(),
                8
            );
        } else {
            assert!(matches!(result, Err(UiError::VirtualWindowLimit)));
            assert_eq!(*built.borrow(), 0);
        }
    }
    Ok(())
}

#[test]
fn actual_ui_rechecks_fractional_scroll_overscan_before_new_cells_build() -> anyhow::Result<()> {
    let built = Rc::new(RefCell::new(0));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        budget_projection(1000, 600, 600, Rc::clone(&built))?,
    )?;
    ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0)?;
    assert_eq!(*built.borrow(), 9 * 600);
    let body = ui.find_by_key("rows").context("body")?;
    assert!(ui.scroll_to(body, 80.5));
    // Real fixed_window: floor(80.5/20)-4 .. ceil(180.5/20)+4 = 0..14.
    assert!(matches!(
        ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0),
        Err(UiError::VirtualWindowLimit)
    ));
    assert_eq!(*built.borrow(), 9 * 600);
    Ok(())
}

#[test]
fn actual_ui_counts_visible_columns_of_a_large_two_axis_source() -> anyhow::Result<()> {
    let built = Rc::new(RefCell::new(0));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        budget_projection(10_000, 1024, 1, Rc::clone(&built))?,
    )?;
    ui.sync(&mut scene, PhysicalSize::new(240, 120), 1.0)?;
    assert_eq!(*built.borrow(), 54);
    assert_eq!(
        ui.table_dimensions(ui.view().context("table")?),
        Some((10_001, 1024))
    );
    Ok(())
}

#[test]
fn actual_ui_checks_the_resulting_height_after_projection_is_resized() -> anyhow::Result<()> {
    let built = Rc::new(RefCell::new(0));
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let table = budget_projection(1000, 600, 600, Rc::clone(&built))?.height(320.0);
    ui.set_view(&mut scene, table)?;
    assert!(matches!(
        ui.sync(&mut scene, PhysicalSize::new(240, 320), 1.0),
        Err(UiError::VirtualWindowLimit)
    ));
    assert_eq!(*built.borrow(), 0);
    Ok(())
}
