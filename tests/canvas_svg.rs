//! Safe rectangle import and all exported path verbs.

extern crate apex as apex_base;
use apex_base::canvas::{
    CanvasScene, FillRule, PaintStyle, Path, Transform2D, export_svg, import_safe_svg_rects,
};
use apex_base::core::{Color, Rgba};

#[test]
fn imports_only_rectangles_with_positive_parseable_dimensions() {
    let color = Color::rgb(1, 2, 3).into();
    let svg = r#"<svg><rect width="5" height="6"/><rect width="0" height="1"/><rect width="x" height="1"/><rect width="1"/><rect x="bad" y="bad" width="2" height="3"/></svg>"#;
    let scene = import_safe_svg_rects(svg, color);
    assert_eq!(scene.nodes().len(), 2);
    assert_eq!(scene.nodes()[0].path().bounds(), Some((0.0, 0.0, 5.0, 6.0)));
    assert_eq!(scene.nodes()[1].path().bounds(), Some((0.0, 0.0, 2.0, 3.0)));
    assert!(
        import_safe_svg_rects("<svg><rect width=\"1", color)
            .nodes()
            .is_empty()
    );
    assert!(import_safe_svg_rects("<svg/>", color).nodes().is_empty());
}

#[test]
fn exports_curves_transforms_alpha_stroke_and_winding() {
    let mut scene = CanvasScene::new();
    let color = Rgba::new(Color::rgb(1, 2, 3), 128);
    let mut path = Path::new();
    path.move_to(0.0, 0.0)
        .line_to(1.0, 2.0)
        .quad_to(3.0, 4.0, 5.0, 6.0)
        .cubic_to(7.0, 8.0, 9.0, 10.0, 11.0, 12.0)
        .close();
    scene.add_node(
        "curves",
        path,
        PaintStyle::fill(color)
            .with_stroke(color, 2.0)
            .with_fill_rule(FillRule::EvenOdd),
        Transform2D::translate(10.0, 20.0),
    );
    let svg = export_svg(&scene, 100.0, 200.0);
    for expected in [
        "M10.00 20.00",
        "L11.00 22.00",
        "Q13.00 24.00 15.00 26.00",
        "C17.00 28.00 19.00 30.00 21.00 32.00",
        " Z",
        "rgba(1,2,3,0.502)",
        "fill-rule=\"evenodd\"",
        "stroke-width=\"2.00\"",
    ] {
        assert!(svg.contains(expected), "missing {expected}: {svg}");
    }
}
