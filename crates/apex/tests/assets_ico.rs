//! Frozen PNG/DIB ICO inputs independently generated with documented pixels.

use std::time::Duration;

use apex::assets::{DecodeError, decode_animated, decode_bitmap};
use apex::core::{Color, PhysicalSize, Rect};
use apex::scene::{BitmapFormat, ImageQuad, Node, Scene};
use apex::software::Framebuffer;

const PNG_ICO: &[u8] = include_bytes!("fixtures/swatch-png.ico");
const DIB_ICO: &[u8] = include_bytes!("fixtures/swatch-dib.ico");
const EXPECTED_RGBA: &[u8] = &[
    255, 0, 0, 128, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 0,
];

#[test]
fn png_and_dib_ico_preserve_rgba_static_frame_and_software_paint_contracts()
-> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(2, 2);
    for encoded in [PNG_ICO, DIB_ICO] {
        let bitmap = decode_bitmap(encoded)?;
        assert_eq!(bitmap.size(), size);
        assert_eq!(bitmap.format(), BitmapFormat::Rgba8Srgb);
        assert_eq!(bitmap.bytes(), EXPECTED_RGBA);

        let still = decode_animated(encoded)?;
        assert!(!still.is_animated());
        assert_eq!(still.frame_count(), 1);
        assert_eq!(still.loop_count(), Some(1));
        assert_eq!(still.total_duration(), Duration::ZERO);
        assert_eq!(still.frames()[0].delay(), Duration::ZERO);
        let poster = still.frames()[0].bitmap();
        assert_eq!(poster.size(), bitmap.size());
        assert_eq!(poster.format(), bitmap.format());
        assert_eq!(poster.bytes(), bitmap.bytes());
        assert_eq!(
            still.frame_at(Duration::from_secs(60)),
            Some(&still.frames()[0])
        );

        let bounds = Rect::from_xywh(0.0, 0.0, 2.0, 2.0).ok_or("image bounds")?;
        let mut scene = Scene::default();
        scene.insert(
            None,
            Node::default().with_draw(Some(ImageQuad::new(bitmap, bounds).into())),
        )?;
        let mut framebuffer = Framebuffer::default();
        framebuffer.draw(size, Color::default(), 1.0, &scene.paint_items())?;
        assert_eq!(framebuffer.pixels()[1], 0x0000_ff00);
        assert_eq!(framebuffer.pixels()[2], 0x0000_00ff);
        assert_eq!(framebuffer.pixels()[3], 0);
        assert_ne!(framebuffer.pixels()[0], 0);
        assert_ne!(framebuffer.pixels()[0], 0x00ff_0000);
    }
    Ok(())
}

#[test]
fn corrupt_ico_is_rejected_by_both_static_entry_points() {
    let mut mismatched = PNG_ICO.to_vec();
    mismatched[6] = 1; // Directory width differs from the embedded PNG width (2).
    for encoded in [&PNG_ICO[..30], &DIB_ICO[..62], mismatched.as_slice()] {
        assert!(matches!(
            decode_bitmap(encoded),
            Err(DecodeError::Decode(_))
        ));
        assert!(matches!(
            decode_animated(encoded),
            Err(DecodeError::Decode(_))
        ));
    }
}

#[test]
fn ico_embedded_axis_limit_is_checked_in_both_static_entry_points() {
    // The embedded PNG deliberately declares 4097 x 1; it must fail before pixel decoding.
    let encoded = include_bytes!("fixtures/oversized-png.ico");
    assert!(matches!(
        decode_bitmap(encoded),
        Err(DecodeError::Decode(image::ImageError::Limits(_)))
    ));
    assert!(matches!(
        decode_animated(encoded),
        Err(DecodeError::Decode(image::ImageError::Limits(_)))
    ));
}
