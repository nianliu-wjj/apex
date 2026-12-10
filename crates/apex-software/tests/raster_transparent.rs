//! Transparent image, mask and gradient rendering with independent expected pixels.

use apex_core::{Color, PhysicalSize, Rect, Rgba};
use apex_scene::{Bitmap, BitmapFormat, Fill, ImageQuad, Node, Quad, Scene};
use apex_software::Framebuffer;

#[test]
fn transparent_image_and_mask_preserve_alpha_and_clip() -> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(2, 1);
    let bounds = Rect::from_xywh(0.0, 0.0, 2.0, 1.0).ok_or("bounds")?;
    for (format, bytes, tint, expected) in [
        (
            BitmapFormat::Rgba8Srgb,
            vec![255, 0, 0, 255, 0, 0, 255, 0],
            Rgba::from(Color::rgb(255, 255, 255)),
            vec![255, 0, 0, 255, 0, 0, 0, 0],
        ),
        (
            BitmapFormat::Mask8,
            vec![255, 0],
            Rgba::from(Color::rgb(0, 255, 0)),
            vec![0, 255, 0, 255, 0, 0, 0, 0],
        ),
    ] {
        let image = ImageQuad::new(Bitmap::new(size, format, bytes)?, bounds).tinted(tint);
        let mut scene = Scene::default();
        let id = scene.insert(None, Node::default().with_draw(Some(image.clone().into())))?;
        let mut framebuffer = Framebuffer::default();
        assert_eq!(
            framebuffer.draw_transparent(size, 1.0, &scene.paint_items())?,
            expected
        );
        let clip = Rect::from_xywh(3.0, 0.0, 1.0, 1.0).ok_or("clip")?;
        scene.update(
            id,
            Node::default()
                .with_draw(Some(image.into()))
                .with_clip(Some(clip)),
        )?;
        assert_eq!(
            framebuffer.draw_transparent(size, 1.0, &scene.paint_items())?,
            vec![0; 8]
        );
        framebuffer.draw(size, Color::default(), 1.0, &scene.paint_items())?;
        assert_eq!(framebuffer.pixels(), &[0, 0]);
    }
    Ok(())
}

#[test]
fn transparent_gradient_interpolates_in_linear_light() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let bounds = Rect::from_xywh(0.0, 0.0, 1.0, 2.0).ok_or("bounds")?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(
                bounds,
                Fill::Vertical {
                    top: Color::rgb(255, 0, 0).into(),
                    bottom: Color::rgb(0, 0, 255).into(),
                },
            )
            .into(),
        )),
    )?;
    let rgba = Framebuffer::default().draw_transparent(
        PhysicalSize::new(1, 2),
        1.0,
        &scene.paint_items(),
    )?;
    assert_eq!(rgba[3], 255);
    assert_eq!(rgba[7], 255);
    assert!(rgba[0] > rgba[2]);
    assert!(rgba[4] < rgba[6]);
    assert!(rgba[0].abs_diff(rgba[6]) <= 1);
    assert!(rgba[2].abs_diff(rgba[4]) <= 1);
    Ok(())
}

#[test]
fn rounded_strokes_leave_the_middle_and_outer_corners_transparent()
-> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(32, 24);
    let bounds = Rect::from_xywh(2.0, 2.0, 28.0, 20.0).ok_or("bounds")?;
    let fill = Fill::Solid(Color::rgb(0, 128, 255).into());
    let mut fb = Framebuffer::default();
    for (radius, stroke) in [(8.0, 2.0), (2.0, 5.0), (8.0, 12.0)] {
        let mut scene = Scene::default();
        scene.insert(
            None,
            Node::default().with_draw(Some(
                Quad::new(bounds, fill)
                    .rounded(radius)
                    .stroked(stroke)
                    .into(),
            )),
        )?;
        let items = scene.paint_items();
        let rgba = fb.draw_transparent(size, 1.0, &items)?;
        let alpha = |x: usize, y: usize| rgba[(y * 32 + x) * 4 + 3];
        assert_eq!(alpha(16, 2), 255);
        assert_eq!(alpha(16, 12), if stroke < 10.0 { 0 } else { 255 });
        if radius == 8.0 {
            assert_eq!(alpha(2, 2), 0);
            assert!((1..255).contains(&alpha(4, 4)));
        }
        fb.draw(size, Color::default(), 1.0, &items)?;
        let mut parallel = Framebuffer::default();
        parallel.draw_parallel(size, Color::default(), 1.0, &items, 3)?;
        assert_eq!(fb.pixels(), parallel.pixels());
    }
    Ok(())
}

#[test]
fn srgb_gradient_interpolates_before_linear_compositing() -> Result<(), Box<dyn std::error::Error>>
{
    let size = PhysicalSize::new(2, 17);
    let mut scene = Scene::default();
    let gray = |v| Color::rgb(v, v, v);
    for (x, top, bottom) in [
        (0.0, gray(0).into(), gray(255).into()),
        (
            1.0,
            Rgba::new(Color::rgb(255, 0, 0), 0),
            Color::rgb(0, 0, 255).into(),
        ),
    ] {
        let bounds = Rect::from_xywh(x, 0.0, 1.0, 17.0).ok_or("bounds")?;
        scene.insert(
            None,
            Node::default().with_draw(Some(
                Quad::new(bounds, Fill::VerticalSrgb { top, bottom }).into(),
            )),
        )?;
    }
    let items = scene.paint_items();
    let mut frame = Framebuffer::default();
    // Gray is halfway in encoded space (not 188, the linear-light midpoint).
    // The transparent red contributes no red; half-intensity linear blue encodes to 188.
    assert_eq!(
        &frame.draw_transparent(size, 1.0, &items)?[64..72],
        [128, 128, 128, 255, 0, 0, 188, 128]
    );
    frame.draw(size, Color::default(), 1.0, &items)?;
    assert_eq!(&frame.pixels()[16..18], &[0x0080_8080, 0x0000_00bc]);
    let mut parallel = Framebuffer::default();
    parallel.draw_parallel(size, Color::default(), 1.0, &items, 2)?;
    assert_eq!(parallel.pixels(), frame.pixels());
    Ok(())
}
