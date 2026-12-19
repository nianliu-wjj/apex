//! Deterministic playback, interruption, and software-pixel acceptance.

use std::time::{Duration, Instant};

use anyhow::Context;
use apex::runtime::{
    AnimationError, Clock, Color, Easing, Fill, HeadlessWindow, ManualClock, Node, PhysicalSize,
    Player, Presence, Quad, Rect, Spring, Timeline, Track,
};

const fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[test]
fn timeline_holds_offsets_and_rejects_invalid_tracks() -> anyhow::Result<()> {
    let timeline = Timeline::new([
        Track::new(ms(50), [(ms(0), 0.0), (ms(100), 20.0)], Easing::Linear)?,
        Track::new(ms(0), [(ms(0), 0.0), (ms(100), 16.0)], Easing::Smooth)?,
    ]);
    assert_eq!(timeline.duration(), ms(150));
    assert_eq!(timeline.sample(0, ms(25)), Some(0.0));
    assert_eq!(timeline.sample(0, ms(100)), Some(10.0));
    assert_eq!(timeline.sample(0, ms(200)), Some(20.0));
    assert_eq!(timeline.sample(1, ms(25)), Some(2.5));
    assert_eq!(timeline.sample(2, ms(25)), None);
    for frames in [
        vec![],
        vec![(ms(1), 0.0)],
        vec![(ms(0), f32::NAN)],
        vec![(ms(0), 1.0); 2],
    ] {
        assert!(matches!(
            Track::new(ms(0), frames, Easing::Linear),
            Err(AnimationError::Keyframes)
        ));
    }
    assert!(matches!(
        Track::new(Duration::MAX, [(ms(0), 0.0), (ms(1), 1.0)], Easing::Linear),
        Err(AnimationError::Duration)
    ));
    let start = Instant::now();
    let mut clock = ManualClock::new(start);
    assert_eq!(clock.advance(Duration::MAX), Err(AnimationError::Clock));
    assert_eq!(clock.now(), start);
    Ok(())
}

#[test]
fn playback_depends_on_elapsed_time_not_tick_count() -> anyhow::Result<()> {
    let timeline = Timeline::new([Track::new(
        ms(0),
        [(ms(0), 0.0), (ms(200), 200.0)],
        Easing::Linear,
    )?]);
    let start = Instant::now();
    let mut clock = ManualClock::new(start);
    let (mut dense, mut sparse) = (Player::new(timeline.clone()), Player::new(timeline));
    for player in [&mut dense, &mut sparse] {
        player.set_rate(start, 0.75)?;
        player.play(start);
    }
    for _ in 0..100 {
        clock.advance(ms(1))?;
        dense.tick(clock.now());
    }
    assert_eq!(sparse.tick(clock.now()), ms(75));
    assert_eq!(dense.tick(start), ms(75));
    assert_eq!(
        dense.set_rate(clock.now(), f64::NAN),
        Err(AnimationError::Rate)
    );
    dense.set_rate(clock.now(), 2.0)?;
    clock.advance(ms(25))?;
    dense.pause(clock.now());
    assert_eq!(dense.sample(0), Some(125.0));
    clock.advance(ms(60))?;
    dense.reverse(clock.now());
    assert!(!dense.is_running());
    dense.seek(clock.now(), ms(100));
    dense.play(clock.now());
    clock.advance(ms(30))?;
    assert_eq!(dense.tick(clock.now()), ms(40));
    clock.advance(ms(21))?;
    assert_eq!(dense.tick(clock.now()), Duration::ZERO);
    assert!(!dense.is_running());
    Ok(())
}

#[test]
fn spring_honors_velocity_and_presence_retargets_without_jumps() -> anyhow::Result<()> {
    assert!(matches!(
        Spring::new(0.0, 0.5, 1.0),
        Err(AnimationError::Spring)
    ));
    for damping in [0.35, 1.0, 2.0] {
        let spring = Spring::new(12.0, damping, 1.5)?;
        let elapsed = Duration::from_micros(1);
        assert!(spring.sample(Duration::ZERO).abs() < 1e-10);
        assert!((spring.sample(elapsed) / elapsed.as_secs_f64() - 1.5).abs() < 0.001);
        assert!((spring.sample(ms(6_000)) - 1.0).abs() < 1e-7);
    }
    assert!(Spring::new(12.0, 0.35, 0.0)?.sample(ms(280)) > 1.1);
    let mut clock = ManualClock::new(Instant::now());
    let mut presence = Presence::new(false, ms(100));
    assert!(!presence.is_present());
    presence.show(true, clock.now(), false);
    clock.advance(ms(50))?;
    presence.show(false, clock.now(), false);
    assert_eq!(presence.tick(clock.now()), 0.5);
    assert!(presence.is_present());
    clock.advance(ms(25))?;
    assert_eq!(presence.tick(clock.now()), 0.25);
    presence.show(true, clock.now(), false);
    clock.advance(ms(75))?;
    assert_eq!(presence.tick(clock.now()), 1.0);
    assert!(!presence.is_running());
    presence.show(false, clock.now(), true);
    assert_eq!(presence.tick(clock.now()), 0.0);
    assert!(!presence.is_present());
    let mut instant = Presence::new(false, Duration::ZERO);
    instant.show(true, clock.now(), false);
    assert_eq!(instant.tick(clock.now()), 1.0);
    assert!(!instant.is_running());
    Ok(())
}

#[test]
fn animation_moves_pixels_and_settled_scene_stays_idle() -> anyhow::Result<()> {
    let mut clock = ManualClock::new(Instant::now());
    let mut player = Player::new(Timeline::new([Track::new(
        ms(0),
        [(ms(0), 0.0), (ms(100), 16.0)],
        Easing::Linear,
    )?]));
    let bg = Color::rgb(4, 8, 12);
    let fg = Color::rgb(12, 70, 180);
    let mut window = HeadlessWindow::new(PhysicalSize::new(32, 12), bg);
    let card = |x| -> anyhow::Result<Node> {
        let bounds = Rect::from_xywh(x, 2.0, 6.0, 6.0).context("card rectangle")?;
        Ok(Node::default().with_draw(Some(Quad::new(bounds, Fill::Solid(fg.into())).into())))
    };
    let initial = card(0.0)?;
    let node = window.update_scene(|scene| scene.insert(None, initial))?;
    assert!(window.render()?);
    let pixel = |window: &HeadlessWindow, x| window.pixels().get(4 * 32 + x).copied();
    assert_eq!(pixel(&window, 2_usize), Some(fg.rgb32()));
    player.play(clock.now());
    for x in [8, 16] {
        clock.advance(ms(50))?;
        player.tick(clock.now());
        let next = card(player.sample(0).context("movement track")?)?;
        window.update_scene(|scene| scene.update(node, next))?;
        assert!(window.render()?);
        assert_eq!(pixel(&window, 2), Some(bg.rgb32()));
        assert_eq!(pixel(&window, x + 2), Some(fg.rgb32()));
    }
    assert!(!player.is_running());
    let final_card = card(16.0)?;
    window.update_scene(|scene| scene.update(node, final_card))?;
    assert!(!window.render()?);
    assert_eq!(window.stats().frames(), 3);
    Ok(())
}

#[test]
fn timeline_labels_and_stagger_drive_yoyo_across_missed_frames() -> anyhow::Result<()> {
    use apex::runtime::stagger;
    use std::num::NonZeroU32;

    let mut timeline = Timeline::default();
    let ms = Duration::from_millis;
    timeline.set_label("enter", ms(25));
    let track = timeline.push_after(
        "enter",
        stagger(3, ms(25)),
        [(ms(0), 0.0), (ms(900), 1.0)],
        Easing::Linear,
    )?;
    assert_eq!(timeline.duration(), ms(1000));
    let start = Instant::now();
    let mut player = Player::repeating(
        timeline,
        NonZeroU32::new(2).ok_or(AnimationError::Duration)?,
        true,
    )?;
    player.play(start);
    assert_eq!(player.tick(start + ms(1000)), ms(1000));
    assert_eq!(player.sample(track), Some(1.0));
    assert_eq!(player.tick(start + ms(1450)), ms(550));
    assert_eq!(player.sample(track), Some(0.5));
    assert_eq!(player.tick(start + ms(2300)), ms(0));
    assert_eq!(player.sample(track), Some(0.0));
    assert!(!player.is_running());
    Ok(())
}

#[test]
fn signed_authored_tracks_preserve_clock_endpoints_through_seek_and_yoyo() -> anyhow::Result<()> {
    use std::num::NonZeroU32;

    let timeline = Timeline::new([Track::from_milliseconds(
        -0.125,
        [(0.0, 0.0), (1.3333333, 10.0)],
        Easing::Linear,
    )?]);
    let period = timeline.duration();
    assert!((timeline.duration_milliseconds() - 1.2083333).abs() < 1.0e-10);
    assert_eq!(timeline.track_offset_milliseconds(0), Some(-0.125));
    assert!(
        (timeline
            .sample(0, Duration::ZERO)
            .context("initial value")?
            - 0.9375)
            .abs()
            < 1.0e-5
    );
    assert_eq!(timeline.sample(0, period), Some(10.0));
    assert_eq!(timeline.sample_milliseconds(0, f64::NAN), None);

    let start = Instant::now();
    let mut player = Player::new(timeline.clone());
    player.seek(start, period);
    assert_eq!(player.sample(0), Some(10.0));
    assert!(!player.is_running());
    player.seek(start, Duration::ZERO);
    player.play(start);
    assert_eq!(player.tick(start + period), period);
    assert_eq!(player.sample(0), Some(10.0));
    assert!(!player.is_running());

    let mut repeated = Player::repeating(timeline, NonZeroU32::new(2).context("cycles")?, true)?;
    repeated.play(start);
    assert_eq!(repeated.tick(start + period), period);
    assert_eq!(repeated.sample(0), Some(10.0));
    assert!(repeated.is_running());
    assert_eq!(repeated.tick(start + period * 2), Duration::ZERO);
    assert!((repeated.sample(0).context("yoyo value")? - 0.9375).abs() < 1.0e-5);
    assert!(!repeated.is_running());
    Ok(())
}

#[test]
fn native_tracks_keep_nanosecond_order_at_large_clock_offsets() -> anyhow::Result<()> {
    let offset = Duration::from_secs(u64::MAX - 1);
    let timeline = Timeline::new([Track::new(
        offset,
        [(Duration::ZERO, 0.0), (Duration::from_nanos(2), 2.0)],
        Easing::Linear,
    )?]);
    assert_eq!(
        timeline.sample(0, offset + Duration::from_nanos(1)),
        Some(1.0)
    );
    assert_eq!(timeline.sample(0, timeline.duration()), Some(2.0));
    let offset = Duration::from_secs(9_007_199_254_740_000);
    let timeline = Timeline::new([
        Track::new(
            offset,
            [(Duration::ZERO, 0.0), (Duration::from_nanos(2), 2.0)],
            Easing::Linear,
        )?,
        Track::from_milliseconds(0.0, [(0.0, 0.0), (1.0, 1.0)], Easing::Linear)?,
    ]);
    assert_eq!(timeline.duration(), offset + Duration::from_nanos(2));
    assert_eq!(timeline.sample(0, timeline.duration()), Some(2.0));
    Ok(())
}
