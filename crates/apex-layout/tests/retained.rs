//! Retained layout tests using real scene identities.

use apex_layout::style::{AlignItems, Direction, Display};
use apex_layout::style_helpers::{fr, length};
use apex_layout::{AvailableSpace, LayoutError, LayoutTree, Measurement, Size, Style};
use apex_scene::{Node, Scene};

fn viewport(width: f32, height: f32) -> Size<AvailableSpace> {
    Size {
        width: AvailableSpace::Definite(width),
        height: AvailableSpace::Definite(height),
    }
}

#[test]
fn fractional_grid_boxes_share_snapped_edges_and_resolve_ancestors()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let grid = scene.insert(Some(root), Node::default())?;
    let left = scene.insert(Some(grid), Node::default())?;
    let right = scene.insert(Some(grid), Node::default())?;
    let mut layout = LayoutTree::new(
        root,
        Style {
            display: Display::Block,
            size: Size {
                width: length(104.0),
                height: length(44.0),
            },
            padding: length(2.0),
            ..Style::default()
        },
    )?;
    layout.append(
        root,
        grid,
        Style {
            display: Display::Grid,
            size: Size {
                width: length(99.0),
                height: length(40.0),
            },
            grid_template_columns: vec![fr(1.0), fr(1.0)],
            ..Style::default()
        },
    )?;
    for child in [left, right] {
        layout.append(grid, child, Style::default())?;
    }
    assert!(layout.rect(left).is_none());
    layout.compute(viewport(104.0, 44.0), |_, _, _| None)?;
    assert_eq!(
        layout.rect(left).map(apex_core::Rect::edges),
        Some([2.0, 2.0, 51.5, 42.0])
    );
    assert_eq!(
        layout.rect(right).map(apex_core::Rect::edges),
        Some([51.5, 2.0, 101.0, 42.0])
    );
    let edge = |id, index| layout.snapped_rect(id, 1.5).map(|rect| rect.edges()[index]);
    assert_eq!(edge(left, 2), edge(right, 0));
    assert!(layout.snapped_rect(left, 0.0).is_none());
    assert!(matches!(layout.remove_leaf(grid), Err(LayoutError::NotRemovable(id)) if id == grid));
    assert!(matches!(
        layout.compute(viewport(f32::NAN, 44.0), |_, _, _| None),
        Err(LayoutError::InvalidExtent(_))
    ));
    layout.remove_leaf(left)?;
    layout.compute(viewport(104.0, 44.0), |_, _, _| None)?;
    assert!(layout.rect(left).is_none());
    assert_eq!(
        layout.rect(right).map(apex_core::Rect::edges),
        Some([2.0, 2.0, 51.5, 42.0])
    );
    Ok(())
}

#[test]
fn intrinsic_content_reuses_cache_and_updates_baseline_in_rtl_row()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let first = scene.insert(Some(root), Node::default())?;
    let second = scene.insert(Some(root), Node::default())?;
    let mut layout = LayoutTree::new(
        root,
        Style {
            size: Size {
                width: length(100.0),
                height: length(48.0),
            },
            direction: Direction::Rtl,
            align_items: AlignItems::BASELINE,
            ..Style::default()
        },
    )?;
    layout.append(root, first, Style::default())?;
    layout.append(root, second, Style::default())?;
    let measure = |width, id| {
        Some(Measurement::with_all(
            Size {
                width: if id == first { width } else { 12.0 },
                height: 16.0,
            },
            Some(if id == first { 11.0 } else { 8.0 }),
        ))
    };
    layout.compute(viewport(100.0, 48.0), |id, _, _| measure(15.0, id))?;
    assert_eq!(
        layout.rect(first).map(apex_core::Rect::edges),
        Some([85.0, 0.0, 100.0, 16.0])
    );
    assert_eq!(
        layout.rect(second).map(apex_core::Rect::edges),
        Some([73.0, 3.0, 85.0, 19.0])
    );
    let mut calls = 0;
    layout.compute(viewport(100.0, 48.0), |id, _, _| {
        calls += 1;
        measure(15.0, id)
    })?;
    assert_eq!(calls, 0);
    layout.invalidate(first)?;
    assert!(layout.rect(first).is_none());
    layout.compute(viewport(100.0, 48.0), |id, _, _| measure(20.0, id))?;
    assert_eq!(
        layout.rect(second).map(apex_core::Rect::edges),
        Some([68.0, 3.0, 80.0, 19.0])
    );
    Ok(())
}

#[test]
fn retained_solution_changes_when_the_available_space_changes()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let mut layout = LayoutTree::new(
        root,
        Style {
            size: Size {
                width: apex_layout::style_helpers::percent(1.0),
                height: length(10.0),
            },
            ..Style::default()
        },
    )?;
    for width in [80.0, 100.0, 80.0] {
        layout.compute(viewport(width, 50.0), |_, _, _| None)?;
        assert_eq!(
            layout.rect(root).map(apex_core::Rect::edges),
            Some([0.0, 0.0, width, 10.0])
        );
    }
    Ok(())
}
