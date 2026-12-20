//! Every release budget threshold and telemetry serialization.
use apex::cli::{BenchMetrics, evaluate_budget};

#[test]
fn exact_thresholds_pass_and_each_exceeded_budget_is_reported() {
    let metrics = BenchMetrics::new(0, 1.0, 4.0, 1.0, 20, 0.90, 0.98, 7.83);
    assert!(evaluate_budget(metrics).passed());
    assert_eq!(
        (
            metrics.idle_software_frames(),
            metrics.static_1080p_p50_ms(),
            metrics.static_1080p_p99_ms(),
            metrics.list_100k_scroll_ms(),
            metrics.scene_batches(),
            metrics.shaping_hit_rate(),
            metrics.glyph_hit_rate(),
            metrics.hello_binary_mb()
        ),
        (0, 1.0, 4.0, 1.0, 20, 0.90, 0.98, Some(7.83))
    );
    assert!(metrics.to_json(true).starts_with("{\"passed\":true,"));
    let failed = evaluate_budget(BenchMetrics::new(1, 1.1, 4.1, 1.1, 21, 0.89, 0.97, 7.84));
    assert!(!failed.passed());
    assert_eq!(failed.violations().len(), 8);
    for failure in failed.violations() {
        assert!(!failure.metric().is_empty());
        assert_ne!(failure.actual(), failure.limit());
    }
    assert!(metrics.to_json(false).starts_with("{\"passed\":false,"));
}

#[test]
fn invalid_samples_cannot_pass_the_budget_gate() {
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        for metrics in [
            BenchMetrics::new(0, invalid, 1.0, 1.0, 1, 1.0, 1.0, 1.0),
            BenchMetrics::new(0, 0.0, invalid, 1.0, 1, 1.0, 1.0, 1.0),
            BenchMetrics::new(0, 0.0, 1.0, invalid, 1, 1.0, 1.0, 1.0),
            BenchMetrics::new(0, 0.0, 1.0, 1.0, 1, invalid, 1.0, 1.0),
            BenchMetrics::new(0, 0.0, 1.0, 1.0, 1, 1.0, invalid, 1.0),
            BenchMetrics::new(0, 0.0, 1.0, 1.0, 1, 1.0, 1.0, invalid),
        ] {
            assert!(
                !evaluate_budget(metrics).passed(),
                "invalid sample passed: {metrics:?}"
            );
        }
    }
    for metrics in [
        BenchMetrics::new(0, 2.0, 1.0, 1.0, 1, 1.0, 1.0, 1.0),
        BenchMetrics::new(0, 0.0, 0.0, 0.0, 0, 1.0, 1.0, 1.0),
        BenchMetrics::new(0, 0.0, 0.0, 0.0, 1, 1.01, 1.0, 1.0),
        BenchMetrics::new(0, 0.0, 0.0, 0.0, 1, 1.0, 1.01, 1.0),
        BenchMetrics::new(0, 0.0, 0.0, 0.0, 1, 1.0, 1.0, 0.0),
    ] {
        assert!(
            !evaluate_budget(metrics).passed(),
            "invalid sample passed: {metrics:?}"
        );
    }
    assert!(evaluate_budget(BenchMetrics::new(0, 0.0, 0.0, 0.0, 1, 1.0, 1.0, 1.0)).passed());
}

#[test]
fn nonfinite_samples_serialize_as_null() {
    let metrics = BenchMetrics::new(
        0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    let json = metrics.to_json(evaluate_budget(metrics).passed());
    assert_eq!(
        json,
        "{\"passed\":false,\"idle_software_frames\":0,\"static_1080p_p50_ms\":null,\"static_1080p_p99_ms\":null,\"list_100k_scroll_ms\":null,\"scene_batches\":1,\"shaping_hit_rate\":null,\"glyph_hit_rate\":null,\"hello_binary_mb\":null}"
    );
}
