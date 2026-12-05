//! Independent reference values at both sRGB transfer-function branches.

use apex_core::{Color, Rgba};

#[test]
fn all_encoded_channels_follow_srgb_transfer_and_alpha() {
    for channel in 0..=255_u8 {
        let color = Color::rgb(channel, 255 - channel, channel);
        assert_eq!(
            color.rgb32(),
            (u32::from(channel) << 16) | (u32::from(255 - channel) << 8) | u32::from(channel)
        );
        let value = f64::from(channel) / 255.0;
        let expected = if channel <= 10 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        };
        assert!((color.linear_rgb()[0] - expected).abs() < 1e-12);
        assert_eq!(Rgba::new(color, 0).linear_premultiplied(), [0.0; 4]);
        assert_eq!(Rgba::from(color).linear_premultiplied()[3], 1.0);
        assert!(
            (Rgba::new(color, 128).linear_premultiplied()[0] - expected as f32 * (128.0 / 255.0))
                .abs()
                < 1e-7
        );
    }
}
