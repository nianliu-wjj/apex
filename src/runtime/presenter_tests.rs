//! Simulated presentation ages exercise the production damage lifecycle against full pixels.
//! This is not a native Windows multi-buffer or partial BitBlt measurement.

use super::*;
use apex::core::Rect;
use apex::scene::{Fill, Node, Quad, Scene};

fn state() -> SoftwareFrameState {
    (PhysicalSize::new(128, 96), Color::rgb(17, 27, 39), 1.25)
}

fn dirty(x: f32) -> Result<DamageTracker, Box<dyn std::error::Error>> {
    let mut damage = DamageTracker::default();
    damage.record_change(
        Some(Rect::from_xywh(x, 0.0, 16.0, 16.0).ok_or("rect")?),
        None,
        0.0,
    );
    Ok(damage)
}

#[test]
fn matching_age_one_borrows_current_and_full_current_stays_full()
-> Result<(), Box<dyn std::error::Error>> {
    let mut history = SoftwareDamageState::default();
    let current = dirty(0.0)?;
    assert!(history.for_buffer(state(), &current, 1).is_full_redraw());
    history.finish(
        state(),
        &current,
        Ok(Some((Duration::ZERO, Duration::ZERO))),
    )?;
    let direct = history.for_buffer(state(), &current, 1);
    assert!(matches!(direct, Cow::Borrowed(_)));
    assert!(std::ptr::eq(direct.as_ref(), &current));
    let mut full = DamageTracker::default();
    full.mark_full();
    assert!(history.for_buffer(state(), &full, 1).is_full_redraw());
    assert!(history.for_buffer(state(), &full, 5).is_full_redraw());
    assert!(history.for_buffer(state(), &current, 6).is_full_redraw());
    Ok(())
}

#[test]
fn failed_or_non_drawable_frames_invalidate_without_swallowing_the_result()
-> Result<(), Box<dyn std::error::Error>> {
    let current = dirty(0.0)?;
    let mut invalid_scale_pixels = [0u32; 1];
    let scale_error = Framebuffer::draw_to(
        &mut invalid_scale_pixels,
        PhysicalSize::new(1, 1),
        state().1,
        0.0,
        &[],
        None,
    )
    .err()
    .ok_or("expected scale error")?;
    let extent_error = Framebuffer::pixel_count(PhysicalSize::new(u32::MAX, u32::MAX))
        .err()
        .ok_or("expected extent error")?;
    for error in [
        RenderError::BufferLength {
            actual: 1,
            expected: 12288,
        },
        RenderError::Framebuffer(scale_error),
        RenderError::Framebuffer(extent_error),
    ] {
        let expected_kind = std::mem::discriminant(&error);
        let expected_message = error.to_string();
        let mut history = SoftwareDamageState::default();
        history.finish(
            state(),
            &current,
            Ok(Some((Duration::ZERO, Duration::ZERO))),
        )?;
        assert!(!history.for_buffer(state(), &current, 1).is_full_redraw());
        let returned = history
            .finish(state(), &current, Err(error))
            .err()
            .ok_or("the actual render error must be returned")?;
        assert_eq!(std::mem::discriminant(&returned), expected_kind);
        assert_eq!(returned.to_string(), expected_message);
        assert!(history.for_buffer(state(), &current, 1).is_full_redraw());
        assert!(
            history
                .history
                .resolve_with_current(&current, 2)
                .is_full_redraw()
        );
        let timing = (Duration::from_nanos(7), Duration::from_nanos(11));
        assert_eq!(
            history.finish(state(), &current, Ok(Some(timing)))?,
            Some(timing)
        );
        assert!(!history.for_buffer(state(), &current, 1).is_full_redraw());
        assert!(history.for_buffer(state(), &current, 5).is_full_redraw());
        for _ in 0..4 {
            history.finish(state(), &DamageTracker::default(), Ok(Some(timing)))?;
        }
        assert!(!history.for_buffer(state(), &current, 5).is_full_redraw());
        assert!(history.for_buffer(state(), &current, 6).is_full_redraw());
    }
    let mut history = SoftwareDamageState::default();
    history.finish(
        state(),
        &current,
        Ok(Some((Duration::ZERO, Duration::ZERO))),
    )?;
    let non_drawable = (PhysicalSize::new(0, 96), state().1, state().2);
    assert!(matches!(
        history.finish(non_drawable, &current, Ok(None)),
        Ok(None)
    ));
    assert!(history.for_buffer(state(), &current, 1).is_full_redraw());
    assert!(
        history
            .history
            .resolve_with_current(&current, 2)
            .is_full_redraw()
    );
    history.finish(
        state(),
        &current,
        Ok(Some((Duration::ZERO, Duration::ZERO))),
    )?;
    assert!(!history.for_buffer(state(), &current, 1).is_full_redraw());
    assert!(history.for_buffer(state(), &current, 5).is_full_redraw());
    for _ in 0..4 {
        history.finish(
            state(),
            &DamageTracker::default(),
            Ok(Some((Duration::ZERO, Duration::ZERO))),
        )?;
    }
    assert!(!history.for_buffer(state(), &current, 5).is_full_redraw());
    Ok(())
}

#[test]
fn size_background_scale_changes_propagate_full_damage_to_old_buffers()
-> Result<(), Box<dyn std::error::Error>> {
    let empty = DamageTracker::default();
    let baseline = state();
    let changed = [
        (PhysicalSize::new(97, 83), baseline.1, baseline.2),
        (baseline.0, Color::rgb(230, 220, 210), baseline.2),
        (baseline.0, baseline.1, 2.0),
    ];
    for changed in changed {
        let mut history = SoftwareDamageState::default();
        for _ in 0..5 {
            history.finish(baseline, &empty, Ok(Some((Duration::ZERO, Duration::ZERO))))?;
        }
        assert!(!history.for_buffer(baseline, &empty, 5).is_full_redraw());
        assert!(history.for_buffer(changed, &empty, 1).is_full_redraw());
        history.finish(changed, &empty, Ok(Some((Duration::ZERO, Duration::ZERO))))?;
        assert!(history.for_buffer(changed, &empty, 2).is_full_redraw());
        assert!(history.for_buffer(changed, &empty, 5).is_full_redraw());
        for _ in 0..4 {
            history.finish(changed, &empty, Ok(Some((Duration::ZERO, Duration::ZERO))))?;
        }
        assert!(!history.for_buffer(changed, &empty, 5).is_full_redraw());
    }
    Ok(())
}

#[test]
fn rotating_buffers_with_empty_frames_failures_and_state_changes_match_full_pixels()
-> Result<(), Box<dyn std::error::Error>> {
    for buffer_count in 1..=6 {
        for base_scale in [0.75, 1.25, 2.0] {
            let mut history = SoftwareDamageState::default();
            let mut buffers = vec![Vec::<u32>::new(); buffer_count];
            let mut last_presented = vec![None::<usize>; buffer_count];
            let mut presented = 0usize;
            let mut previous = None::<(Rect, Color)>;
            let mut reference = Framebuffer::default();
            let mut partial = 0;
            let mut ages = [false; 7];
            let mut out_of_history = 0;
            for frame in 0..48 {
                let size = if frame < 13 {
                    PhysicalSize::new(128, 96)
                } else {
                    PhysicalSize::new(97, 83)
                };
                let background = if frame < 23 {
                    Color::rgb(17, 27, 39)
                } else {
                    Color::rgb(198, 219, 232)
                };
                let scale = if frame < 31 {
                    base_scale
                } else {
                    base_scale + 0.25
                };
                let state = (size, background, scale);
                let count = Framebuffer::pixel_count(size)?;
                for buffer in &mut buffers {
                    buffer.resize(count, u32::MAX);
                }
                let next = if frame % 5 == 0 && previous.is_some() {
                    previous.ok_or("previous")?
                } else {
                    (
                        Rect::from_xywh(
                            -3.375 + (frame % 7) as f32 * 9.5,
                            6.125 + (frame % 3) as f32 * 7.375,
                            7.125,
                            8.75,
                        )
                        .ok_or("moving rect")?,
                        Color::rgb((frame * 29 % 251) as u8, 80, 190),
                    )
                };
                let mut current = DamageTracker::default();
                if previous != Some(next) {
                    current.record_change(previous.map(|(rect, _)| rect), Some(next.0), 0.0);
                }
                let mut scene = Scene::default();
                scene.insert(
                    None,
                    Node::default().with_draw(Some(
                        Quad::new(next.0, Fill::Solid(next.1.into()))
                            .rounded(3.25)
                            .into(),
                    )),
                )?;
                let items = scene.paint_items();
                reference.draw(size, background, scale, &items)?;
                let slot = frame % buffer_count;
                // Failed attempts do not advance the presentation age or damage history.
                let age = last_presented[slot].map_or(0, |last| presented - last);
                if age <= 6 {
                    ages[age] = true;
                }
                let repaint = history.for_buffer(state, &current, age);
                if age >= 6 {
                    assert!(
                        repaint.is_full_redraw(),
                        "missing history must force full pixels"
                    );
                    out_of_history += 1;
                }
                if !repaint.is_full_redraw() {
                    partial += 1;
                }
                Framebuffer::draw_to(
                    &mut buffers[slot],
                    size,
                    background,
                    scale,
                    &items,
                    Some(repaint.as_ref()),
                )?;
                assert_eq!(
                    buffers[slot],
                    reference.pixels(),
                    "frame {frame}, buffers {buffer_count}, age {age}, scale {scale}"
                );
                previous = Some(next);
                if frame == 19 || frame == 37 {
                    let mut invalid_pixels = [0u32; 1];
                    let error = Framebuffer::draw_to(
                        &mut invalid_pixels,
                        PhysicalSize::new(1, 1),
                        background,
                        0.0,
                        &[],
                        None,
                    )
                    .err()
                    .ok_or("expected scale error")?;
                    assert!(matches!(history.finish(state, &current,
                        Err(RenderError::Framebuffer(error))),
                        Err(RenderError::Framebuffer(FramebufferError::Scale(scale))) if scale == 0.0));
                } else {
                    history.finish(state, &current, Ok(Some((Duration::ZERO, Duration::ZERO))))?;
                    last_presented[slot] = Some(presented);
                    presented += 1;
                }
            }
            if buffer_count <= 5 {
                assert!(
                    partial > 0,
                    "the comparison must exercise partial rasterization"
                );
            } else {
                assert!(
                    out_of_history > 0,
                    "age six must exercise the full fallback"
                );
                assert_eq!(
                    partial, 0,
                    "a six-buffer ring exceeds four completed frames"
                );
            }
            assert!(
                ages[buffer_count],
                "the scheduled buffer age must actually occur"
            );
        }
    }
    Ok(())
}

#[test]
fn physical_present_damage_matches_aa_bounds_and_falls_back_safely()
-> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(300, 200);

    // 1. 空脏区（例如 OS expose 重绘）与全量重绘必须回退到整帧 present。
    let empty = DamageTracker::default();
    assert!(physical_present_damage(&empty, size, 1.5).is_none());
    let mut full = DamageTracker::default();
    full.mark_full();
    assert!(physical_present_damage(&full, size, 1.5).is_none());

    // 2. 非法缩放因子必须安全回退。
    let partial = dirty(16.0)?;
    assert!(physical_present_damage(&partial, size, 0.0).is_none());
    assert!(physical_present_damage(&partial, size, f32::NAN).is_none());

    // 3. 1.5x 分数 DPI 下脏区 [16, 0, 32, 16] 逻辑像素映射到 [24, 0, 48, 24] 再外扩 ±1 物理像素并裁剪。
    let rects = physical_present_damage(&partial, size, 1.5).ok_or("expected partial rects")?;
    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].x, 23);
    assert_eq!(rects[0].y, 0);
    assert_eq!(rects[0].width.get(), 26);
    assert_eq!(rects[0].height.get(), 25);

    // 4. 覆盖全屏的脏区应回退到单次整帧 present，避免多余分块。
    let mut cover = DamageTracker::default();
    cover.record_change(
        Some(Rect::from_xywh(0.0, 0.0, 300.0, 200.0).ok_or("cover rect")?),
        None,
        0.0,
    );
    assert!(physical_present_damage(&cover, size, 1.0).is_none());
    Ok(())
}
