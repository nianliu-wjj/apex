//! Exercises the shimmer in the real software renderer on a deterministic clock.

use std::time::Duration;

use apex::components::widgets::Shimmer;
use apex::components::{ConfigOverrides, Role, UiConfig};
use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex_test::Harness;

type TestResult = Result<(), Box<dyn std::error::Error>>;
const VIEWPORT: PhysicalSize = PhysicalSize::new(140, 84);
const BACKGROUND: Color = Color::rgb(255, 255, 255);

#[test]
fn shimmer_samples_phase_and_wraps_after_1200ms_despite_dropped_frames() -> TestResult {
    let mut initial = Harness::new(VIEWPORT, 1.0, BACKGROUND, Reactive::default(), || {
        Shimmer::new(true, 0.0).view(96.0, 32.0, &UiConfig::new())
    })?;
    let offset = Harness::new(VIEWPORT, 1.0, BACKGROUND, Reactive::default(), || {
        Shimmer::new(true, 0.25).view(96.0, 32.0, &UiConfig::new())
    })?;
    let phase_zero = initial.pixels().to_vec();
    let query = initial.query()?;
    assert!(query.find_by_role(Role::Presentation).is_some());
    assert_eq!(query.paint_item_count(), 1);
    assert_ne!(phase_zero, offset.pixels());
    initial.advance(Duration::from_millis(16));
    assert!(!initial.run_frame()?);
    initial.advance(Duration::from_millis(1_484));
    assert!(initial.run_frame()?);
    assert_eq!(initial.pixels(), offset.pixels());
    initial.advance(Duration::from_millis(900));
    assert!(initial.run_frame()?);
    assert_eq!(initial.pixels(), phase_zero);

    assert_eq!(Shimmer::new(true, -0.75), Shimmer::new(true, 0.25));
    assert_eq!(Shimmer::new(true, f32::NAN), Shimmer::new(true, 0.0));
    Ok(())
}

#[test]
fn shimmer_inactive_and_reduced_motion_match_static_skeleton_without_submissions() -> TestResult {
    let graph = Reactive::default();
    let state = graph.signal((true, false));
    let mut shimmer = Harness::new(VIEWPORT, 1.0, BACKGROUND, graph, {
        let state = state.clone();
        move || {
            let (active, reduced) = state.get();
            let config = UiConfig::merge(
                &UiConfig::new(),
                &ConfigOverrides::new().reduced_motion(reduced),
            );
            Shimmer::new(active, 0.25).view(96.0, 32.0, &config)
        }
    })?;
    let static_view = Harness::new(VIEWPORT, 1.0, BACKGROUND, Reactive::default(), || {
        apex::components::widgets::skeleton(96.0, 32.0, &UiConfig::new())
    })?;
    assert_ne!(shimmer.pixels(), static_view.pixels());
    for suppressed in [(false, false), (true, true)] {
        state.set(suppressed);
        assert!(shimmer.run_frame()?);
        assert_eq!(shimmer.pixels(), static_view.pixels());
        let before = shimmer.stats().frames();
        shimmer.advance(Duration::from_secs(30));
        assert!(!shimmer.run_frame()?);
        assert_eq!(shimmer.stats().frames(), before);
        state.set((true, false));
        assert!(shimmer.run_frame()?);
        assert_ne!(shimmer.pixels(), static_view.pixels());
    }
    Ok(())
}
