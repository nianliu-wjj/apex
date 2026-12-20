//! Chart domain limits and invalid samples.

extern crate apex as apex_base;
use apex_base::canvas::{
    ChartSeries, area_chart, bar_chart, donut_chart, line_chart, pie_chart, scatter_chart,
    sparkline,
};
use apex_base::core::Color;

#[test]
fn empty_and_invalid_chart_extents_emit_no_geometry() {
    let color = Color::rgb(20, 40, 60).into();
    let empty = ChartSeries::new("empty", vec![], color);
    assert!(bar_chart(&empty, 10.0, 10.0).nodes().is_empty());
    let one = ChartSeries::new("one", vec![1.0], color);
    assert!(line_chart(&one, 10.0, 10.0).nodes().is_empty());
    let series = ChartSeries::new("series", vec![1.0, 2.0], color);
    for (width, height) in [(0.0, 10.0), (10.0, 0.0), (-1.0, 10.0), (10.0, -1.0)] {
        assert!(bar_chart(&series, width, height).nodes().is_empty());
    }
    for (width, height) in [
        (f32::NAN, 10.0),
        (10.0, f32::INFINITY),
        (0.0, 10.0),
        (10.0, -1.0),
    ] {
        for chart in [
            line_chart(&series, width, height),
            area_chart(&series, width, height),
            sparkline(&series, width, height),
            scatter_chart(&[[0.5, 0.5]], width, height, color),
        ] {
            assert!(chart.nodes().is_empty());
        }
    }
    for size in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert!(pie_chart(&[("a", 1.0, color)], size).nodes().is_empty());
        assert!(donut_chart(&[("a", 1.0, color)], size).nodes().is_empty());
    }
    assert!(
        pie_chart(&[("a", -1.0, color), ("b", f32::NAN, color)], 10.0)
            .nodes()
            .is_empty()
    );
}

#[test]
fn chart_geometry_clamps_values_and_skips_invalid_slices() {
    let color = Color::rgb(20, 40, 60).into();
    let series = ChartSeries::new("series", vec![-1.0, f32::NAN, f32::INFINITY, 10.0], color);
    assert_eq!(series.label(), "series");
    assert_eq!(series.values().len(), 4);
    assert_eq!(series.color(), color);
    let bars = bar_chart(&series, 80.0, 40.0);
    for node in &bars.nodes()[..3] {
        assert_eq!(
            node.path().bounds().map(|(_, top, _, bottom)| bottom - top),
            Some(1.0)
        );
    }
    assert_eq!(
        bars.nodes()[3]
            .path()
            .bounds()
            .map(|(_, top, _, bottom)| bottom - top),
        Some(40.0)
    );
    let line = line_chart(&series, 80.0, 40.0);
    assert_eq!(line.nodes()[0].style().stroke_width(), 2.0);
    let slices = [
        ("bad", f32::NAN, color),
        ("zero", 0.0, color),
        ("negative", -1.0, color),
        ("good", 2.0, color),
    ];
    assert_eq!(pie_chart(&slices, 20.0).nodes().len(), 1);
    assert_eq!(donut_chart(&slices, 20.0).nodes().len(), 2);
    let dots = scatter_chart(
        &[[0.0, 0.0], [1.0, 1.0], [0.0, f32::NAN], [-0.1, 0.5]],
        2.0,
        2.0,
        color,
    );
    assert_eq!(dots.nodes().len(), 2);
    assert_eq!(dots.nodes()[0].label(), "point-0");
    assert_eq!(dots.nodes()[1].label(), "point-1");
}
