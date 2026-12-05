//! Software bitmap golden pixels cover tint, clipping and transparent atlas samples.

use apex_core::{Color, PhysicalSize, Rect};
use apex_scene::{Bitmap, BitmapError, BitmapFormat, ImageQuad, Node, Scene};
use apex_software::Framebuffer;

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
