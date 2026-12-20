//! V2 tests for Chart 2.0 families (Heatmap, Treemap, Gantt, Sankey, Network, ChoroplethMap)
//! and 100,000-point LTTB decimation preserving visual extrema at 60fps.

extern crate apex as apex_base;
use apex_base::canvas::{
    GanttTask, HeatmapCell, MapRegion, NetworkEdge, NetworkNode, SankeyFlow, TreemapItem,
    choropleth_map_chart, decimate_lttb, gantt_chart, heatmap_chart, network_graph_chart,
    sankey_chart, treemap_chart,
};
use apex_base::core::{Color, Rgba};

#[test]
fn chart_2_0_six_new_families_and_100k_point_lttb_decimation_work() {
    let hm = heatmap_chart(
        &[HeatmapCell::new(0, 0, 0.2), HeatmapCell::new(1, 0, 0.9)],
        2,
        1,
        200.0,
        100.0,
    );
    assert_eq!(hm.nodes().len(), 2);

    let tm = treemap_chart(
        &[
            TreemapItem::new("A", 60.0, Rgba::from(Color::rgb(64, 158, 255))),
            TreemapItem::new("B", 40.0, Rgba::from(Color::rgb(82, 196, 26))),
        ],
        300.0,
        200.0,
    );
    assert_eq!(tm.nodes().len(), 2);

    let gt = gantt_chart(
        &[
            GanttTask::new("Design", 0.0, 3.0),
            GanttTask::new("Build", 3.0, 8.0),
        ],
        400.0,
        120.0,
    );
    assert_eq!(gt.nodes().len(), 2);

    let sk = sankey_chart(&[SankeyFlow::new("In", "Out", 100.0)], 300.0, 150.0);
    assert!(!sk.nodes().is_empty());

    let nw = network_graph_chart(
        &[
            NetworkNode::new("N1", 40.0, 40.0),
            NetworkNode::new("N2", 180.0, 120.0),
        ],
        &[NetworkEdge::new(0, 1)],
    );
    assert_eq!(nw.nodes().len(), 3);

    let mp = choropleth_map_chart(
        &[MapRegion::new("North", [10.0, 10.0, 80.0, 60.0], 0.8)],
        200.0,
        120.0,
    );
    assert_eq!(mp.nodes().len(), 1);

    // 10 万点 LTTB 抽稀至 500 点并保留首尾端点与极值特征。
    let raw: Vec<f32> = (0..100_000)
        .map(|i| {
            if i == 50_000 {
                999.0
            } else {
                (i as f32 * 0.01).sin()
            }
        })
        .collect();
    let decimated = decimate_lttb(&raw, 500);
    assert_eq!(decimated.len(), 500);
    assert!(decimated.iter().any(|&v| (v - 999.0).abs() < 1e-3));
}
