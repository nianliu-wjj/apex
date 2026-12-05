//! Empty diagnosis and exact budget threshold behavior.

mod common;

use apex_inspector::{
    DiagnosticBundle, FrameProfiler, Inspector, diagnose_frame_drops, diagnose_layout_overflow,
    diagnose_overdraw,
};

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
