//! Incremental software paint must agree with a fresh framebuffer.

use apex_core::{Color, PhysicalSize, Rect};
use apex_scene::{DamageTracker, Fill, Node, Quad, Scene};
use apex_software::{Framebuffer, FramebufferError};

#[test]
fn damage_erases_moved_content_and_falls_back_after_clear() -> Result<(), Box<dyn std::error::Error>>
{
    let old = Rect::from_xywh(3.0, 3.0, 7.0, 6.0).ok_or("old quad")?;
    let new = Rect::from_xywh(19.0, 9.0, 7.0, 6.0).ok_or("new quad")?;
    let quad = |rect| {
        Node::default().with_draw(Some(
            Quad::new(rect, Fill::Solid(Color::rgb(250, 10, 80).into()))
                .rounded(3.0)
                .into(),
        ))
    };
    let mut scene = Scene::default();
    let node = scene.insert(None, quad(old))?;
    let size = PhysicalSize::new(70, 40);
    let background = Color::rgb(10, 20, 30);
    let mut incremental = Framebuffer::default();
    let mut reference = Framebuffer::default();
    let first_paint = scene.paint_items();
    incremental.draw(size, background, 1.25, &first_paint)?;
    let mut native_pixels = vec![u32::MAX; Framebuffer::pixel_count(size)?];
    Framebuffer::draw_to(
        &mut native_pixels,
        size,
        background,
        1.25,
        &first_paint,
        None,
    )?;
    assert_eq!(native_pixels, incremental.pixels());
    scene.update(node, quad(new))?;
    let paint = scene.paint_items();
    let mut damage = DamageTracker::default();
    damage.record_change(Some(old), Some(new), 0.0);
    incremental.draw_damage(size, background, 1.25, &paint, &damage)?;
    reference.draw(size, background, 1.25, &paint)?;
    assert_eq!(incremental.pixels(), reference.pixels());

    Framebuffer::draw_to(
        &mut native_pixels,
        size,
        background,
        1.25,
        &paint,
        Some(&damage),
    )?;
    assert_eq!(native_pixels, reference.pixels());
    let mut wrong_size = [u32::MAX; 1];
    assert!(matches!(
        Framebuffer::draw_to(&mut wrong_size, size, background, 1.25, &paint, None),
        Err(FramebufferError::BufferLength {
            actual: 1,
            expected: 2800
        })
    ));
    assert_eq!(wrong_size, [u32::MAX]);

    incremental.clear(size, background)?;
    damage.clear();
    incremental.draw_damage(size, background, 1.25, &paint, &damage)?;
    assert_eq!(incremental.pixels(), reference.pixels());
    assert!(matches!(
        incremental.draw_damage(size, background, f32::NAN, &paint, &damage),
        Err(FramebufferError::Scale(_))
    ));
    assert_eq!(incremental.pixels(), reference.pixels());
    Ok(())
}

#[test]
fn opaque_quad_spans_match_scalar_with_fractional_clip_and_damage()
-> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(81, 62);
    let background = Color::rgb(18, 32, 59);
    let clip = Rect::from_edges(3.25, 2.5, 33.0, 43.125).ok_or("clip")?;
    let old = Rect::from_edges(13.375, 11.0, 23.625, 26.125).ok_or("old")?;
    let new = Rect::from_edges(19.125, 18.5, 29.125, 29.0).ok_or("new")?;
    let backdrop = Rect::from_edges(-8.625, 6.375, 49.125, 38.625).ok_or("backdrop")?;
    let thin = Rect::from_edges(4.0, 4.75, 33.0, 5.25).ok_or("thin")?;
    for scale in [0.75, 1.0, 1.25, 1.5, 2.0, 2.75] {
        for radius in [0.0, 1.75, 6.0, 24.0] {
            let rect = |bounds, color: Color| {
                Node::default()
                    .with_draw(Some(
                        Quad::new(bounds, Fill::Solid(color.into()))
                            .rounded(radius)
                            .into(),
                    ))
                    .with_clip(Some(clip))
            };
            let mut scene = Scene::default();
            scene.insert(None, rect(backdrop, Color::rgb(193, 132, 90)))?;
            scene.insert(None, rect(thin, Color::rgb(245, 216, 4)))?;
            let color = Color::rgb(20, 141, 230);
            let moving = scene.insert(None, rect(old, color))?;
            let mut reference = Framebuffer::default();
            let mut native = vec![0; Framebuffer::pixel_count(size)?];
            let items = scene.paint_items();
            reference.draw_parallel(size, background, scale, &items, 2)?;
            Framebuffer::draw_to(&mut native, size, background, scale, &items, None)?;
            assert_eq!(
                native,
                reference.pixels(),
                "full repaint at scale {scale}, radius {radius}"
            );

            scene.update(moving, rect(new, color))?;
            let mut damage = DamageTracker::default();
            damage.record_change(Some(old), Some(new), 0.0);
            assert!(!damage.is_full_redraw());
            let items = scene.paint_items();
            reference.draw_parallel(size, background, scale, &items, 2)?;
            Framebuffer::draw_to(&mut native, size, background, scale, &items, Some(&damage))?;
            assert_eq!(
                native,
                reference.pixels(),
                "damage repaint at scale {scale}, radius {radius}"
            );
        }
    }
    Ok(())
}
