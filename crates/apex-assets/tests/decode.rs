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

#[test]
fn decodes_animated_gif_frames_and_async_off_thread_loader()
-> Result<(), Box<dyn std::error::Error>> {
    use std::time::Duration;

    use apex_assets::{AsyncImageDecoder, decode_animated};
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame, RgbaImage};

    // 构造真实的两帧 GIF 字节流（红帧 50ms + 蓝帧 100ms）。
    let mut encoded = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut encoded);
        encoder.set_repeat(Repeat::Infinite)?;
        let f1 = Frame::from_parts(
            RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255])),
            0,
            0,
            Delay::from_numer_denom_ms(50, 1),
        );
        let f2 = Frame::from_parts(
            RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 255, 255])),
            0,
            0,
            Delay::from_numer_denom_ms(100, 1),
        );
        encoder.encode_frames([f1, f2])?;
    }

    let animated = decode_animated(&encoded)?;
    assert!(animated.is_animated());
    assert_eq!(animated.frame_count(), 2);
    assert_eq!(animated.total_duration(), Duration::from_millis(150));

    let first = animated
        .frame_at(Duration::from_millis(20))
        .ok_or("frame 0")?;
    let second = animated
        .frame_at(Duration::from_millis(80))
        .ok_or("frame 1")?;
    let wrapped = animated
        .frame_at(Duration::from_millis(170))
        .ok_or("looped frame 0")?;
    assert_eq!(&first.bitmap().bytes()[..4], &[255, 0, 0, 255]);
    assert_eq!(&second.bitmap().bytes()[..4], &[0, 0, 255, 255]);
    assert_eq!(&wrapped.bitmap().bytes()[..4], &[255, 0, 0, 255]);

    // 验证后台异步解码及取消语义。
    let decoder = AsyncImageDecoder::new(4)?;
    let (id, _ticket) = decoder.submit(encoded)?;
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    let mut received = None;
    while std::time::Instant::now() < deadline {
        for item in decoder.poll_ready() {
            if item.id() == id {
                received = Some(item);
                break;
            }
        }
        if received.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let decoded = received.ok_or("async decode timed out")?.into_result()?;
    assert_eq!(decoded.frame_count(), 2);
    Ok(())
}
