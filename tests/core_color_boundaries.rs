//! Independent reference values at both sRGB transfer-function branches.

extern crate apex as apex_base;
use apex_base::core::{Color, Rgba};

#[test]
fn all_encoded_channels_follow_srgb_transfer_and_alpha() {
    for channel in 0..=255_u8 {
        let color = Color::rgb(channel, 255 - channel, channel);
        assert_eq!(
            color.rgb32(),
            (u32::from(channel) << 16) | (u32::from(255 - channel) << 8) | u32::from(channel)
        );
        let expected = [channel, 255 - channel, channel].map(|byte| {
            let value = f64::from(byte) / 255.0;
            if byte <= 10 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        });
        assert_eq!(
            color.linear_rgb().map(f64::to_bits),
            expected.map(f64::to_bits)
        );
        for opacity in 0..=255_u8 {
            let a = f32::from(opacity) / 255.0;
            let [r, g, b] = expected.map(|value| value as f32 * a);
            assert_eq!(
                Rgba::new(color, opacity)
                    .linear_premultiplied()
                    .map(f32::to_bits),
                [r, g, b, a].map(f32::to_bits),
            );
        }
    }
}
