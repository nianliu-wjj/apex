//! A standalone fixed-cell display keeps model, coordinates, and software paint in sync.

use std::time::Duration;

use apex::components::{Direction, Element, Role, UiError, widgets::CellGrid};
use apex::core::{Color, PhysicalSize, Point, Rect};
use apex::reactive::Reactive;
use apex_test::Harness;

#[test]
fn cell_grid_rejects_invalid_writes_and_preserves_snapshots() {
    let mut grid = CellGrid::new(1_000_000, 1_000_000);
    let r = 999_999;
    assert_eq!(grid.get(r, r), Some(' '));
    assert!(grid.set(r, r, '界'));
    let snapshot = grid.clone();
    for invalid in ['\n', '\t', '\0', '\u{2028}', '\u{2029}'] {
        assert!(!grid.set(r, r, invalid));
    }
    assert!(!grid.set(r + 1, r, 'a'));
    assert!(!grid.set(r, r + 1, 'a'));
    assert_eq!(grid.get(r + 1, r), None);
    assert_eq!(grid.get(r, r), Some('界'));
    assert_eq!(grid.get(r, r - 1), Some(' '));
    assert!(grid.set(r, r, ' '));
    assert_eq!(grid.get(r, r), Some(' '));
    assert_eq!(snapshot.get(r, r), Some('界'));

    assert!(matches!(
        CellGrid::new(1, 0).view("Zero columns", [12.0, 20.0]),
        Err(UiError::GridColumns { .. })
    ));
    assert!(matches!(
        grid.view("Invalid row height", [12.0, f32::NAN]),
        Err(UiError::VirtualDimensions { .. })
    ));
    assert!(CellGrid::new(0, 2).view("Empty", [12.0, 20.0]).is_ok());
}

#[test]
fn cell_grid_clips_ink_to_one_cell_and_updates_without_moving_neighbors()
-> Result<(), Box<dyn std::error::Error>> {
    const WIDTH: usize = 72;
    let graph = Reactive::default();
    let mut source = CellGrid::new(2, 4);
    assert!(source.set(0, 2, 'A'));
    assert!(source.set(1, 1, 'B'));
    let model = graph.signal(source);
    let mut harness = Harness::new(
        PhysicalSize::new(WIDTH as u32, 72),
        1.5,
        Color::rgb(255, 255, 255),
        graph,
        {
            let model = model.clone();
            move || {
                let model = model.clone();
                Element::component(move |_| {
                    let view = model
                        .get()
                        .view("Fixed output", [6.0, 20.0])?
                        .width(24.0)
                        .height(40.0);
                    Ok(Element::column([view]).direction(Direction::Rtl))
                })
            }
        },
    )?;
    let query = harness.query()?;
    let viewport = query.find_by_label("Fixed output").ok_or("grid")?;
    let neighbor = query.find_by_label("A").ok_or("first row marker")?;
    let below = query.find_by_label("B").ok_or("second row marker")?;
    let [left, top, ..] = query.bounds(viewport).ok_or("viewport bounds")?.edges();
    assert_eq!(query.role(viewport), Some(Role::VirtualGrid));
    assert_eq!(
        query.bounds(neighbor),
        Rect::from_xywh(left + 12.0, top, 6.0, 20.0)
    );
    assert_eq!(
        query.bounds(below),
        Rect::from_xywh(left + 6.0, top + 20.0, 6.0, 20.0)
    );
    let pixels_before = harness.pixels().to_vec();

    model.update(|grid| assert!(grid.set(0, 1, 'W')));
    assert!(harness.run_frame()?);
    let query = harness.query()?;
    assert_eq!(query.find_by_label("A"), Some(neighbor));
    assert_eq!(query.find_by_label("B"), Some(below));
    let updated = query.find_by_label("W").ok_or("written cell")?;
    assert_eq!(
        query.bounds(updated),
        Rect::from_xywh(left + 6.0, top, 6.0, 20.0)
    );
    let x = ((left + 6.0) * 1.5) as usize;
    let y = (top * 1.5) as usize;
    let mut changed = 0;
    for (index, (&before, &after)) in pixels_before.iter().zip(harness.pixels()).enumerate() {
        if before != after {
            changed += 1;
            assert!((x..x + 9).contains(&(index % WIDTH)));
            assert!((y..y + 30).contains(&(index / WIDTH)));
        }
    }
    assert!(changed > 0, "the write must render visible ink");

    model.update(|grid| assert!(grid.set(0, 1, ' ')));
    assert!(harness.run_frame()?);
    assert_eq!(harness.pixels(), pixels_before);
    harness.advance(Duration::from_secs(1));
    assert!(!harness.run_frame()?);
    Ok(())
}

#[test]
fn cell_grid_mounts_offscreen_values_on_demand_and_handles_empty_grids()
-> Result<(), Box<dyn std::error::Error>> {
    let mut grid = CellGrid::new(1_000_000, 1_000_000);
    assert!(grid.set(30, 1, '#'));
    let mut harness = Harness::new(
        PhysicalSize::new(120, 100),
        1.0,
        Color::rgb(255, 255, 255),
        Reactive::default(),
        move || {
            let grid = grid.clone();
            Element::component(move |_| {
                Ok(Element::column([
                    grid.view("Long output", [20.0, 20.0])?
                        .width(60.0)
                        .height(60.0),
                    CellGrid::new(0, 4)
                        .view("Empty output", [20.0, 20.0])?
                        .width(60.0)
                        .height(30.0),
                ]))
            })
        },
    )?;
    let query = harness.query()?;
    assert!(query.find_by_label("#").is_none());
    assert_eq!(
        query.role(query.find_by_label("Empty output").ok_or("empty grid")?),
        Some(Role::VirtualGrid)
    );
    assert!(query.all_nodes().len() < 150);
    assert!(harness.scroll(Point::new(25.0, 25.0), 600.0)?);
    let query = harness.query()?;
    let found = query.find_by_label("#").ok_or("scrolled marker")?;
    assert_eq!(query.bounds(found), Rect::from_xywh(20.0, 0.0, 20.0, 20.0));
    assert!(query.all_nodes().len() < 180);
    Ok(())
}
