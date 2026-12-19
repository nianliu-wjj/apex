//! Wave 6 Diff(LCS)/DataGrid(列显隐+分页+CSV+内联编辑)/primitives_v2/views_v2/inputs/Dock 综合测试。

use apex::components::widgets::inputs::{
    CalendarDate, CalendarModel, RangeSliderModel, calendar_view, range_slider_view,
};
use apex::components::widgets::primitives_v2::{
    DynamicInputModel, GridColSpec, InputTagModel, LoadingBarModel, PopconfirmModel,
    discrete_slider_view, dynamic_input_view, equation_view, grid_row_24_with_children,
    input_tag_view, loading_bar_view, popconfirm_view, segmented_view, split_pane_view,
    typography_heading,
};
use apex::components::widgets::views_v2::{
    DataGridView, DiffViewModel, GridColumnSpec, JsonTreeModel, PropertyField, PropertyGridModel,
    diff_side_by_side_view, diff_view, json_tree_view, menu_bar_model_view, property_grid_view,
};
use apex::components::{
    CellEditSession, DataGridModel, DockArea, Element, KeyedRow, MenuBarItem, MenuBarModel, Ui,
    UiConfig, dock_drop_at_all_edges,
};
use apex::core::{PhysicalSize, Point, Rect};
use apex::scene::Scene;
use apex::text::TextSystem;

#[derive(Debug, Clone)]
struct SampleRow {
    id: u32,
    name: String,
    score: String,
}

impl KeyedRow<u32> for SampleRow {
    fn row_key(&self) -> u32 {
        self.id
    }
}

#[test]
fn lcs_diff_preserves_alignment_after_head_insertion_and_builds_side_by_side() {
    let old = "line1\nline2\nline3";
    let new = "inserted\nline1\nline2\nline3";
    let diff = DiffViewModel::unified(old, new);
    // 真实 LCS：只应有 1 条新增行与 3 条保持不变行，绝不把 line1/2/3 全标为删除+新增！
    let added = diff.lines().iter().filter(|l| l.starts_with("+ ")).count();
    let removed = diff.lines().iter().filter(|l| l.starts_with("- ")).count();
    let unchanged = diff.lines().iter().filter(|l| l.starts_with("  ")).count();
    assert_eq!(added, 1);
    assert_eq!(removed, 0);
    assert_eq!(unchanged, 3);
    assert_eq!(diff.side_by_side_rows().len(), 4);
    assert!(diff.side_by_side_rows()[0].is_changed());
    assert!(!diff.side_by_side_rows()[1].is_changed());
}

#[test]
fn datagrid_visibility_pagination_csv_and_views_mount_cleanly()
-> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let mut model = DataGridModel::new(vec![
        SampleRow {
            id: 1,
            name: String::from("Alpha, Inc."),
            score: String::from("98"),
        },
        SampleRow {
            id: 2,
            name: String::from("Beta"),
            score: String::from("85"),
        },
        SampleRow {
            id: 3,
            name: String::from("Gamma"),
            score: String::from("91"),
        },
    ]);
    assert_eq!(model.total_pages(2), 2);
    assert_eq!(model.page_rows(1, 2).len(), 2);
    assert_eq!(model.page_rows(2, 2).len(), 1);

    model.set_column_visible(1, false);
    assert!(!model.is_column_visible(1));
    let csv = model.export_csv(&["ID", "Name", "Score"], |r| {
        vec![r.id.to_string(), r.name.clone(), r.score.clone()]
    });
    assert!(csv.starts_with("ID,Score\n1,98\n"));
    model.set_column_visible(1, true);
    let csv_full = model.export_csv(&["ID", "Name", "Score"], |r| {
        vec![r.id.to_string(), r.name.clone(), r.score.clone()]
    });
    assert!(csv_full.contains("\"Alpha, Inc.\""));

    let dg_view = DataGridView::new(
        vec![
            GridColumnSpec::new("ID", 60.0, true),
            GridColumnSpec::new("Name", 140.0, false),
            GridColumnSpec::new("Score", 80.0, false),
        ],
        model,
    );
    let edit = CellEditSession::new();
    let dg_el = dg_view.view_columns(
        &cfg,
        |r, col| match col {
            0 => r.id.to_string(),
            1 => r.name.clone(),
            _ => r.score.clone(),
        },
        Some(&edit),
        |_| {},
        |_| {},
        |_| {},
    );

    let mut mb = MenuBarModel::new(vec![
        MenuBarItem::new("file", "File").with_children(vec![MenuBarItem::new("open", "Open")]),
        MenuBarItem::new("edit", "Edit"),
    ]);
    mb.open_menu(0);

    let pg = PropertyGridModel::new(vec![
        PropertyField::new("Layout", "width", "320"),
        PropertyField::new("Style", "radius", "8"),
    ]);
    let jt = JsonTreeModel::from_entries(vec![("root", "{}"), ("root.version", "0.1.0")]);

    let mut tags = InputTagModel::new();
    tags.add_tag("rust");
    tags.add_tag("ui");
    assert!(tags.remove_tag("ui"));
    assert_eq!(tags.tags(), &["rust"]);

    let mut dyn_in = DynamicInputModel::new(vec![String::from("first")]);
    dyn_in.push_row("second");
    assert!(dyn_in.set_row(0, "updated"));
    assert!(dyn_in.remove_row(1));
    assert_eq!(dyn_in.rows(), &["updated"]);

    let mut lb = LoadingBarModel::new();
    lb.set_progress(0.6);

    let diff = DiffViewModel::unified("a\nb", "x\na\nb");
    let cal = CalendarModel::new(2026, 12, CalendarDate::new(2026, 12, 17));
    let rs = RangeSliderModel::new(0.0, 100.0, 20.0, 75.0);

    // Dock 四边 + 中心 Floating 命中测试
    let dock_bounds = Rect::from_xywh(0.0, 0.0, 400.0, 300.0).ok_or("dock")?;
    assert_eq!(
        dock_drop_at_all_edges(dock_bounds, Point::new(200.0, 10.0), 32.0),
        Some(DockArea::Top)
    );
    assert_eq!(
        dock_drop_at_all_edges(dock_bounds, Point::new(200.0, 150.0), 32.0),
        Some(DockArea::Floating)
    );

    let root = Element::column([
        dg_el,
        menu_bar_model_view(&mb, &cfg),
        property_grid_view(&pg, &cfg),
        json_tree_view(&jt, &cfg),
        diff_view(&diff, &cfg),
        diff_side_by_side_view(&diff, &cfg),
        grid_row_24_with_children(
            &[GridColSpec::new(12, 2)],
            [Element::text("Real Child")],
            480.0,
            &cfg,
        ),
        segmented_view(&["Day", "Week"], 0, &cfg),
        input_tag_view(&tags, &cfg),
        dynamic_input_view(&dyn_in, &cfg),
        loading_bar_view(&lb, &cfg),
        popconfirm_view(&PopconfirmModel::new("Delete item?"), &cfg),
        typography_heading(2, "Apex", &cfg),
        equation_view(r"\frac{a^2 + b^2}{c}", &cfg),
        split_pane_view(0.3, Element::text("Left"), Element::text("Right"), &cfg),
        discrete_slider_view(&["S", "M", "L"], 1, &cfg),
        calendar_view(&cal, &cfg, |_| {}),
        range_slider_view("Budget", rs, &cfg),
    ])
    .width(640.0)
    .height(1200.0);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, root)?;
    ui.sync(&mut scene, PhysicalSize::new(640, 1200), 1.0)?;
    assert!(!scene.paint_items().is_empty());
    Ok(())
}
