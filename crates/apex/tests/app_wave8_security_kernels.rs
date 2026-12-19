//! Wave 8 安全/沙箱/专业内核与数学综合验收测试。

use apex::app::{RouteRecord, RouterV2, router_link_view};
use apex::canvas::{
    MindMapDocument, MindNode, NetworkEdge, NetworkNode, TreemapItem, force_directed_layout,
    network_graph_chart, treemap_chart,
};
use apex::components::UiConfig;
use apex::core::{Color, Fixed64, Rgba};

#[test]
fn fixed64_transcendental_math_and_canvas_algorithms_work() {
    // 1. Fixed64 tan / exp / ln
    let one = Fixed64::from_int(1);
    let zero = Fixed64::from_int(0);
    assert_eq!(zero.exp(), one);
    assert_eq!(one.ln(), Some(zero));
    assert!(Fixed64::from_int(-1).ln().is_none());
    let quarter_pi = Fixed64::from_bits(51_472); // ~0.7854 rad
    let tan_v = quarter_pi.tan().unwrap_or(zero);
    assert!((tan_v.to_bits() - 65_536).abs() < 4_096);

    // 2. MindMap SVG 父子三次贝塞尔连接线
    let mut root_node = MindNode::new(1, "Root");
    root_node.add_child(MindNode::new(2, "Branch A"));
    root_node.add_child(MindNode::new(3, "Branch B"));
    let mm = MindMapDocument::new(root_node);
    let svg = mm.export_svg();
    assert!(svg.contains("<path d=\"M "));
    assert!(svg.contains(" C "));

    // 3. Squarified 二维 Treemap（确保不再是单行水平切分：存在多行不同 y 坐标）
    let c = Rgba::from(Color::rgb(35, 88, 178));
    let tm = treemap_chart(
        &[
            TreemapItem::new("A", 50.0, c),
            TreemapItem::new("B", 30.0, c),
            TreemapItem::new("C", 15.0, c),
            TreemapItem::new("D", 5.0, c),
        ],
        200.0,
        200.0,
    );
    assert_eq!(tm.nodes().len(), 4);
    let distinct_y: std::collections::BTreeSet<i32> = tm
        .nodes()
        .iter()
        .filter_map(|n| n.path().bounds().map(|(_, top, _, _)| top.round() as i32))
        .collect();
    assert!(
        distinct_y.len() >= 2,
        "2D treemap must split vertically as well as horizontally"
    );

    // 4. Fruchterman-Reingold 力导向布局
    let raw_nodes = vec![
        NetworkNode::new("n0", 100.0, 100.0),
        NetworkNode::new("n1", 102.0, 100.0),
        NetworkNode::new("n2", 100.0, 102.0),
    ];
    let edges = vec![NetworkEdge::new(0, 1), NetworkEdge::new(1, 2)];
    let laid = force_directed_layout(&raw_nodes, &edges, 320.0, 240.0, 40);
    let net_scene = network_graph_chart(&laid, &edges);
    assert_eq!(net_scene.nodes().len(), 5);

    // 5. 声明式 router_link_view
    let router = RouterV2::new(
        vec![
            RouteRecord::new("/home", "Home"),
            RouteRecord::new("/settings", "Settings"),
        ],
        "/home",
    );
    let cfg = UiConfig::default();
    let _link_active = router_link_view(&router, "/home", "Home", &cfg, |_| {});
    let _link_idle = router_link_view(&router, "/settings", "Settings", &cfg, |_| {});
}
