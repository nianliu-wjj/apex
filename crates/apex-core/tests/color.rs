//! sRGB conversion checks.

use apex_core::Color;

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
