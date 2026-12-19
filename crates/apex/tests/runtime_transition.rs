//! Scalar retargeting, color interpolation and FLIP boundary behavior.

use std::time::{Duration, Instant};

use apex::runtime::{Color, Easing, FlipAnimator, Rect, Rgba, StyleTransition};

#[test]
fn scalar_transition_retargets_and_rejects_nonfinite_values() {
    let now = Instant::now();
    let mut transition = StyleTransition::new(0.0, Duration::from_millis(100), Easing::Linear);
    transition.set_target(f32::NAN, now, false);
    transition.set_target(f32::INFINITY, now, false);
    assert_eq!(transition.value(), 0.0);
    assert!(!transition.is_running());
    transition.set_target(10.0, now, false);
    assert_eq!(transition.tick(now + Duration::from_millis(50)), 5.0);
    transition.set_target(15.0, now + Duration::from_millis(50), false);
    assert_eq!(transition.tick(now + Duration::from_millis(100)), 10.0);
    assert_eq!(transition.tick(now + Duration::from_millis(150)), 15.0);
    assert!(!transition.is_running());
    transition.set_target(15.0, now, false);
    assert!(!transition.is_running());
    transition.set_target(2.0, now, true);
    assert_eq!(transition.value(), 2.0);
}

#[test]
fn zero_duration_and_color_endpoints_settle_exactly() {
    let now = Instant::now();
    let mut transition = StyleTransition::new(1.0, Duration::ZERO, Easing::Smooth);
    transition.set_target(3.0, now, false);
    assert_eq!(transition.tick(now), 3.0);
    assert!(!transition.is_running());
    let a = Rgba::new(Color::rgb(0, 10, 20), 0);
    let b = Rgba::new(Color::rgb(100, 110, 120), 200);
    assert_eq!(StyleTransition::interpolate_rgba(a, b, -1.0), a);
    assert_eq!(StyleTransition::interpolate_rgba(a, b, 2.0), b);
    assert_eq!(
        StyleTransition::interpolate_rgba(a, b, 0.5),
        Rgba::new(Color::rgb(50, 60, 70), 100)
    );
}

#[test]
fn flip_interpolates_size_and_position_and_handles_unrecorded_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let now = Instant::now();
    let first = Rect::from_xywh(0.0, 0.0, 10.0, 20.0).ok_or("first rect")?;
    let last = Rect::from_xywh(20.0, 40.0, 30.0, 40.0).ok_or("last rect")?;
    let mut flip = FlipAnimator::default();
    assert_eq!(flip.sample(1, now), None);
    flip.animate_to_last(
        2,
        last,
        now,
        Duration::from_millis(100),
        Easing::Linear,
        false,
    );
    assert_eq!(flip.sample(2, now), Some(last));
    assert!(!flip.is_running());
    flip.record_first(1, first);
    flip.animate_to_last(
        1,
        last,
        now,
        Duration::from_millis(100),
        Easing::Linear,
        false,
    );
    assert_eq!(flip.sample(1, now), Some(first));
    assert_eq!(
        flip.sample(1, now + Duration::from_millis(50))
            .ok_or("sample")?
            .edges(),
        [10.0, 20.0, 30.0, 50.0]
    );
    assert_eq!(flip.sample(1, now + Duration::from_millis(100)), Some(last));
    assert!(!flip.is_running());
    for (duration, reduced) in [(Duration::ZERO, false), (Duration::from_secs(1), true)] {
        flip.record_first(1, first);
        flip.animate_to_last(1, last, now, duration, Easing::Smooth, reduced);
        assert_eq!(flip.sample(1, now), Some(last));
        assert!(!flip.is_running());
    }
    Ok(())
}
