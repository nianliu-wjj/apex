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

#[test]
fn profiler_budgeted_json_chrome_trace_and_event_replay_work()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_core::Point;
    use apex_inspector::{
        DiagnosticBundle, EventRecorder, FrameProfiler, RecordedEvent, TraceSpanRecord,
        export_chrome_trace,
    };

    // 1. 240 帧环形 FrameProfiler（120Hz 预算 8.33ms）。
    let mut profiler = FrameProfiler::new(240, 8.33);
    for idx in 0..300 {
        let ms = if idx % 50 == 0 { 11.5 } else { 2.0 };
        profiler.record(ms);
    }
    assert_eq!(profiler.sample_count(), 240);
    assert!(profiler.p50_ms() <= 2.5);
    assert!(profiler.max_ms() >= 11.0);
    assert!(profiler.over_budget_count() >= 4);

    // 2. Chrome Tracing JSON 导出。
    let trace_json = export_chrome_trace(&[
        TraceSpanRecord::new("apex.frame", "frame", 1_000, 2_100, 1),
        TraceSpanRecord::new("apex.layout", "layout", 1_200, 400, 1),
    ]);
    assert!(trace_json.starts_with("{\"traceEvents\":["));
    assert!(trace_json.contains("\"name\":\"apex.frame\""));
    assert!(trace_json.contains("\"ph\":\"X\""));

    // 3. 事件录制与回放。
    let mut recorder = EventRecorder::new();
    recorder.record(10, RecordedEvent::Click(Point { x: 12.0, y: 18.0 }));
    recorder.record(
        25,
        RecordedEvent::Scroll {
            origin: Point { x: 12.0, y: 18.0 },
            dy: 40.0,
        },
    );
    recorder.record(40, RecordedEvent::Text(String::from("apex")));
    let mut replayed = Vec::new();
    recorder.replay(|ts, ev| replayed.push((ts, ev.clone())));
    assert_eq!(replayed.len(), 3);
    assert_eq!(replayed[0].0, 10);

    // 4. 快照按字节预算裁剪 + 综合诊断包。
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, Element::button("Inspect", || {}))?;
    ui.sync(
        &mut scene,
        PhysicalSize {
            width: 200,
            height: 80,
        },
        1.0,
    )?;
    let inspector = Inspector::new();
    let vp = Rect::from_xywh(0.0, 0.0, 200.0, 80.0).ok_or("vp")?;
    let snap = inspector.capture(&ui, &scene, FrameStats::default(), vp);

    let budgeted = snap.to_json_budgeted(80);
    assert!(budgeted.len() <= 80);

    let bundle = DiagnosticBundle::build(&snap, &profiler, 8.33);
    assert_eq!(bundle.a11y_node_count(), snap.nodes().len());
    assert!(bundle.to_json().contains("\"p99_ms\":"));
    Ok(())
}
