//! Empty diagnosis and exact budget threshold behavior.

mod common;

use apex::inspector::{
    DiagnosticBundle, FrameProfiler, Inspector, diagnose_frame_drops, diagnose_layout_overflow,
    diagnose_overdraw,
};

#[test]
fn overflow_reports_exact_node_edges_and_skips_unlaid_nodes()
-> Result<(), Box<dyn std::error::Error>> {
    use apex::components::{Element, Ui};
    use apex::core::{PhysicalSize, Rect};
    use apex::runtime::FrameStats;
    use apex::scene::Scene;
    use apex::text::TextSystem;

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, Element::column([]).width(64.0).height(64.0))?;
    let viewport = Rect::from_xywh(0.0, 0.0, 16.0, 24.0).ok_or("viewport")?;
    let inspector = Inspector::new();
    let unlaid = inspector.capture(&ui, &scene, FrameStats::default(), viewport);
    assert!(diagnose_layout_overflow(&unlaid).is_empty());
    ui.sync(&mut scene, PhysicalSize::new(64, 64), 1.0)?;
    let snapshot = inspector.capture(&ui, &scene, FrameStats::default(), viewport);
    let findings = diagnose_layout_overflow(&snapshot);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].node_id(), ui.view().ok_or("view")?);
    assert_eq!(findings[0].overflow_right(), 48.0);
    assert_eq!(findings[0].overflow_bottom(), 40.0);
    Ok(())
}

#[test]
fn diagnosis_handles_empty_scene_and_strict_frame_budget() -> Result<(), Box<dyn std::error::Error>>
{
    let mut inspector = Inspector::new();
    for sample in [1.0, 2.0, 3.0] {
        inspector.record_frame_ms(sample);
    }
    let snapshot = common::snapshot(&inspector, None)?;
    let drops = diagnose_frame_drops(&snapshot, 2.0);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].frame_index(), 2);
    assert_eq!(drops[0].duration_ms(), 3.0);
    assert_eq!(drops[0].budget_ms(), 2.0);
    assert!(diagnose_layout_overflow(&snapshot).is_empty());
    assert!(diagnose_overdraw(&snapshot, 1).is_empty());
    let hotspots = diagnose_overdraw(&snapshot, 0);
    assert_eq!(hotspots.len(), 16);
    assert_eq!(
        (
            hotspots[0].tile_x(),
            hotspots[0].tile_y(),
            hotspots[0].layers_drawn(),
            hotspots[0].logical_x(),
            hotspots[0].logical_y()
        ),
        (0, 0, 0, 8.0, 8.0)
    );
    let bundle = DiagnosticBundle::build(&snapshot, &FrameProfiler::new(3, 2.0), 2.0);
    assert_eq!(bundle.a11y_node_count(), 0);
    assert_eq!(bundle.frame_drops(), drops);
    assert!(bundle.overflows().is_empty());
    assert!(bundle.overdraw_hotspots().is_empty());
    assert!(bundle.to_json().contains("\"p99_ms\":0"));
    Ok(())
}
