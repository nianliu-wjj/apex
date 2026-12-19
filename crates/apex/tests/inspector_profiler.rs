//! Profiler retention, nearest-rank percentiles and trace escaping.

use apex::core::Point;
use apex::inspector::{
    EventRecorder, FrameProfiler, RecordedEvent, TraceSpanRecord, export_chrome_trace,
};

#[test]
fn profiler_rejects_invalid_samples_and_retains_latest_values() {
    let mut profiler = FrameProfiler::new(3, 2.0);
    assert_eq!(
        (
            profiler.mean_ms(),
            profiler.p50_ms(),
            profiler.p95_ms(),
            profiler.p99_ms(),
            profiler.max_ms()
        ),
        (0.0, 0.0, 0.0, 0.0, 0.0)
    );
    for sample in [f64::NAN, f64::INFINITY, -1.0] {
        profiler.record(sample);
    }
    assert_eq!(profiler.sample_count(), 0);
    for sample in [1.0, 2.0, 3.0, 4.0] {
        profiler.record(sample);
    }
    assert_eq!(profiler.sample_count(), 3);
    assert_eq!(profiler.mean_ms(), 3.0);
    assert_eq!(profiler.p50_ms(), 3.0);
    assert_eq!(profiler.p95_ms(), 4.0);
    assert_eq!(profiler.p99_ms(), 4.0);
    assert_eq!(profiler.max_ms(), 4.0);
    assert_eq!(profiler.over_budget_count(), 2);
    assert_eq!(profiler.budget_ms(), 2.0);
    let mut fallback = FrameProfiler::new(0, f64::NAN);
    fallback.record(0.0);
    fallback.record(1.0);
    assert_eq!(fallback.sample_count(), 1);
    assert_eq!(fallback.budget_ms(), 8.33);
}

#[test]
fn traces_escape_json_and_replay_preserves_insertion_order() {
    assert_eq!(export_chrome_trace(&[]), "{\"traceEvents\":[]}");
    let trace = export_chrome_trace(&[
        TraceSpanRecord::new("quote\"\\\n\r\t", "cat", 1, 2, 3),
        TraceSpanRecord::new("second", "category", 4, 5, 6),
    ]);
    assert!(trace.contains("quote\\\"\\\\\\n\\r\\t"));
    assert!(trace.contains("\"ts\":1,\"dur\":2,\"pid\":1,\"tid\":3"));
    assert!(trace.contains("},{"));
    let mut recorder = EventRecorder::new();
    assert!(recorder.entries().is_empty());
    recorder.record(20, RecordedEvent::Text("中文".into()));
    recorder.record(10, RecordedEvent::Click(Point::ZERO));
    let mut replay = Vec::new();
    recorder.replay(|time, event| replay.push((time, event.clone())));
    assert_eq!(replay, recorder.entries());
    recorder.clear();
    assert!(recorder.entries().is_empty());
}
