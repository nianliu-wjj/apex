//! Every release budget threshold and telemetry serialization.
use apex_cli::{BenchMetrics, evaluate_budget};

#[test]
fn exact_thresholds_pass_and_each_exceeded_budget_is_reported() {
    let metrics = BenchMetrics::new(0, 8.0, 16.0, 10.0, 150, 0.85, 0.9, 8.0);
    assert!(evaluate_budget(metrics).passed());
    assert_eq!(
        (
            metrics.idle_gpu_submits(),
            metrics.static_1080p_p50_ms(),
            metrics.static_1080p_p99_ms(),
            metrics.list_100k_scroll_ms(),
            metrics.draw_calls(),
            metrics.shaping_hit_rate(),
            metrics.glyph_hit_rate(),
            metrics.hello_binary_mb()
        ),
        (0, 8.0, 16.0, 10.0, 150, 0.85, 0.9, 8.0)
    );
    assert!(metrics.to_json(true).starts_with("{\"passed\":true,"));
    let failed = evaluate_budget(BenchMetrics::new(1, 9.0, 17.0, 11.0, 151, 0.8, 0.8, 9.0));
    assert!(!failed.passed());
    assert_eq!(failed.violations().len(), 8);
    for failure in failed.violations() {
        assert!(!failure.metric().is_empty());
        assert_ne!(failure.actual(), failure.limit());
    }
    assert!(metrics.to_json(false).starts_with("{\"passed\":false,"));
}
