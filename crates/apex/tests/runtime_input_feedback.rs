//! 输入反馈：光标点与旋钮环形水波（Mirui `input_feedback` 对标）。

use std::time::{Duration, Instant};

use apex::core::Point;
use apex::runtime::{CursorDot, KnobRing, MotionMode, MotionPolicy};

fn full() -> MotionPolicy {
    MotionPolicy::new(MotionMode::Full)
}

#[test]
fn cursor_dot_holds_then_fades() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let mut dot = CursorDot::new().with_style(6.0, Duration::from_millis(400));
    let anchor = Point::new(24.0, 18.0);
    dot.trigger(anchor, t0, full());
    assert!(dot.is_running());

    // 停留段（0..=35%）：不透明度保持满值，半径轻微扩张。
    let hold = dot
        .sample(t0 + Duration::from_millis(100))
        .ok_or("hold frame")?;
    assert_eq!(hold.center(), anchor);
    assert!((hold.opacity() - 1.0).abs() < f32::EPSILON);
    assert!(hold.radius() > 6.0);

    // 淡出段：不透明度单调下降，半径收窄。
    let mid = dot
        .sample(t0 + Duration::from_millis(300))
        .ok_or("fade frame")?;
    assert!(mid.opacity() < 1.0 && mid.opacity() > 0.0);
    assert!(mid.radius() < 6.25);

    // 结束后清空锚点。
    assert!(dot.sample(t0 + Duration::from_millis(500)).is_none());
    assert!(!dot.is_running());
    Ok(())
}

#[test]
fn cursor_dot_idle_without_trigger_and_retrigger_replaces_anchor()
-> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let mut dot = CursorDot::new();
    assert!(dot.sample(t0).is_none());

    let first = Point::new(10.0, 10.0);
    let second = Point::new(90.0, 40.0);
    dot.trigger(first, t0, full());
    dot.trigger(second, t0 + Duration::from_millis(50), full());
    let frame = dot
        .sample(t0 + Duration::from_millis(60))
        .ok_or("retrigger frame")?;
    // 锚点被后一次触发替换，位置取第二个点。
    assert_eq!(frame.center(), second);
    Ok(())
}

#[test]
fn cursor_dot_disabled_motion_cancels_feedback() {
    let t0 = Instant::now();
    let mut dot = CursorDot::new();
    // `Disabled` 把有效时长归零，反馈不启动。
    let disabled = MotionPolicy::new(MotionMode::Disabled);
    dot.trigger(Point::new(1.0, 2.0), t0, disabled);
    assert!(!dot.is_running());
    assert!(dot.sample(t0).is_none());
}

#[test]
fn cursor_dot_reduced_motion_shortens_to_fifty_milliseconds()
-> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let mut dot = CursorDot::new().with_style(4.0, Duration::from_millis(400));
    // `Reduced` 不取消动画，只把时长压到 50 ms。
    let reduced = MotionPolicy::new(MotionMode::Reduced);
    dot.trigger(Point::new(3.0, 4.0), t0, reduced);
    assert!(dot.is_running());
    assert!(dot.sample(t0 + Duration::from_millis(25)).is_some());
    assert!(dot.sample(t0 + Duration::from_millis(60)).is_none());
    Ok(())
}

#[test]
fn knob_ring_expands_and_thins() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let mut ring = KnobRing::new().with_style(28.0, 4.0);
    assert!(ring.nudge(1.5, t0, full()));
    assert!(ring.is_running());

    let frame = ring
        .sample(t0 + Duration::from_millis(200))
        .ok_or("ring frame")?;
    assert!(frame.clockwise());
    assert!(frame.radius() > 28.0);
    assert!(frame.thickness() < 4.0);
    assert!(frame.opacity() > 0.0 && frame.opacity() < 0.7);

    // 环宽随进度单调收窄、不透明度单调下降。
    let later = ring
        .sample(t0 + Duration::from_millis(250))
        .ok_or("later frame")?;
    assert!(later.thickness() <= frame.thickness());
    assert!(later.opacity() <= frame.opacity());

    assert!(ring.sample(t0 + Duration::from_millis(400)).is_none());
    assert!(!ring.is_running());
    Ok(())
}

#[test]
fn knob_ring_direction_follows_delta_sign() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = Instant::now();
    let mut ring = KnobRing::new();
    assert!(ring.nudge(-2.0, t0, full()));
    let frame = ring
        .sample(t0 + Duration::from_millis(50))
        .ok_or("ccw frame")?;
    assert!(!frame.clockwise());
    Ok(())
}

#[test]
fn knob_ring_ignores_zero_and_disabled_motion() {
    let t0 = Instant::now();
    let mut ring = KnobRing::new();
    assert!(!ring.nudge(0.0, t0, full()));
    assert!(!ring.nudge(f32::NAN, t0, full()));
    // `Disabled` 把有效时长归零，反馈不启动。
    let disabled = MotionPolicy::new(MotionMode::Disabled);
    assert!(!ring.nudge(1.0, t0, disabled));
    assert!(ring.sample(t0).is_none());
}

#[test]
fn knob_ring_arc_is_clamped() {
    let ring = KnobRing::new().with_arc(Duration::from_millis(100), 5_000.0);
    assert!((ring.arc_degrees() - 360.0).abs() < f32::EPSILON);
    let ring = KnobRing::new().with_arc(Duration::from_millis(100), 0.0);
    assert!((ring.arc_degrees() - 1.0).abs() < f32::EPSILON);
}
