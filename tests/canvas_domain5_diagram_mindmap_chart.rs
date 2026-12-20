//! Tests for Domain 5 (`apex-canvas`): multi-page diagram document with transactional undo,
//! port/perimeter orthogonal routing, cell->edge invalidation, PNG embedded XML & GraphViewer,
//! 14-layout mind-map with viewport fit/zoom-at-cursor & presentation mode, and interactive charts.

extern crate apex as apex_base;
use apex_base::canvas::{
    AssociationLine, CanvasViewport, ChartSeries, DiagramCell, DiagramDocument, DiagramEdge,
    EdgeRouting, GraphViewer, InteractiveChart, MindMapDocument, MindMapLayout, MindNode,
    MindNodeShape, PortAnchor, embed_xml_in_png, extract_xml_from_png,
};
use apex_base::core::{Color, Rect, Rgba};

#[test]
fn diagram_doc_multipage_undo_routing_invalidation_png_embed_and_viewer_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut doc = DiagramDocument::new("Architecture");
    let p2 = doc.add_page("Sequence");
    doc.rename_page(p2, "DataFlow");
    assert_eq!(doc.pages().len(), 2);

    // 事务组内添加两个节点与一条正交路由边，一次 undo 原子回退。
    doc.begin_transaction();
    let c1 = doc.add_cell(
        DiagramCell::new(
            1,
            "Client",
            Rect::from_xywh(10.0, 20.0, 100.0, 50.0).ok_or("c1")?,
        )
        .with_port(PortAnchor::new("out", 1.0, 0.5)),
    );
    let c2 = doc.add_cell(
        DiagramCell::new(
            2,
            "Server",
            Rect::from_xywh(220.0, 100.0, 100.0, 50.0).ok_or("c2")?,
        )
        .with_port(PortAnchor::new("in", 0.0, 0.5)),
    );
    let e1 = doc.add_edge(
        DiagramEdge::new(10, c1, c2)
            .with_ports("out", "in")
            .with_routing(EdgeRouting::Orthogonal),
    );
    doc.commit_transaction();

    // 正交布线产出至少 4 个折点（起/中转1/中转2/终）且相邻段垂直/水平正交。
    let route = doc.route_edge(e1).ok_or("edge route")?;
    assert!(route.len() >= 4);
    for seg in route.windows(2) {
        let horizontal = (seg[0][1] - seg[1][1]).abs() < 1e-3;
        let vertical = (seg[0][0] - seg[1][0]).abs() < 1e-3;
        assert!(horizontal || vertical, "non-orthogonal segment: {seg:?}");
    }

    // 图级增量失效传播：修改 cell 1 只失效 cell 1 及其关联边 10，不波及无关节点。
    let invalidated = doc.invalidate_cell(c1);
    assert!(invalidated.contains(&c1));
    assert!(invalidated.contains(&e1));
    assert!(!invalidated.contains(&c2));

    // XML 内嵌到最小 PNG tEXt chunk 并完整还原。
    let xml = doc.to_xml();
    let minimal_png = make_minimal_png();
    let embedded = embed_xml_in_png(&minimal_png, &xml)?;
    let extracted = extract_xml_from_png(&embedded)?;
    assert_eq!(extracted, xml);

    // 只读 GraphViewer 投影与图语义无障碍描述。
    let viewer = GraphViewer::from_document(&doc);
    assert_eq!(viewer.cell_count(), 2);
    assert!(viewer.accessible_description().contains("Client"));
    assert!(viewer.accessible_description().contains("Server"));

    // 事务组原子撤销/重做。
    assert!(doc.undo());
    assert_eq!(doc.active_page().cells().len(), 0);
    assert!(doc.redo());
    assert_eq!(doc.active_page().cells().len(), 2);
    Ok(())
}

#[test]
fn mindmap_14_layouts_rich_nodes_viewport_and_presentation_work()
-> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(MindMapLayout::ALL.len(), 14);
    assert_eq!(MindNodeShape::ALL.len(), 9);

    let mut root = MindNode::new(1, "Apex Core")
        .with_shape(MindNodeShape::RoundedRect)
        .with_tag("P0")
        .with_todo(Some(false));
    root.add_child(MindNode::new(2, "Render").with_formula("E = mc^2"));
    root.add_child(MindNode::new(3, "Layout").with_link("https://apex.dev"));

    let mut map = MindMapDocument::new(root);
    map.add_association(AssociationLine::new(2, 3, "syncs"));
    map.add_frame(vec![2, 3], "Pipeline");
    map.add_summary(vec![2, 3], "Core Engine");

    // 同一棵树切换 14 种布局均能产出合法非空位置。
    for layout in MindMapLayout::ALL {
        map.set_layout(layout);
        let placed = map.compute_layout();
        assert_eq!(placed.len(), 3);
    }

    // 搜索替换 + 增量命令日志撤销与重做。
    let replaced = map.search_and_replace("Render", "Renderer");
    assert_eq!(replaced, 1);
    assert!(map.undo());
    assert_eq!(map.find_node(2).map(MindNode::text), Some("Render"));
    assert!(map.redo());
    assert_eq!(map.find_node(2).map(MindNode::text), Some("Renderer"));

    // 演示模式（高亮步进 + 填空模式）。
    let mut pres = map.start_presentation(true);
    assert_eq!(pres.current_node_uid(), Some(1));
    assert!(pres.is_cloze_hidden());
    pres.reveal_cloze();
    assert!(!pres.is_cloze_hidden());
    assert!(pres.next_step());
    assert_eq!(pres.current_node_uid(), Some(2));

    // 视口 API：fit、以鼠标为中心缩放、边界钳制。
    let content = map.minimap_bounds().ok_or("minimap")?;
    let mut vp = CanvasViewport::new(800.0, 600.0);
    vp.fit_bounds(content, 20.0);
    let before_world = vp.screen_to_world([400.0, 300.0]);
    vp.zoom_at_cursor(2.0, [400.0, 300.0]);
    let after_world = vp.screen_to_world([400.0, 300.0]);
    assert!((before_world[0] - after_world[0]).abs() < 0.01);
    assert!((before_world[1] - after_world[1]).abs() < 0.01);

    // SVG 与 Markdown 大纲导出 + 1000 节点布局压测。
    assert!(map.export_svg().contains("<svg"));
    assert!(map.export_outline_markdown().contains("- Apex Core"));
    let mut big_root = MindNode::new(0, "Root");
    for i in 1..1000u64 {
        big_root.add_child(MindNode::new(i, format!("Node {i}")));
    }
    let big_map = MindMapDocument::new(big_root);
    assert_eq!(big_map.compute_layout().len(), 1000);
    Ok(())
}

#[test]
fn interactive_chart_exposes_axes_legend_hit_tooltip_and_zoom_pan()
-> Result<(), Box<dyn std::error::Error>> {
    let s1 = ChartSeries::new(
        "CPU",
        vec![10.0, 40.0, 80.0, 50.0],
        Rgba::from(Color::rgb(64, 158, 255)),
    );
    let s2 = ChartSeries::new(
        "MEM",
        vec![20.0, 30.0, 60.0, 70.0],
        Rgba::from(Color::rgb(82, 196, 26)),
    );

    let mut chart = InteractiveChart::new(vec![s1, s2], 600.0, 300.0);
    let axes = chart.compute_axes(5);
    assert_eq!(axes.y_ticks().len(), 5);
    assert_eq!(chart.legend_entries().len(), 2);

    // 命中图例切换系列可见性。
    let legend_box = *chart.legend_entries()[0].bounds();
    let [lx, ly, _, _] = legend_box.edges();
    assert!(chart.toggle_series_at(lx + 4.0, ly + 4.0));
    assert!(!chart.is_series_visible(0));
    assert!(chart.toggle_series_at(lx + 4.0, ly + 4.0));
    assert!(chart.is_series_visible(0));

    // 命中数据点返回 tooltip，支持缩放与平移。
    let pt = chart.data_points()[0];
    let tip = chart
        .hit_test_tooltip(pt.x(), pt.y(), 12.0)
        .ok_or("tooltip hit")?;
    assert_eq!(tip.series_label(), "CPU");
    assert!((tip.value() - 10.0).abs() < 1e-4);

    let zoom_before = chart.zoom_x();
    chart.zoom(2.0, 0.5);
    assert!(chart.zoom_x() > zoom_before);
    let pan_before = chart.pan_x();
    chart.pan(25.0);
    assert!((chart.pan_x() - (pan_before + 25.0)).abs() < 1e-4);
    Ok(())
}

/// 构造合法最小 8 字节 PNG 头 + IHDR + IEND 用于测试 tEXt 嵌入与解析。
fn make_minimal_png() -> Vec<u8> {
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    // IHDR (1x1 RGBA)
    let ihdr = [0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0];
    push_png_chunk(&mut out, *b"IHDR", &ihdr);
    push_png_chunk(&mut out, *b"IEND", &[]);
    out
}

fn push_png_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let mut crc: u32 = 0xffff_ffff;
    for &b in kind.iter().chain(data.iter()) {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    out.extend_from_slice(&(!crc).to_be_bytes());
}
