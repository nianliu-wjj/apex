//! Diagram declarations, label sanitation, DAG ranks, cycles, and metric clamps.

extern crate apex as apex_base;
use apex_base::markdown::{DiagramGraph, layout_flowchart, parse_flowchart};

#[test]
fn graph_nodes_edges_and_layout_keep_stable_metadata() -> Result<(), Box<dyn std::error::Error>> {
    assert!(layout_flowchart(&DiagramGraph::default(), 8.0, 20.0).is_empty());
    let graph = parse_flowchart(
        "flowchart TD\n%% comment\nA[<b>Start</b>] --> B\nB --> C[End]\n --> D\nA --> B\ninvalid",
    );
    assert_eq!(graph.nodes().get("A").ok_or("node")?.id(), "A");
    assert_eq!(graph.nodes().get("A").ok_or("node")?.label(), "Start");
    assert_eq!((graph.edges()[0].from(), graph.edges()[0].to()), ("A", "B"));
    assert_eq!(graph.edges().len(), 3);
    let layout = layout_flowchart(&graph, 1.0, 1.0);
    let end = layout.iter().find(|n| n.id() == "C").ok_or("node")?;
    assert_eq!(end.layer(), 2);
    assert_eq!(end.label(), "End");
    assert_eq!((end.y(), end.height()), (120.0, 36.0));
    assert!(end.x() >= 16.0 && end.width() >= 72.0);
    let cycle = parse_flowchart("graph LR\nA --> B\nB --> A");
    assert_eq!(layout_flowchart(&cycle, 1000.0, 50.0).len(), 2);
    Ok(())
}
