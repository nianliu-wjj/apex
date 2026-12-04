//! Integration tests proving `apex-inspector` locates frame drops, layout overflows, and overdraw hotspots.

use apex_components::{Element, Ui};
use apex_core::{Color, PhysicalSize, Rect};
use apex_inspector::{
    CacheSummary, Inspector, diagnose_frame_drops, diagnose_layout_overflow, diagnose_overdraw,
    render_inspector_panel,
};
use apex_runtime::FrameStats;
use apex_scene::Scene;
use apex_text::TextSystem;

#[test]
fn inspector_locates_frame_drop_layout_overflow_and_overdraw_hotspot()
-> Result<(), Box<dyn std::error::Error>> {
    // Build a view with 6 stacked overlapping backgrounds (overdraw = 6x) plus a 500px box
    // overflowing a 240px viewport.
    let layers: Vec<Element> = (0..6)
        .map(|idx| {
            Element::column([])
                .key(format!("ov-{idx}"))
                .width(80.0)
                .height(80.0)
                .background(Color::rgb(40 + idx as u8 * 20, 80, 180).into())
        })
        .collect();
    let view = Element::column([
        Element::stack(layers).width(80.0).height(80.0),
        Element::text("Overflowing banner")
            .width(500.0)
            .height(30.0)
            .background(Color::rgb(200, 60, 60).into()),
    ]);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(
        &mut scene,
        PhysicalSize {
            width: 240,
            height: 180,
        },
        1.0,
    )?;

    let mut inspector = Inspector::new();
    inspector.record_frame_ms(2.1);
    inspector.record_frame_ms(19.4); // simulated frame drop > 8ms
    inspector.record_event("pointer_down on root");
    inspector.set_cache_summary(CacheSummary::new(96, 4, 99, 1, 65_536));

    let viewport = Rect::from_xywh(0.0, 0.0, 240.0, 180.0).ok_or("viewport")?;
    let snapshot = inspector.capture(&ui, &scene, FrameStats::default(), viewport);

    let drops = diagnose_frame_drops(&snapshot, 8.0);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].frame_index(), 1);
    assert!(drops[0].duration_ms() > 16.0);

    let overflows = diagnose_layout_overflow(&snapshot);
    assert!(
        overflows.iter().any(|f| f.overflow_right() > 200.0),
        "inspector must locate the 500px wide overflowing element"
    );

    let hotspots = diagnose_overdraw(&snapshot, 5);
    assert!(
        !hotspots.is_empty() && hotspots[0].layers_drawn() >= 6,
        "inspector must locate the 6x stacked overdraw hotspot"
    );

    let json = snapshot.to_json();
    assert!(json.contains("\"paint_items\":"));
    let _panel = render_inspector_panel(&snapshot, 8.0);
    Ok(())
}
