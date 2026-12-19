//! Fixed Viva 0.6.12 geometry contracts plus real mounted input/preview behavior.
//! Expected coordinates are hand calculated from the published contract, never from Apex output.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use anyhow::{Context, Result};
use apex::components::widgets::DockView;
use apex::components::{
    DockArea, DockFit, DockLayoutError, DockPanel, DockPlacement, DockWorkspace, Element,
    PointerInput, Role, Ui, UiConfig, dock_drop_at, dock_preview, layout_dock,
};
use apex::core::{PhysicalSize, Point, Rect};
use apex::layout::style::Position;
use apex::layout::style_helpers::length;
use apex::layout::{Size, Style};
use apex::reactive::Reactive;
use apex::scene::Scene;
use apex::text::TextSystem;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Result<Rect> {
    Rect::from_xywh(x, y, width, height).context("test rectangle has positive finite area")
}
fn edges(actual: Option<Rect>, expected: [f32; 4]) -> Result<()> {
    let actual = actual.context("expected positive-area rectangle")?.edges();
    for (actual, expected) in actual.into_iter().zip(expected) {
        assert!(
            (actual - expected).abs() <= 0.001,
            "coordinate {actual}, expected {expected}"
        );
    }
    Ok(())
}
fn panel(id: &str, area: DockArea, extent: f32, fit: DockFit) -> DockPanel {
    DockPanel::new(id, id, area, extent)
        .with_preferred_extent(extent)
        .with_fit(fit)
}

#[test]
fn viva_full_height_sides_and_center_column_have_fixed_coordinates() -> Result<()> {
    let bounds = rect(40.0, 30.0, 1000.0, 600.0)?;
    let panels = [
        panel("left", DockArea::Left, 200.0, DockFit::default()),
        panel("right-outer", DockArea::Right, 300.0, DockFit::default()),
        panel("right-inner", DockArea::Right, 100.0, DockFit::default()),
        panel(
            "bottom",
            DockArea::Bottom,
            150.0,
            DockFit::new(0.0, 100.0, 0.0, 0),
        ),
    ];
    let mut out = [DockPlacement::default(); 4];
    edges(
        layout_dock(Some(bounds), [200.0, 100.0], 1.0, &panels, &mut out)?,
        [241.0, 30.0, 638.0, 479.0],
    )?;
    for (placement, panel, divider) in [
        (
            out[0],
            [40.0, 30.0, 240.0, 630.0],
            [240.0, 30.0, 241.0, 630.0],
        ),
        (
            out[1],
            [740.0, 30.0, 1040.0, 630.0],
            [739.0, 30.0, 740.0, 630.0],
        ),
        (
            out[2],
            [639.0, 30.0, 739.0, 630.0],
            [638.0, 30.0, 639.0, 630.0],
        ),
        (
            out[3],
            [241.0, 480.0, 638.0, 630.0],
            [241.0, 479.0, 638.0, 480.0],
        ),
    ] {
        assert!(placement.docked());
        edges(placement.panel(), panel)?;
        edges(placement.divider(), divider)?;
    }
    Ok(())
}

#[test]
fn viva_rank_shrinks_to_248_then_drops_below_150_and_preserves_source_order() -> Result<()> {
    let panels = [
        panel(
            "right",
            DockArea::Right,
            300.0,
            DockFit::new(150.0, 0.0, 0.0, 1),
        ),
        panel("left", DockArea::Left, 250.0, DockFit::default()),
    ];
    let mut out = [DockPlacement::default(); 2];
    edges(
        layout_dock(
            Some(rect(0.0, 0.0, 900.0, 500.0)?),
            [400.0, 100.0],
            1.0,
            &panels,
            &mut out,
        )?,
        [251.0, 0.0, 651.0, 500.0],
    )?;
    edges(out[0].panel(), [652.0, 0.0, 900.0, 500.0])?;
    edges(out[1].panel(), [0.0, 0.0, 250.0, 500.0])?;
    edges(
        layout_dock(
            Some(rect(0.0, 0.0, 800.0, 500.0)?),
            [400.0, 100.0],
            1.0,
            &panels,
            &mut out,
        )?,
        [251.0, 0.0, 800.0, 500.0],
    )?;
    assert_eq!(out[0], DockPlacement::default());
    assert!(out[1].docked());
    let reordered = [
        panel(
            "outer",
            DockArea::Left,
            200.0,
            DockFit::new(0.0, 0.0, 0.0, 2),
        ),
        panel("inner", DockArea::Left, 100.0, DockFit::default()),
    ];
    edges(
        layout_dock(
            Some(rect(0.0, 0.0, 600.0, 300.0)?),
            [250.0, 100.0],
            1.0,
            &reordered,
            &mut out,
        )?,
        [302.0, 0.0, 600.0, 300.0],
    )?;
    edges(out[0].panel(), [0.0, 0.0, 200.0, 300.0])?;
    edges(out[1].panel(), [201.0, 0.0, 301.0, 300.0])?;
    Ok(())
}

#[test]
fn viva_keep_and_bottom_span_contracts_use_independent_numeric_results() -> Result<()> {
    let keep = [
        panel(
            "right",
            DockArea::Right,
            300.0,
            DockFit::new(0.0, 0.0, 600.0, 0),
        ),
        panel(
            "left",
            DockArea::Left,
            300.0,
            DockFit::new(0.0, 0.0, 0.0, 1),
        ),
    ];
    let mut out = [DockPlacement::default(); 3];
    edges(
        layout_dock(
            Some(rect(0.0, 0.0, 800.0, 500.0)?),
            [200.0, 100.0],
            1.0,
            &keep,
            &mut out,
        )?,
        [301.0, 0.0, 800.0, 500.0],
    )?;
    assert!(!out[0].docked());
    let bottom = [
        panel(
            "first",
            DockArea::Bottom,
            200.0,
            DockFit::new(0.0, 300.0, 0.0, 0),
        ),
        panel(
            "second",
            DockArea::Bottom,
            120.0,
            DockFit::new(0.0, 300.0, 0.0, 0),
        ),
        panel(
            "third",
            DockArea::Bottom,
            160.0,
            DockFit::new(0.0, 300.0, 0.0, 1),
        ),
    ];
    edges(
        layout_dock(
            Some(rect(0.0, 0.0, 900.0, 600.0)?),
            [100.0, 100.0],
            1.0,
            &bottom,
            &mut out,
        )?,
        [0.0, 0.0, 900.0, 399.0],
    )?;
    edges(out[0].panel(), [0.0, 400.0, 449.5, 600.0])?;
    edges(out[1].panel(), [450.5, 400.0, 900.0, 600.0])?;
    assert_eq!(out[2], DockPlacement::default());
    Ok(())
}

#[test]
fn apex_top_floating_and_safe_storage_extend_the_viva_three_edges() -> Result<()> {
    let bounds = rect(0.0, 0.0, 800.0, 600.0)?;
    let panels = [
        panel("left", DockArea::Left, 100.0, DockFit::default()),
        panel("top", DockArea::Top, 80.0, DockFit::new(0.0, 200.0, 0.0, 0)),
        panel(
            "bottom",
            DockArea::Bottom,
            120.0,
            DockFit::new(0.0, 200.0, 0.0, 0),
        ),
        panel("floating", DockArea::Floating, 180.0, DockFit::default()),
    ];
    let mut out = [DockPlacement::default(); 5];
    edges(
        layout_dock(Some(bounds), [200.0, 100.0], 1.0, &panels, &mut out)?,
        [101.0, 81.0, 800.0, 479.0],
    )?;
    edges(out[1].panel(), [101.0, 0.0, 800.0, 80.0])?;
    assert_eq!(out[3], DockPlacement::default());
    let sentinel = out[0];
    out[4] = sentinel;
    assert_eq!(
        layout_dock(None, [200.0, 100.0], 1.0, &panels, &mut out)?,
        None
    );
    assert!(
        out[..4]
            .iter()
            .all(|placement| *placement == DockPlacement::default())
    );
    assert_eq!(out[4], sentinel);
    assert_eq!(
        layout_dock(Some(bounds), [0.0; 2], 0.0, &panels, &mut out[..3]),
        Err(DockLayoutError::OutputTooShort)
    );
    assert_eq!(out[4], sentinel);
    let seventeen = vec![panels[0].clone(); 17];
    let mut output = vec![sentinel; 17];
    assert_eq!(
        layout_dock(Some(bounds), [0.0; 2], 0.0, &seventeen, &mut output),
        Err(DockLayoutError::TooManyPanels)
    );
    assert!(output.iter().all(|placement| *placement == sentinel));
    let sixteen = vec![panel("small", DockArea::Left, 1.0, DockFit::default()); 16];
    edges(
        layout_dock(
            Some(bounds),
            [200.0, 100.0],
            0.0,
            &sixteen,
            &mut output[..16],
        )?,
        [16.0, 0.0, 800.0, 600.0],
    )?;
    assert!(output[..16].iter().all(|placement| placement.docked()));
    Ok(())
}

#[test]
fn varied_finite_geometry_stays_inside_and_preserves_content_without_overlap() -> Result<()> {
    let panels = [
        panel(
            "left",
            DockArea::Left,
            180.0,
            DockFit::new(64.0, 0.0, 0.0, 0),
        ),
        panel(
            "right",
            DockArea::Right,
            200.0,
            DockFit::new(80.0, 0.0, 0.0, 1),
        ),
        panel("top", DockArea::Top, 70.0, DockFit::new(40.0, 80.0, 0.0, 0)),
        panel(
            "bottom",
            DockArea::Bottom,
            90.0,
            DockFit::new(50.0, 80.0, 0.0, 0),
        ),
    ];
    for width in [120.0, 360.0, 900.0] {
        for height in [100.0, 500.0] {
            for gap in [0.0, 1.0, 8.0] {
                let bounds = rect(17.0, 23.0, width, height)?;
                let mut out = [DockPlacement::default(); 4];
                let content = layout_dock(Some(bounds), [100.0, 80.0], gap, &panels, &mut out)?
                    .context("central minimum remains positive")?;
                assert!(content.size()[0] >= 100.0 && content.size()[1] >= 80.0);
                let mut rectangles = vec![content];
                for placement in out {
                    if !placement.docked() {
                        assert_eq!(placement, DockPlacement::default());
                    }
                    rectangles.extend(placement.panel());
                    rectangles.extend(placement.divider());
                }
                let [left, top, right, bottom] = bounds.edges();
                for (i, area) in rectangles.iter().enumerate() {
                    let [l, t, r, b] = area.edges();
                    assert!(l >= left && t >= top && r <= right + 0.001 && b <= bottom + 0.001);
                    for other in &rectangles[i + 1..] {
                        assert!(area.intersect(*other).is_none());
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn viva_half_open_drop_edges_corner_ties_and_preview_are_fixed() -> Result<()> {
    let bounds = rect(100.0, 50.0, 800.0, 600.0)?;
    for (x, y, edge) in [
        (110.0, 300.0, Some(DockArea::Left)),
        (890.0, 300.0, Some(DockArea::Right)),
        (500.0, 640.0, Some(DockArea::Bottom)),
        (500.0, 300.0, None),
        (110.0, 645.0, Some(DockArea::Bottom)),
        (110.0, 640.0, Some(DockArea::Left)),
        (890.0, 640.0, Some(DockArea::Right)),
        (900.0, 300.0, None),
        (500.0, 650.0, None),
        (50.0, 300.0, None),
        (500.0, 50.0, None),
        (140.0, 300.0, Some(DockArea::Left)),
    ] {
        assert_eq!(
            dock_drop_at(bounds, Point::new(x, y), 40.0),
            edge,
            "point {x},{y}"
        );
    }
    assert_eq!(dock_drop_at(bounds, Point::new(100.0, 300.0), -1.0), None);
    assert_eq!(
        dock_drop_at(bounds, Point::new(f64::NAN, 300.0), 40.0),
        None
    );
    let bounds = rect(10.0, 20.0, 800.0, 500.0)?;
    for (area, expected) in [
        (DockArea::Left, [10.0, 20.0, 190.0, 520.0]),
        (DockArea::Right, [630.0, 20.0, 810.0, 520.0]),
        (DockArea::Bottom, [10.0, 340.0, 810.0, 520.0]),
    ] {
        edges(dock_preview(bounds, area, 180.0), expected)?;
        edges(dock_preview(bounds, area, 1000.0), bounds.edges())?;
    }
    assert_eq!(dock_preview(bounds, DockArea::Floating, 180.0), None);
    assert_eq!(dock_preview(bounds, DockArea::Left, f32::NAN), None);
    assert_eq!(dock_preview(bounds, DockArea::Left, -1.0), None);
    Ok(())
}

#[test]
fn persistence_keeps_old_bytes_and_roundtrips_new_constraints_and_small_extents() -> Result<()> {
    let legacy = "left|Navigator|left|220.00\nfloating|Tool|floating|200.00\n";
    assert_eq!(
        DockWorkspace::deserialize_layout(legacy)
            .map_err(anyhow::Error::msg)?
            .serialize_layout(),
        legacy
    );
    let mut workspace = DockWorkspace::new();
    let dock = DockPanel::new("bottom", "Output", DockArea::Bottom, 52.0)
        .with_preferred_extent(52.125)
        .with_fit(DockFit::new(48.25, 80.5, 96.0, 2));
    workspace.add_panel(dock.clone());
    let serialized = workspace.serialize_layout();
    assert_eq!(serialized, "bottom|Output|bottom|52.125|48.25|80.5|96|2\n");
    let restored = DockWorkspace::deserialize_layout(&serialized).map_err(anyhow::Error::msg)?;
    assert_eq!(restored.panel("bottom"), Some(&dock));
    assert_eq!(restored.serialize_layout(), serialized);
    assert!(DockWorkspace::deserialize_layout("bad|Bad|left|200|1|2|3|256\n").is_err());
    assert!(DockWorkspace::deserialize_layout("bad|Bad|left|200|1|2\n").is_err());
    assert!(DockWorkspace::deserialize_layout("bad|Bad|left|NaN|1|2|3|0\n").is_err());
    assert_eq!(
        DockFit::new(f32::NAN, -1.0, f32::INFINITY, 0),
        DockFit::default()
    );
    Ok(())
}

fn fonts() -> Result<TextSystem> {
    let mut fonts = TextSystem::without_system_fonts();
    fonts.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    Ok(fonts)
}

fn settle(ui: &mut Ui, scene: &mut Scene, graph: &Reactive, viewport: PhysicalSize) -> Result<()> {
    for _ in 0..16 {
        graph.flush(64);
        if !ui.apply_component_updates(scene)? {
            ui.sync(scene, viewport, 1.0)?;
            return Ok(());
        }
    }
    anyhow::bail!("dock component did not settle within the callback budget")
}

#[test]
fn mounted_dock_places_content_and_reactive_preview_then_commits_one_header_drop() -> Result<()> {
    let config = UiConfig::new();
    let bounds = rect(40.0, 30.0, 1000.0, 600.0)?;
    let mut workspace = DockWorkspace::new();
    workspace.add_panel(panel("left", DockArea::Left, 200.0, DockFit::default()));
    workspace.add_panel(panel("right", DockArea::Right, 300.0, DockFit::default()));
    workspace.add_panel(panel(
        "bottom",
        DockArea::Bottom,
        150.0,
        DockFit::new(0.0, 100.0, 0.0, 0),
    ));
    let drops = Rc::new(RefCell::new(Vec::new()));
    let actions = Rc::new(Cell::new(0));
    let drop_log = Rc::clone(&drops);
    let click = Rc::clone(&actions);
    let dock = DockView::new(workspace);
    let view = dock.view_in(
        bounds,
        &config,
        move || {
            let click = Rc::clone(&click);
            Element::column([
                Element::button("Content action", move || click.set(click.get() + 1))
                    .key("content-action")
                    .width(120.0)
                    .height(36.0),
            ])
        },
        |_| Element::text("Panel body"),
        move |id, area| drop_log.borrow_mut().push((id.to_owned(), area)),
    )?;
    let mut style = Style {
        position: Position::Absolute,
        size: Size {
            width: length(1000.0),
            height: length(600.0),
        },
        ..Style::default()
    };
    style.inset.left = length(40.0);
    style.inset.top = length(30.0);
    let mut scene = Scene::default();
    let graph = Reactive::default();
    let mut ui = Ui::with_reactive(&mut scene, fonts()?, graph.clone())?;
    ui.set_view(&mut scene, view.layout(style))?;
    let viewport = PhysicalSize::new(1100, 700);
    settle(&mut ui, &mut scene, &graph, viewport)?;
    let left = ui
        .find_by_key("dock-panel:left")
        .context("mounted left panel")?;
    let header = ui
        .find_by_key("dock-header:left")
        .context("mounted header")?;
    assert_eq!(ui.role(left), Some(Role::TabPanel));
    assert_eq!(ui.role(header), Some(Role::Tab));
    edges(ui.bounds(left), [40.0, 30.0, 240.0, 630.0])?;
    edges(
        ui.bounds(ui.find_by_key("dock-content").context("mounted center")?),
        [241.0, 30.0, 739.0, 479.0],
    )?;
    let action = ui
        .find_by_key("content-action")
        .context("body key preserved")?;
    let [x, y, ..] = ui.bounds(action).context("mounted action")?.edges();
    let at = Point::new(f64::from(x + 8.0), f64::from(y + 8.0));
    ui.pointer_input(PointerInput::Down { extend: false }, Some(at))?;
    ui.pointer_input(PointerInput::Up, Some(at))?;
    assert_eq!(actions.get(), 1);
    assert!(drops.borrow().is_empty());
    ui.pointer_input(
        PointerInput::Down { extend: false },
        Some(Point::new(50.0, 45.0)),
    )?;
    ui.pointer_input(PointerInput::Move, Some(Point::new(1035.0, 300.0)))?;
    settle(&mut ui, &mut scene, &graph, viewport)?;
    let preview = ui
        .find_by_key("dock-drop-preview")
        .context("tracked drag rerender mounted preview")?;
    assert_eq!(ui.find_by_key("dock-header:left"), Some(header));
    assert_eq!(ui.role(preview), Some(Role::Presentation));
    edges(ui.bounds(preview), [840.0, 30.0, 1040.0, 630.0])?;
    ui.pointer_input(PointerInput::Up, Some(Point::new(1035.0, 300.0)))?;
    settle(&mut ui, &mut scene, &graph, viewport)?;
    assert_eq!(*drops.borrow(), vec![("left".to_owned(), DockArea::Right)]);
    assert!(ui.find_by_key("dock-drop-preview").is_none());
    ui.pointer_input(PointerInput::Up, Some(Point::new(1035.0, 300.0)))?;
    assert_eq!(drops.borrow().len(), 1);
    Ok(())
}

#[test]
fn nested_static_parent_keeps_dock_bounds_clicks_and_drag_in_local_coordinates() -> Result<()> {
    let bounds = rect(20.0, 80.0, 600.0, 400.0)?;
    let mut workspace = DockWorkspace::new();
    workspace.add_panel(panel("left", DockArea::Left, 100.0, DockFit::default()));
    let actions = Rc::new(Cell::new(0));
    let clicked = Rc::clone(&actions);
    let drops = Rc::new(RefCell::new(Vec::new()));
    let dropped = Rc::clone(&drops);
    let view = DockView::new(workspace).view_in(
        bounds,
        &UiConfig::new(),
        move || {
            let clicked = Rc::clone(&clicked);
            Element::column([Element::button("Nested action", move || {
                clicked.set(clicked.get() + 1)
            })
            .key("nested-action")
            .width(120.0)
            .height(36.0)])
        },
        |_| Element::column([]),
        move |id, edge| dropped.borrow_mut().push((id.to_owned(), edge)),
    )?;
    let parent = Element::column([Element::column([]).height(50.0).flex_shrink(0.0), view])
        .width(640.0)
        .height(520.0)
        .padding(20.0)
        .gap(10.0);
    let mut scene = Scene::default();
    let graph = Reactive::default();
    let mut ui = Ui::with_reactive(&mut scene, fonts()?, graph.clone())?;
    ui.set_view(&mut scene, parent)?;
    let viewport = PhysicalSize::new(640, 520);
    settle(&mut ui, &mut scene, &graph, viewport)?;
    let left = ui.find_by_key("dock-panel:left").context("nested panel")?;
    let center = ui.find_by_key("dock-content").context("nested center")?;
    edges(ui.bounds(left), [20.0, 80.0, 120.0, 480.0])?;
    edges(ui.bounds(center), [121.0, 80.0, 620.0, 480.0])?;
    let at = Some(Point::new(130.0, 90.0));
    ui.pointer_input(PointerInput::Down { extend: false }, at)?;
    ui.pointer_input(PointerInput::Up, at)?;
    assert_eq!(actions.get(), 1);
    ui.pointer_input(
        PointerInput::Down { extend: false },
        Some(Point::new(30.0, 90.0)),
    )?;
    ui.pointer_input(PointerInput::Move, Some(Point::new(615.0, 280.0)))?;
    settle(&mut ui, &mut scene, &graph, viewport)?;
    let preview = ui
        .find_by_key("dock-drop-preview")
        .context("nested preview")?;
    edges(ui.bounds(preview), [520.0, 80.0, 620.0, 480.0])?;
    ui.pointer_input(PointerInput::Up, Some(Point::new(615.0, 280.0)))?;
    settle(&mut ui, &mut scene, &graph, viewport)?;
    assert_eq!(*drops.borrow(), vec![("left".to_owned(), DockArea::Right)]);
    assert!(ui.find_by_key("dock-drop-preview").is_none());
    Ok(())
}

#[test]
fn mounted_dock_cancel_and_outside_release_remove_preview_without_a_drop() -> Result<()> {
    let mut workspace = DockWorkspace::new();
    workspace.add_panel(panel("left", DockArea::Left, 100.0, DockFit::default()));
    let drops = Rc::new(Cell::new(0));
    let dropped = Rc::clone(&drops);
    let bounds = rect(0.0, 0.0, 600.0, 400.0)?;
    let view = DockView::new(workspace).view_in(
        bounds,
        &UiConfig::new(),
        || Element::column([]),
        |_| Element::column([]),
        move |_, _| dropped.set(dropped.get() + 1),
    )?;
    let mut scene = Scene::default();
    let graph = Reactive::default();
    let mut ui = Ui::with_reactive(&mut scene, fonts()?, graph.clone())?;
    ui.set_view(&mut scene, view)?;
    let viewport = PhysicalSize::new(600, 400);
    settle(&mut ui, &mut scene, &graph, viewport)?;
    for cancel in [true, false] {
        ui.pointer_input(
            PointerInput::Down { extend: false },
            Some(Point::new(10.0, 10.0)),
        )?;
        ui.pointer_input(PointerInput::Move, Some(Point::new(590.0, 200.0)))?;
        settle(&mut ui, &mut scene, &graph, viewport)?;
        assert!(ui.find_by_key("dock-drop-preview").is_some());
        if cancel {
            ui.pointer_input(PointerInput::Cancel, None)?;
        } else {
            ui.pointer_input(PointerInput::Up, Some(Point::new(600.0, 200.0)))?;
        }
        settle(&mut ui, &mut scene, &graph, viewport)?;
        assert!(ui.find_by_key("dock-drop-preview").is_none());
        assert_eq!(drops.get(), 0);
    }
    ui.set_view(&mut scene, Element::column([]))?;
    settle(&mut ui, &mut scene, &graph, viewport)?;
    ui.pointer_input(PointerInput::Move, Some(Point::new(590.0, 200.0)))?;
    ui.pointer_input(PointerInput::Up, Some(Point::new(590.0, 200.0)))?;
    settle(&mut ui, &mut scene, &graph, viewport)?;
    assert!(ui.find_by_key("dock-drop-preview").is_none());
    assert_eq!(drops.get(), 0);
    ui.unmount(&mut scene)?;
    Ok(())
}

fn settle_at_scale(
    ui: &mut Ui,
    scene: &mut Scene,
    graph: &Reactive,
    viewport: PhysicalSize,
    scale: f64,
) -> Result<()> {
    for _ in 0..16 {
        graph.flush(64);
        if !ui.apply_component_updates(scene)? {
            ui.sync(scene, viewport, scale)?;
            return Ok(());
        }
    }
    anyhow::bail!("dock component did not settle within the callback budget")
}

#[test]
fn mounted_dock_preserves_exact_logical_coordinates_at_fractional_dpi() -> Result<()> {
    let config = UiConfig::new();
    let bounds = rect(40.0, 30.0, 1000.0, 600.0)?;
    let mut workspace = DockWorkspace::new();
    workspace.add_panel(panel("p0", DockArea::Left, 200.0, DockFit::default()));
    workspace.add_panel(panel("p1", DockArea::Right, 300.0, DockFit::default()));
    workspace.add_panel(panel("p2", DockArea::Right, 100.0, DockFit::default()));
    workspace.add_panel(panel(
        "p3",
        DockArea::Bottom,
        150.0,
        DockFit::new(0.0, 100.0, 0.0, 0),
    ));
    let drops = Rc::new(RefCell::new(Vec::new()));
    let drop_log = Rc::clone(&drops);
    let view = DockView::new(workspace).view_in(
        bounds,
        &config,
        || Element::column([]),
        |_| Element::column([]),
        move |id, edge| drop_log.borrow_mut().push((id.to_owned(), edge)),
    )?;
    let mut placed_style = Style {
        position: Position::Absolute,
        ..Style::default()
    };
    placed_style.inset.left = length(40.0);
    placed_style.inset.top = length(30.0);
    let root = Element::column([view.layout(placed_style)])
        .width(1100.0)
        .height(700.0);
    let mut scene = Scene::default();
    let graph = Reactive::default();
    let mut ui = Ui::with_reactive(&mut scene, fonts()?, graph.clone())?;
    ui.set_view(&mut scene, root)?;
    for scale in [1.25_f64, 1.5_f64, 1.75_f64] {
        let viewport = PhysicalSize::new(
            (1100.0 * scale).round() as u32,
            (700.0 * scale).round() as u32,
        );
        settle_at_scale(&mut ui, &mut scene, &graph, viewport, scale)?;
        edges(
            ui.bounds(ui.find_by_key("dock-content").context("content")?),
            [241.0, 30.0, 638.0, 479.0],
        )?;
        for (panel_key, panel_rect, div_key, div_rect) in [
            (
                "dock-panel:p0",
                [40.0, 30.0, 240.0, 630.0],
                "dock-divider:p0",
                [240.0, 30.0, 241.0, 630.0],
            ),
            (
                "dock-panel:p1",
                [740.0, 30.0, 1040.0, 630.0],
                "dock-divider:p1",
                [739.0, 30.0, 740.0, 630.0],
            ),
            (
                "dock-panel:p2",
                [639.0, 30.0, 739.0, 630.0],
                "dock-divider:p2",
                [638.0, 30.0, 639.0, 630.0],
            ),
            (
                "dock-panel:p3",
                [241.0, 480.0, 638.0, 630.0],
                "dock-divider:p3",
                [241.0, 479.0, 638.0, 480.0],
            ),
        ] {
            edges(
                ui.bounds(ui.find_by_key(panel_key).context(panel_key)?),
                panel_rect,
            )?;
            edges(
                ui.bounds(ui.find_by_key(div_key).context(div_key)?),
                div_rect,
            )?;
        }
    }
    ui.unmount(&mut scene)?;
    Ok(())
}
