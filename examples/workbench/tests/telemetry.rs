//! Every refresh tier, invalid samples and non-monotonic timestamps.

use apex::runtime::Backend;
use apex_workbench::telemetry::{
    FpsTracker, FrameBudgetHealth, HistorySample, SamplingMode, TargetRefreshRate,
    compute_effective_hz,
};
use std::time::{Duration, Instant};

#[test]
fn refresh_tiers_and_health_thresholds_are_consistent() {
    for tier in TargetRefreshRate::ALL {
        assert_eq!(TargetRefreshRate::from_hz(tier.hz()), Some(tier));
        assert_eq!(tier.budget_ms(), 1000.0 / f64::from(tier.hz()));
        assert!(!tier.label().is_empty());
        assert_eq!(compute_effective_hz(tier, false, Some(60)), tier.hz());
        assert_eq!(
            compute_effective_hz(tier, true, Some(60)),
            tier.hz().min(60)
        );
    }
    assert_eq!(TargetRefreshRate::from_hz(90), None);
    for (value, expected) in [
        (8.0, FrameBudgetHealth::Healthy),
        (8.1, FrameBudgetHealth::Warning),
        (12.0, FrameBudgetHealth::Warning),
        (12.1, FrameBudgetHealth::OverBudget),
        (f64::NAN, FrameBudgetHealth::Healthy),
    ] {
        assert_eq!(FrameBudgetHealth::classify(value, 8.0), expected);
        assert!(!expected.label().is_empty());
    }
    let invalid = HistorySample::new(f64::NAN, f64::INFINITY, -1.0);
    assert_eq!(invalid.render_ms(), 0.0);
    assert_eq!(invalid.fps_estimate(), 0.0);
    assert_eq!(invalid.health(), FrameBudgetHealth::Healthy);
    assert!(invalid.height_ratio() > 0.0);
    assert_eq!(HistorySample::new(100.0, 60.0, 8.0).height_ratio(), 1.0);
    assert_eq!(
        SamplingMode::Continuous.toggle().toggle(),
        SamplingMode::Continuous
    );
}

#[test]
fn tracker_recovers_non_monotonic_timestamps_and_retains_monitor_on_reset() {
    let mut tracker = FpsTracker::new(SamplingMode::OnDemandIdle, TargetRefreshRate::Hz180, true);
    tracker.set_monitor_hz(Some(60));
    let now = Instant::now();
    tracker.record_frame(
        Backend::Auto,
        1.0,
        1,
        0,
        None,
        now + Duration::from_millis(20),
    );
    assert_eq!(tracker.snapshot().backend_label(), "Software");
    tracker.record_frame(Backend::Auto, 2.0, 2, 1, Some(3), now);
    assert_eq!(tracker.snapshot().backend_label(), "GPU");
    assert_eq!(tracker.snapshot().last_gpu_draw_calls(), Some(3));
    tracker.mark_idle();
    assert!(tracker.snapshot().is_idle());
    tracker.set_mode(SamplingMode::Continuous);
    assert!(!tracker.snapshot().is_idle());
    tracker.set_mode(SamplingMode::Continuous);
    tracker.set_target_rate(TargetRefreshRate::Hz240);
    tracker.set_target_rate(TargetRefreshRate::Hz240);
    tracker.reset();
    assert_eq!(tracker.snapshot().sample_count(), 0);
    assert_eq!(tracker.snapshot().monitor_hz(), Some(60));
    assert_eq!(tracker.effective_target_hz(), 60);
    tracker.set_monitor_hz(Some(0));
    assert_eq!(tracker.snapshot().monitor_hz(), None);
    assert_eq!(tracker.effective_target_hz(), 240);
}
