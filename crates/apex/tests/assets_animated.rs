//! Decode-time animation limits and zero-delay fallback.

use apex::assets::{DecodeError, decode_animated};
use image::codecs::gif::GifEncoder;
use image::{Delay, Frame, RgbaImage};
use std::time::Duration;

#[test]
fn static_webp_and_zero_delay_gif_preserve_frame_contract() -> Result<(), Box<dyn std::error::Error>>
{
    let still = decode_animated(include_bytes!("fixtures/swatch.webp"))?;
    assert!(!still.is_animated());
    assert_eq!(still.frame_count(), 1);
    assert_eq!(still.loop_count(), Some(1));
    assert_eq!(still.frames()[0].delay(), Duration::ZERO);
    let mut encoded = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut encoded);
        encoder.encode_frame(Frame::from_parts(
            RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255])),
            0,
            0,
            Delay::from_numer_denom_ms(0, 1),
        ))?;
    }
    let animation = decode_animated(&encoded)?;
    assert_eq!(animation.total_duration(), Duration::from_millis(100));
    assert_eq!(animation.frames()[0].delay(), Duration::from_millis(100));
    assert_eq!(animation.loop_count(), Some(1));
    Ok(())
}

#[test]
fn excessive_frame_count_and_corrupt_animation_are_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let mut encoded = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut encoded);
        encoder.encode_frames(
            (0..257).map(|_| Frame::new(RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255])))),
        )?;
    }
    assert!(matches!(
        decode_animated(&encoded),
        Err(DecodeError::AnimationBudget)
    ));
    assert!(matches!(
        decode_animated(include_bytes!("fixtures/oversized.gif")),
        Err(DecodeError::Decode(image::ImageError::Limits(_)))
    ));
    assert!(matches!(
        decode_animated(b"GIF89a"),
        Err(DecodeError::Decode(_))
    ));
    assert!(matches!(
        decode_animated(b"not an image"),
        Err(DecodeError::Format)
    ));
    Ok(())
}
