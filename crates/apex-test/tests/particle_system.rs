//! Deterministic software tests and an opt-in particle workload measurement.

use std::io::Write;
use std::time::{Duration, Instant};

use apex::components::{
    Element, Role,
    widgets::{ParticleEmitter, ParticleSystem},
};
use apex::core::{Color, PhysicalSize, Rect};
use apex::reactive::Reactive;
use apex_test::Harness;

const WHITE: Color = Color::rgb(255, 255, 255);

#[test]
fn particle_system_renders_clipped_seeded_burst_and_expires_without_waking()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let unrelated = graph.signal(2.0);
    let show = graph.signal(true);
    let mut harness = Harness::new(PhysicalSize::new(128, 96), 1.0, WHITE, graph, {
        let (show, unrelated) = (show.clone(), unrelated.clone());
        move || {
            let emitter = ParticleEmitter::new([39.0, 20.0], 0.0, 0.0, 1500.0, 0.24);
            let effect = show.get().then(|| {
                ParticleSystem::new(emitter, 2, 42)
                    .with_burst(4)
                    .view(40.0, 40.0)
                    .key("particles")
            });
            Element::column(
                [Element::column([]).height(8.0)]
                    .into_iter()
                    .chain(effect)
                    .chain([Element::column([]).height(unrelated.get())]),
            )
        }
    })?;
    let particle_layer = harness
        .query()?
        .find_by_role(Role::Presentation)
        .ok_or("particle layer")?;
    assert_eq!(
        harness.query()?.bounds(particle_layer),
        Rect::from_xywh(0.0, 8.0, 40.0, 40.0)
    );
    assert_eq!(harness.query()?.paint_item_count(), 2);
    let background = WHITE.rgb32();
    let pixel = |h: &Harness, x: usize, y: usize| h.pixels()[128 * y + x];
    assert_ne!(pixel(&harness, 38, 27), background);
    assert_eq!(pixel(&harness, 40, 27), background);
    assert!(!harness.run_frame()?);

    harness.advance(Duration::from_millis(50));
    assert!(harness.run_frame()?);
    assert_eq!(pixel(&harness, 38, 27), background);
    assert_ne!(pixel(&harness, 38, 31), background);
    assert_eq!(pixel(&harness, 40, 31), background);
    unrelated.set(12.0);
    harness.run_frame()?;
    assert_eq!(
        harness.query()?.find_by_role(Role::Presentation),
        Some(particle_layer)
    );
    assert_ne!(pixel(&harness, 38, 31), background);
    for _ in 0..2 {
        harness.advance(Duration::from_millis(100));
        assert!(harness.run_frame()?);
    }
    assert_eq!(harness.query()?.paint_item_count(), 0);
    assert!(harness.pixels().iter().all(|&pixel| pixel == background));
    harness.advance(Duration::from_secs(5));
    assert!(!harness.run_frame()?);
    show.set(false);
    harness.run_frame()?;
    assert!(harness.query()?.find_by_role(Role::Presentation).is_none());
    Ok(())
}

#[test]
#[ignore = "local release performance measurement; wall-clock timings are machine dependent"]
#[allow(clippy::assertions_on_constants)]
fn particle_system_10k_software_frame_budget() -> Result<(), Box<dyn std::error::Error>> {
    assert!(!cfg!(debug_assertions), "measure the release profile");
    let mut out = std::io::stdout().lock();
    let mut all = Vec::new();
    for run in 1..=5 {
        let mut harness = Harness::new(
            PhysicalSize::new(640, 480),
            1.0,
            WHITE,
            Reactive::default(),
            || {
                let emitter = ParticleEmitter::new([320.0, 240.0], 0.0, 150.0, 18.0, 20.0);
                ParticleSystem::new(emitter, 10_000, 42)
                    .with_burst(10_000)
                    .view(640.0, 480.0)
            },
        )?;
        let mut samples = Vec::with_capacity(60);
        for frame in 0..70 {
            harness.advance(Duration::from_nanos(16_666_667));
            let start = Instant::now();
            assert!(harness.run_frame()?);
            if frame >= 10 {
                samples.push(start.elapsed().as_secs_f64() * 1_000.0);
            }
        }
        assert_eq!(harness.query()?.paint_item_count(), 10_000);
        assert!(!harness.run_frame()?);
        samples.sort_unstable_by(f64::total_cmp);
        writeln!(
            out,
            "run={run} particles=10000 backend=software frames=60 p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3}",
            samples[29], samples[56], samples[59], samples[59]
        )?;
        all.extend(samples);
    }
    all.sort_unstable_by(f64::total_cmp);
    writeln!(
        out,
        "all_frames=300 p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3}",
        all[149], all[284], all[296], all[299]
    )?;
    assert!(all[284] <= 1_000.0 / 60.0, "misses 60 Hz CPU frame budget");
    Ok(())
}
