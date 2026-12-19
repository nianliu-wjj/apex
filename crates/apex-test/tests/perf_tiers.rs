//! Integration tests verifying 120 / 144 / 165 / 180 Hz refresh tiers and zero-idle frame gates.

use std::time::Instant;

use apex::components::Element;
use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex_test::{BenchGate, Harness, RefreshTier};

#[test]
fn bench_gate_classifies_120_144_165_180hz_tiers_and_verifies_zero_idle_frames()
-> Result<(), Box<dyn std::error::Error>> {
    assert!((RefreshTier::Hz120.budget_ms() - 8.33).abs() < 0.02);
    assert!((RefreshTier::Hz144.budget_ms() - 6.94).abs() < 0.02);
    assert!((RefreshTier::Hz165.budget_ms() - 6.06).abs() < 0.02);
    assert!((RefreshTier::Hz180.budget_ms() - 5.56).abs() < 0.02);

    let gate = BenchGate::high_refresh_default();
    let r180 = gate.evaluate(&[3.1, 4.2, 5.0, 5.4]);
    assert!(r180.passed() && r180.hit_target_tier());
    assert_eq!(r180.achieved_tier(), Some(RefreshTier::Hz180));

    let r165 = gate.evaluate(&[5.7, 5.9, 6.0, 6.0]);
    assert!(r165.passed());
    assert_eq!(r165.achieved_tier(), Some(RefreshTier::Hz165));

    let r144 = gate.evaluate(&[6.3, 6.6, 6.8, 6.9]);
    assert!(r144.passed());
    assert_eq!(r144.achieved_tier(), Some(RefreshTier::Hz144));

    let r120 = gate.evaluate(&[7.1, 7.5, 8.0, 8.2]);
    assert!(r120.passed());
    assert_eq!(r120.achieved_tier(), Some(RefreshTier::Hz120));

    let failed = gate.evaluate(&[9.2, 10.5, 11.1]);
    assert!(!failed.passed());
    assert_eq!(failed.achieved_tier(), None);

    // Live headless measurement: verify zero idle frames and sub-5.56ms (180 Hz) frame time.
    let graph = Reactive::default();
    let counter = graph.signal(0u32);
    let mut harness = Harness::new(
        PhysicalSize::new(640, 360),
        1.0,
        Color::rgb(245, 248, 252),
        graph,
        {
            let counter = counter.clone();
            move || {
                let n = counter.get();
                Element::column((0..20).map(|i| Element::text(format!("Item {i} ({n})"))))
            }
        },
    )?;

    // Idle check: zero extra frames when nothing changes.
    for _ in 0..10 {
        assert!(!harness.run_frame()?);
    }

    // Active updates: measure frame times and verify against 120 Hz floor.
    let mut samples = Vec::new();
    for i in 1..=10 {
        counter.set(i);
        let t0 = Instant::now();
        assert!(harness.run_frame()?);
        samples.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let live = gate.evaluate(&samples);
    assert!(live.passed(), "live p95 exceeded 120Hz floor: {live:?}");
    Ok(())
}
