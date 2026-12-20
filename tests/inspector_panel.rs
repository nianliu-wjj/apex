//! Tree panel truncation and combined panel semantics.

mod common;

use apex::components::Element;
use apex::inspector::{FrameProfiler, Inspector, inspector_panels, inspector_tree};

#[test]
fn tree_panel_shows_truncation_and_combined_panels_keep_titles()
-> Result<(), Box<dyn std::error::Error>> {
    let inspector = Inspector::new();
    let snapshot = common::snapshot(
        &inspector,
        Some(Element::column([
            Element::button("one", || {}),
            Element::button("two", || {}),
        ])),
    )?;
    let tree = common::snapshot(&inspector, Some(inspector_tree(&snapshot, 0)))?;
    assert!(
        tree.nodes()
            .iter()
            .any(|node| node.label() == Some("... +2 more nodes"))
    );
    let panels = common::snapshot(
        &inspector,
        Some(inspector_panels(&snapshot, &FrameProfiler::new(3, 8.0), 10)),
    )?;
    for label in ["Frame Telemetry", "Apex Inspector", "Scene Tree (3 nodes)"] {
        assert!(
            panels
                .nodes()
                .iter()
                .any(|node| node.label() == Some(label)),
            "{label}"
        );
    }
    Ok(())
}
