//! Tests for Bezier flattening, ear-clipping tessellation, hit testing, undo/redo, charts, and SVG I/O.

extern crate apex as apex_base;
use apex_base::canvas::{
    CanvasScene, ChartSeries, FillRule, PaintStyle, Path, PathPoint, Transform2D, bar_chart,
    contains_point, export_svg, flatten_path, import_safe_svg_rects, line_chart, pie_chart,
    tessellate_fill,
};
use apex_base::core::{Color, Rgba};

#[test]
fn bezier_flattening_tessellation_and_hit_testing_work_consistently() {
    let mut curved = Path::new();
    curved
        .move_to(0.0, 0.0)
        .cubic_to(40.0, 0.0, 100.0, 60.0, 100.0, 100.0)
        .line_to(0.0, 100.0)
        .close();

    let verts = flatten_path(curved.verbs(), 0.5);
    assert!(verts.len() > 6, "cubic curve must subdivide adaptively");
    assert!(contains_point(
        &verts,
        PathPoint::new(20.0, 80.0),
        FillRule::NonZero
    ));
    assert!(!contains_point(
        &verts,
        PathPoint::new(95.0, 5.0),
        FillRule::EvenOdd
    ));

    let tris = tessellate_fill(&verts);
    assert!(tris.len() >= 4);
}

#[test]
fn canvas_scene_supports_transforms_hit_testing_and_undo_redo() {
    let mut scene = CanvasScene::new();
    let red: Rgba = Color::rgb(220, 40, 40).into();
    let blue: Rgba = Color::rgb(40, 80, 220).into();

    let id1 = scene.add_node(
        "base",
        Path::rect(0.0, 0.0, 100.0, 100.0),
        PaintStyle::fill(red),
        Transform2D::translate(10.0, 10.0),
    );
    let id2 = scene.add_node(
        "top",
        Path::rect(0.0, 0.0, 50.0, 50.0),
        PaintStyle::fill(blue),
        Transform2D::translate(30.0, 30.0),
    );

    assert_eq!(scene.hit_test(PathPoint::new(40.0, 40.0)), Some(id2));
    assert_eq!(scene.hit_test(PathPoint::new(15.0, 15.0)), Some(id1));
    assert_eq!(scene.hit_test(PathPoint::new(200.0, 200.0)), None);

    assert!(scene.undo());
    assert_eq!(scene.hit_test(PathPoint::new(40.0, 40.0)), Some(id1));
    assert!(scene.redo());
    assert_eq!(scene.hit_test(PathPoint::new(40.0, 40.0)), Some(id2));
}

#[test]
fn charts_export_and_sanitized_svg_import_roundtrip() {
    let accent: Rgba = Color::rgb(35, 108, 198).into();
    let series = ChartSeries::new("cpu", vec![10.0, 45.0, 80.0, 30.0], accent);
    let bars = bar_chart(&series, 200.0, 100.0);
    assert_eq!(bars.nodes().len(), 4);

    let line = line_chart(&series, 200.0, 100.0);
    assert_eq!(line.nodes().len(), 1);

    let pie = pie_chart(&[("A", 30.0, accent), ("B", 70.0, accent)], 120.0);
    assert_eq!(pie.nodes().len(), 2);

    let svg = export_svg(&bars, 200.0, 100.0);
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("<path"));

    let untrusted = r#"<svg><script>evil()</script><rect x="5" y="10" width="40" height="20" onclick="hack()"/></svg>"#;
    let imported = import_safe_svg_rects(untrusted, accent);
    assert_eq!(imported.nodes().len(), 1);
    assert!(imported.hit_test(PathPoint::new(15.0, 15.0)).is_some());
}

#[test]
fn chart_variants_preserve_holes_strokes_and_valid_samples() {
    use apex_base::canvas::{area_chart, donut_chart, scatter_chart, sparkline};

    let accent = Color::rgb(35, 108, 198).into();
    let series = ChartSeries::new("cpu", vec![2.0, 4.0, 2.0], accent);
    let area = area_chart(&series, 200.0, 100.0);
    assert!(area.hit_test(PathPoint::new(100.0, 80.0)).is_some());
    assert!(area.hit_test(PathPoint::new(10.0, 10.0)).is_none());
    let spark = sparkline(&series, 200.0, 100.0);
    assert_eq!(spark.nodes()[0].style().stroke_color(), Some(accent));
    assert_eq!(spark.nodes()[0].style().stroke_width(), 1.0);
    let ring = donut_chart(&[("all", f32::MAX, accent)], 120.0);
    assert!(ring.hit_test(PathPoint::new(60.0, 60.0)).is_none());
    assert!(ring.hit_test(PathPoint::new(40.0, 20.0)).is_some());
    let scatter = scatter_chart(
        &[[0.5, 0.5], [f32::NAN, 0.5], [1.2, 0.0]],
        200.0,
        100.0,
        accent,
    );
    assert_eq!(scatter.nodes().len(), 1);
    assert!(scatter.hit_test(PathPoint::new(100.0, 50.0)).is_some());
    assert!(export_svg(&scatter, 200.0, 100.0).contains(" C"));

    // At 2x, test that the curved outline stays inside a half-pixel radial error budget.
    let large_ring = donut_chart(&[("all", 1.0, accent)], 800.0);
    for node in large_ring.nodes() {
        let points = flatten_path(node.path().verbs(), 0.05);
        for pt in points {
            let radius = (*pt.x() - 400.0).hypot(*pt.y() - 400.0);
            assert!((radius - 360.0).abs().min((radius - 216.0).abs()) * 2.0 < 0.5);
        }
    }
    let mut cutout = CanvasScene::new();
    cutout.add_node(
        "hole",
        Path::rect(0.0, 0.0, 12.0, 12.0),
        PaintStyle::fill(accent).with_fill_rule(FillRule::EvenOdd),
        Transform2D::IDENTITY,
    );
    assert!(export_svg(&cutout, 12.0, 12.0).contains("fill-rule=\"evenodd\""));
}
