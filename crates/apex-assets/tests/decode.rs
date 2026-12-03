//! Static resource fixtures are deliberately tiny, flat-color images with known pixels.

use apex_assets::{DecodeError, decode_bitmap};
use apex_core::{Color, PhysicalSize, Rect};
use apex_scene::{BitmapFormat, ImageQuad, Node, Scene};
use apex_software::Framebuffer;

#[test]
fn decodes_png_jpeg_webp_and_gif_into_paintable_pixels() -> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize {
        width: 2,
        height: 1,
    };
    let png = decode_bitmap(include_bytes!("fixtures/swatch.png"))?;
    let webp = decode_bitmap(include_bytes!("fixtures/swatch.webp"))?;
    let gif = decode_bitmap(include_bytes!("fixtures/swatch.gif"))?;
    let jpeg = decode_bitmap(include_bytes!("fixtures/swatch.jpg"))?;
    for bitmap in [&png, &jpeg, &webp, &gif] {
        assert_eq!(bitmap.size(), size);
        assert_eq!(bitmap.format(), BitmapFormat::Rgba8Srgb);
    }
    assert_eq!(png.bytes(), &[180, 60, 120, 128, 180, 60, 120, 255]);
    assert_eq!(webp.bytes(), png.bytes());
    assert_eq!(gif.bytes(), &[180, 60, 120, 255, 180, 60, 120, 255]);
    assert!(
        jpeg.bytes()
            .iter()
            .zip(gif.bytes())
            .all(|(a, b)| a.abs_diff(*b) <= 2)
    );
    let bounds = Rect::from_xywh(0.0, 0.0, 2.0, 1.0).ok_or("image bounds")?;
    let mut scene = Scene::default();
    scene.insert(
        None,
        Node {
            draw: Some(ImageQuad::new(png, bounds).into()),
            ..Node::default()
        },
    )?;
    let mut framebuffer = Framebuffer::default();
    framebuffer.draw(size, Color::default(), 1.0, &scene.paint_items())?;
    assert_eq!(framebuffer.pixels()[1], 0x00b43c78);
    assert_ne!(framebuffer.pixels()[0], framebuffer.pixels()[1]);
    Ok(())
}

#[test]
fn rejects_unknown_corrupt_and_oversized_images() {
    assert!(matches!(
        decode_bitmap(b"not an image"),
        Err(DecodeError::Format)
    ));
    assert!(matches!(
        decode_bitmap(b"GIF89a"),
        Err(DecodeError::Decode(_))
    ));
    assert!(matches!(
        decode_bitmap(include_bytes!("fixtures/oversized.gif")),
        Err(DecodeError::Decode(image::ImageError::Limits(_)))
    ));
}
