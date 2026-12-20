//! Reproducibility, zero-step fuzzing, leaks and performance thresholds.

use apex::components::Element;
use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex_test::{BenchGate, FuzzDriver, Harness, LeakGuard, RefreshTier};

#[test]
fn leak_guard_clones_observe_shared_resource_lifetime() {
    let guard = LeakGuard::new();
    let clone = guard.clone();
    let first = guard.track();
    let second = clone.track();
    assert_eq!(guard.live_count(), 2);
    assert!(guard.assert_zero_leaks().is_err());
    drop(first);
    assert_eq!(clone.live_count(), 1);
    drop(second);
    assert!(guard.assert_zero_leaks().is_ok());
}

#[test]
fn benchmark_nearest_rank_percentiles_and_empty_inputs() {
    let gate = BenchGate::new(8.0, 5.0);
    let empty = gate.evaluate(&[]);
    assert_eq!(
        (empty.p50_ms(), empty.p95_ms(), empty.p99_ms()),
        (0.0, 0.0, 0.0)
    );
    assert!(empty.passed());
    assert!(empty.hit_target_tier());
    assert_eq!(empty.achieved_tier(), Some(RefreshTier::Hz180));
    let report = gate.evaluate(&[8.0, 1.0, 5.0, 2.0]);
    assert_eq!(
        (report.p50_ms(), report.p95_ms(), report.p99_ms()),
        (2.0, 8.0, 8.0)
    );
    assert!(report.passed());
    assert!(report.hit_target_tier());
    assert!(!gate.evaluate(&[9.0]).passed());
    assert!(!gate.evaluate(&[6.0]).hit_target_tier());
    assert!(BenchGate::high_refresh_default().evaluate(&[1.0]).passed());
    for tier in [
        RefreshTier::Hz120,
        RefreshTier::Hz144,
        RefreshTier::Hz165,
        RefreshTier::Hz180,
    ] {
        assert_eq!(RefreshTier::classify(tier.budget_ms()), Some(tier));
        assert_eq!(tier.budget_ms(), 1000.0 / f64::from(tier.fps()));
    }
    assert_eq!(RefreshTier::classify(100.0), None);
    assert_eq!(RefreshTier::classify(f64::NAN), None);
}

#[test]
fn identical_seeds_reproduce_event_effects() -> Result<(), Box<dyn std::error::Error>> {
    let make = || {
        Harness::new(
            PhysicalSize::new(32, 32),
            1.0,
            Color::default(),
            Reactive::default(),
            || Element::button("Button", || {}).width(32.0).height(32.0),
        )
    };
    let mut first = make()?;
    let mut second = make()?;
    let zero = FuzzDriver::new(0).run(&mut first, 0)?;
    assert_eq!((zero.steps_executed(), zero.frames_rendered()), (0, 0));
    let a = FuzzDriver::new(42).run(&mut first, 100)?;
    let b = FuzzDriver::new(42).run(&mut second, 100)?;
    assert_eq!(a, b);
    assert_eq!(first.pixels(), second.pixels());
    Ok(())
}
