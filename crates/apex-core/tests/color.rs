//! sRGB conversion checks.

use apex_core::{Color, Rgba};

#[test]
fn color_uses_linear_light_for_gpu_surfaces() {
    let color = Color::rgb(255, 128, 0);
    assert_eq!(*color.red(), 255);
    assert_eq!(*color.green(), 128);
    assert_eq!(*color.blue(), 0);
    assert_eq!(color.rgb32(), 0x00ff_8000);
    let [red, green, blue] = color.linear_rgb();
    assert_eq!(red, 1.0);
    assert!((green - 0.21586).abs() < 0.00001);
    assert_eq!(blue, 0.0);
}

#[test]
fn alpha_is_premultiplied_after_linearization() {
    let color = Color::rgb(255, 128, 10);
    let alpha = 128.0 / 255.0;
    let [r, g, b, a] = Rgba::new(color, 128).linear_premultiplied();
    assert_eq!(r, alpha);
    assert_eq!(a, alpha);
    assert!((g - 0.21586 * alpha).abs() < 0.00001);
    assert!((b - (10.0 / (255.0 * 12.92)) * alpha).abs() < 0.00001);
    assert_eq!(Rgba::new(color, 0).linear_premultiplied(), [0.0; 4]);
    assert_eq!(Rgba::from(color).linear_premultiplied()[3], 1.0);
}
