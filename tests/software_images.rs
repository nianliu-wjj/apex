//! Software bitmap golden pixels cover tint, clipping and transparent atlas samples.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, PhysicalSize, Rect, Rgba};
use apex_base::scene::{Bitmap, BitmapError, BitmapFormat, ImageQuad, Node, Scene};
use apex_render::software::Framebuffer;

#[test]
fn image_crop_and_mask_sample_shared_bitmap_regions_in_painter_order()
-> Result<(), Box<dyn std::error::Error>> {
    let row = PhysicalSize::new(2, 1);
    assert!(matches!(
        Bitmap::new(row, BitmapFormat::Mask8, vec![255]),
        Err(BitmapError::Length { .. })
    ));
    let color = Bitmap::new(
        row,
        BitmapFormat::Rgba8Srgb,
        vec![255, 0, 0, 128, 0, 255, 0, 255],
    )?;
    let mask = Bitmap::new(row, BitmapFormat::Mask8, vec![0, 255])?;
    let bounds = Rect::from_xywh(0.0, 0.0, 4.0, 1.0).ok_or("test bounds")?;
    assert!(matches!(
        ImageQuad::new(mask.clone(), bounds).with_source([0, 0, 3, 1]),
        Err(BitmapError::Source(_))
    ));
    let mut scene = Scene::default();
    scene.insert(
        None,
        Node::default().with_draw(Some(ImageQuad::new(color, bounds).into())),
    )?;
    scene.insert(
        None,
        Node::default()
            .with_draw(Some(
                ImageQuad::new(mask, bounds)
                    .tinted(Color::rgb(0, 0, 255).into())
                    .into(),
            ))
            .with_clip(Rect::from_xywh(0.0, 0.0, 3.0, 1.0)),
    )?;
    let mut framebuffer = Framebuffer::default();
    framebuffer.draw(
        PhysicalSize::new(4, 1),
        Color::default(),
        1.0,
        &scene.paint_items(),
    )?;
    assert_eq!(
        framebuffer.pixels(),
        &[0x00bc0000, 0x00bc0000, 0x000000ff, 0x0000ff00]
    );
    Ok(())
}

#[test]
fn cropped_mask_rows_match_the_independent_rgba_sampler() -> Result<(), Box<dyn std::error::Error>>
{
    let size = PhysicalSize::new(80, 6);
    let samples: Vec<_> = (0..480)
        .map(|index| [0, 51, 200, 255, 124, 248, 0][index % 7])
        .collect();
    let rgba = samples
        .iter()
        .flat_map(|&alpha| [255, 255, 255, alpha])
        .collect();
    let mask = Bitmap::new(size, BitmapFormat::Mask8, samples)?;
    let rgba = Bitmap::new(size, BitmapFormat::Rgba8Srgb, rgba)?;
    let extent = PhysicalSize::new(160, 21);
    let clear = Color::rgb(184, 14, 119);
    for (scale, left, width, right, clip) in [
        // Consecutive samples: clipped 1:1, including fractional logical size at HiDPI.
        (1.0, -1.25, 8.0, 11, true),
        (1.5, 0.2, 8.0 / 1.5, 11, true),
        // Repeated and skipped samples, plus the wide source region.
        (1.25, 0.7, 12.0, 11, true),
        (0.75, 1.4, 8.0, 11, true),
        (1.0, 0.0, 75.0, 78, false),
    ] {
        let bounds = Rect::from_xywh(left, 0.25, width, 5.0).ok_or("test bounds")?;
        let clip = clip
            .then(|| Rect::from_xywh(0.45, 1.0, 5.4, 4.0).ok_or("test clip"))
            .transpose()?;
        let render = |bitmap| -> Result<_, Box<dyn std::error::Error>> {
            let quad = ImageQuad::new(bitmap, bounds)
                .with_source([3, 1, right, 5])?
                .tinted(Rgba::new(Color::rgb(9, 220, 137), 173));
            let mut scene = Scene::default();
            scene.insert(
                None,
                Node::default().with_draw(Some(quad.into())).with_clip(clip),
            )?;
            let mut buffer = Framebuffer::default();
            buffer.draw(extent, clear, scale, &scene.paint_items())?;
            Ok(buffer)
        };
        let actual = render(mask.clone())?;
        let expected = render(rgba.clone())?;
        assert!(
            expected
                .pixels()
                .iter()
                .any(|&pixel| pixel != clear.rgb32())
        );
        assert_eq!(
            actual.pixels(),
            expected.pixels(),
            "width {width}, scale {scale}"
        );
    }
    Ok(())
}

#[test]
fn inherited_compositing_reaches_images_masks_and_paths_in_real_pixels()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_base::scene::{BlendMode, Fill, LayerSpec, PathPrim, Primitive, Quad};
    let bounds = Rect::from_xywh(0.0, 0.0, 8.0, 8.0).ok_or("bounds")?;
    let clip = Rect::from_xywh(1.0, 1.0, 6.0, 6.0).ok_or("clip")?;
    let color = Color::rgb(200, 100, 50);
    let clear = Color::rgb(80, 130, 210);
    let tint = Rgba::new(color, 128);
    let rgba = Bitmap::new(
        PhysicalSize::new(1, 1),
        BitmapFormat::Rgba8Srgb,
        vec![200, 100, 50, 128],
    )?;
    let mask = Bitmap::new(PhysicalSize::new(1, 1), BitmapFormat::Mask8, vec![128])?;
    let path =
        PathPrim::new(vec![[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]], tint).ok_or("path")?;
    let variants = [
        Primitive::Image(ImageQuad::new(rgba, bounds)),
        Primitive::Image(ImageQuad::new(mask, bounds).tinted(color.into())),
        Primitive::Path(path),
    ];
    for mode in [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Hue,
    ] {
        for opacity in [0.0, 0.25, 1.0] {
            let spec = LayerSpec::new().with_opacity(opacity).with_blend(mode);
            let mut expected_scene = Scene::default();
            expected_scene.insert(
                None,
                Node::default()
                    .with_draw(Some(Quad::new(bounds, Fill::Solid(tint)).into()))
                    .with_clip(Some(clip))
                    .with_layer_spec(Some(spec)),
            )?;
            let mut expected = Framebuffer::default();
            expected.draw(
                PhysicalSize::new(8, 8),
                clear,
                1.0,
                &expected_scene.paint_items(),
            )?;
            for primitive in &variants {
                let mut scene = Scene::default();
                let parent = scene.insert(None, Node::default().with_layer_spec(Some(spec)))?;
                scene.insert(
                    Some(parent),
                    Node::default()
                        .with_draw(Some(primitive.clone()))
                        .with_clip(Some(clip)),
                )?;
                let mut actual = Framebuffer::default();
                actual.draw(PhysicalSize::new(8, 8), clear, 1.0, &scene.paint_items())?;
                assert_eq!(
                    actual.pixels(),
                    expected.pixels(),
                    "mode={mode:?}, opacity={opacity}, primitive={primitive:?}"
                );
                assert_eq!(actual.pixels()[0], clear.rgb32());
                if opacity > 0.0 {
                    assert_ne!(actual.pixels()[4 * 8 + 4], clear.rgb32());
                }
            }
        }
    }
    Ok(())
}
