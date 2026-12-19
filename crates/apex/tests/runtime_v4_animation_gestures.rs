//! V4 tests for Animation v2 (`TimelineDsl`, `CompositionV2`, `Animatable`, `AnimationScope`,
//! `LayoutTransition`, `BaseWave`, `CollapseTransition`, `NumberAnimation`, `IconSwitchTransition`,
//! `split_text`, `TextScramble`, `SvgDrawable`, `SvgMorph`, `MotionPath`) and `GestureRecognizer`.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use apex::core::{Point, Rect};
use apex::runtime::{
    Animatable, AnimationScope, BaseWave, CollapseTransition, CompositionV2, Easing, Gesture,
    GestureRecognizer, IconSwitchTransition, LayoutTransition, MotionMode, MotionPath,
    MotionPolicy, Node, NumberAnimation, Scene, SplitMode, StaggerAxis, StaggerFrom, SvgDrawable,
    SvgMorph, TextScramble, TimelineDsl, compose_property_values, split_text,
};

#[test]
fn timeline_dsl_composition_animatable_and_scope_revert() -> Result<(), Box<dyn std::error::Error>>
{
    let mut tl = TimelineDsl::new();
    tl.label("intro", Duration::from_millis(100));
    tl.add(
        "x",
        "0",
        Duration::from_millis(200),
        0.0,
        100.0,
        Easing::Linear,
    )?;
    tl.add(
        "y",
        "<<+=50",
        Duration::from_millis(200),
        0.0,
        50.0,
        Easing::Linear,
    )?;
    tl.add(
        "opacity",
        "intro+=100",
        Duration::from_millis(100),
        0.0,
        1.0,
        Easing::Linear,
    )?;
    assert_eq!(tl.total_duration(), Duration::from_millis(300));

    let done = Rc::new(Cell::new(false));
    let done_ref = Rc::clone(&done);
    tl.completion().on_complete(move || done_ref.set(true));

    tl.advance(Duration::from_millis(100));
    assert_eq!(tl.sample_target("x"), Some(50.0));
    assert!(!done.get());

    tl.complete();
    assert!(done.get());
    assert_eq!(tl.sample_target("opacity"), Some(1.0));

    tl.stretch(Duration::from_millis(600));
    assert_eq!(tl.total_duration(), Duration::from_millis(600));
    tl.restart();
    assert!(!tl.completion().is_resolved());

    let baselines = tl.revert();
    assert_eq!(baselines.get("x"), Some(&0.0));
    assert_eq!(tl.total_duration(), Duration::ZERO);
    tl.add(
        "y",
        "+=10",
        Duration::from_millis(20),
        0.0,
        1.0,
        Easing::Linear,
    )?;
    assert_eq!(tl.total_duration(), Duration::from_millis(30));

    // CompositionV2: Replace / Blend / Additive / Muted
    let composed = compose_property_values(
        10.0,
        &[
            (CompositionV2::Replace, 20.0),
            (CompositionV2::Additive, 15.0), // delta +5 => 25
            (CompositionV2::Muted, 999.0),
        ],
    );
    assert!((composed - 25.0).abs() < 1e-6);

    // Animatable velocity-preserving spring channels
    let mut anim = Animatable::new(260.0, 26.0);
    anim.animate_from_to("x", 0.0, 100.0);
    for _ in 0..30 {
        anim.step(1.0 / 60.0);
    }
    let mid = anim.value("x").ok_or("missing channel")?;
    assert!(mid > 50.0);

    // AnimationScope media query + clean revert
    let mut scope = AnimationScope::new()
        .with_width_range(Some(600.0), Some(1400.0))
        .with_reduced_motion(false);
    assert!(scope.matches_media(1024.0, false));
    assert!(!scope.matches_media(480.0, false));
    scope.apply("scale", 1.0, 1.2);
    assert_eq!(scope.value("scale"), Some(1.2));
    let restored = scope.revert();
    assert_eq!(restored.get("scale"), Some(&1.0));
    assert_eq!(scope.value("scale"), None);
    Ok(())
}

#[test]
fn layout_transition_and_naive_animation_primitives_respect_motion_policy()
-> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let full = MotionPolicy::new(MotionMode::Full);
    let reduced = MotionPolicy::new(MotionMode::Reduced);
    let disabled = MotionPolicy::new(MotionMode::Disabled);
    assert_eq!(
        reduced.duration(Duration::from_millis(300)),
        Duration::from_millis(50)
    );
    assert_eq!(
        disabled.duration(Duration::from_millis(300)),
        Duration::ZERO
    );

    // LayoutTransition auto-FLIP
    let mut scene = Scene::default();
    let node = scene.insert(None, Node::default())?;
    let r0 = Rect::from_xywh(0.0, 0.0, 100.0, 40.0).ok_or("r0")?;
    let r1 = Rect::from_xywh(100.0, 0.0, 100.0, 40.0).ok_or("r1")?;
    let mut lt = LayoutTransition::new();
    lt.capture_first(HashMap::from([(node, r0)]));
    assert_eq!(
        lt.commit_last(
            HashMap::from([(node, r1)]),
            t0,
            Duration::from_millis(200),
            Easing::Linear,
            full
        ),
        1
    );
    assert!(lt.is_running());
    let mid = lt
        .sample(node, t0 + Duration::from_millis(100))
        .ok_or("mid rect")?;
    assert!((mid.edges()[0] - 50.0).abs() < 1.0);
    let end = lt
        .sample(node, t0 + Duration::from_millis(250))
        .ok_or("end rect")?;
    assert_eq!(end, r1);
    assert!(!lt.is_running());

    // BaseWave
    let mut wave = BaseWave::new(Duration::from_millis(200));
    wave.trigger(t0, full);
    let frame = wave
        .sample(t0 + Duration::from_millis(100))
        .ok_or("wave frame")?;
    assert!(frame.scale() > 1.0 && frame.opacity() > 0.0);
    assert!(wave.sample(t0 + Duration::from_millis(250)).is_none());

    // CollapseTransition
    let mut collapse = CollapseTransition::new(false, 0.0);
    collapse.set_expanded(true, 120.0, t0, Duration::from_millis(200), full);
    let h_mid = collapse.sample_height(t0 + Duration::from_millis(100));
    assert!(h_mid > 0.0 && h_mid < 120.0);
    assert_eq!(
        collapse.sample_height(t0 + Duration::from_millis(250)),
        120.0
    );

    // NumberAnimation
    let mut num = NumberAnimation::new(0.0, 100.0, Duration::from_millis(200), 1, Easing::Linear);
    num.start(t0, full);
    assert_eq!(num.formatted(t0 + Duration::from_millis(100)), "50.0");
    assert_eq!(num.formatted(t0 + Duration::from_millis(300)), "100.0");

    // IconSwitchTransition
    let mut icon = IconSwitchTransition::new("sun", Duration::from_millis(200));
    icon.switch_to("moon", t0, full);
    let sw_mid = icon.sample(t0 + Duration::from_millis(100));
    assert_eq!(sw_mid.outgoing(), "sun");
    assert_eq!(sw_mid.incoming(), "moon");
    assert!((sw_mid.incoming_opacity() - 0.5).abs() < 1e-4);
    Ok(())
}

#[test]
fn split_text_scramble_svg_helpers_and_multi_touch_gestures()
-> Result<(), Box<dyn std::error::Error>> {
    let items = split_text(
        "Apex UI Kit",
        SplitMode::Words,
        Duration::from_millis(50),
        StaggerFrom::Center,
        None,
        StaggerAxis::Both,
        None,
    );
    assert_eq!(items.len(), 3);
    assert_eq!(items[1].delay(), Duration::ZERO);
    assert_eq!(items[0].delay(), Duration::from_millis(50));

    let scramble = TextScramble::new("APEX", 42);
    assert_eq!(scramble.sample(1.0), "APEX");
    assert_eq!(scramble.sample(0.0).chars().count(), 4);

    let drawable = SvgDrawable::new(120.0);
    assert_eq!(drawable.dash_state(0.25), (120.0, 90.0));

    let morphed = SvgMorph::morph(
        &[Point::new(0.0, 0.0), Point::new(100.0, 0.0)],
        &[
            Point::new(0.0, 100.0),
            Point::new(50.0, 100.0),
            Point::new(100.0, 100.0),
        ],
        0.5,
    );
    assert_eq!(morphed.len(), 3);
    assert!((*morphed[1].y() - 50.0).abs() < 1e-4);

    let path = MotionPath::new(vec![Point::new(0.0, 0.0), Point::new(100.0, 0.0)]);
    let (pos, heading) = path.sample(0.5).ok_or("motion sample")?;
    assert!((*pos.x() - 50.0).abs() < 1e-4);
    assert!(heading.abs() < 1e-4);

    // Multi-touch GestureRecognizer: 8 DIP drag threshold, inertia release, pinch & rotate, long-press
    let t0 = Instant::now();
    let mut rec = GestureRecognizer::new();
    rec.pointer_down(1, Point::new(10.0, 10.0), t0);
    assert!(
        rec.pointer_move(1, Point::new(13.0, 10.0), t0 + Duration::from_millis(16))
            .is_empty()
    );
    let pan = rec.pointer_move(1, Point::new(30.0, 10.0), t0 + Duration::from_millis(32));
    assert!(matches!(pan.as_slice(), [Gesture::Pan { dx, .. }] if *dx > 10.0));
    let inertia = rec.pointer_up(1);
    assert!(matches!(inertia, Some(Gesture::Inertia { vx, .. }) if vx > 100.0));

    // Two-finger pinch & rotate
    rec.pointer_down(1, Point::new(0.0, 0.0), t0);
    rec.pointer_down(2, Point::new(100.0, 0.0), t0);
    let two_finger = rec.pointer_move(2, Point::new(0.0, 200.0), t0 + Duration::from_millis(20));
    assert!(
        two_finger
            .iter()
            .any(|g| matches!(g, Gesture::Pinch(r) if *r > 1.5))
    );
    assert!(
        two_finger
            .iter()
            .any(|g| matches!(g, Gesture::Rotate(a) if *a > 1.0))
    );
    let _ = rec.pointer_up(1);
    let _ = rec.pointer_up(2);

    // Long-press
    rec.pointer_down(3, Point::new(50.0, 50.0), t0);
    assert!(rec.tick(t0 + Duration::from_millis(200)).is_none());
    assert!(matches!(
        rec.tick(t0 + Duration::from_millis(600)),
        Some(Gesture::LongPress(_))
    ));
    Ok(())
}

#[test]
fn number_animation_model_preserves_duration_across_disabled_run_and_finite_extremes() {
    let now = Instant::now();
    let half = Duration::from_millis(50);
    let mut number = NumberAnimation::new(-f64::MAX, f64::MAX, 2 * half, 1, Easing::Linear);
    assert_eq!(number.sample(now), -f64::MAX);
    number.start(now, MotionPolicy::new(MotionMode::Disabled));
    assert_eq!(number.sample(now), f64::MAX);
    number.start(now, MotionPolicy::default());
    assert_eq!(number.sample(now), -f64::MAX);
    assert_eq!(number.formatted(now + half), "0.0");
    assert_eq!(number.sample(now + 2 * half), f64::MAX);
}
