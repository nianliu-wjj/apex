//! sRGB conversion checks.

extern crate apex as apex_base;
use apex_base::core::{Color, OklabColor, Rgba};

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

#[test]
fn oklab_roundtrip_and_perceptual_lerp_preserve_endpoints() {
    let dark = Color::rgb(18, 22, 32);
    let accent = Color::rgb(0, 95, 184);
    let lab_dark = OklabColor::from_color(dark);
    let lab_accent = OklabColor::from_color(accent);
    assert_eq!(lab_dark.to_color(), dark);
    assert_eq!(lab_accent.to_color(), accent);
    assert_eq!(lab_dark.lerp(lab_accent, 0.0).to_color(), dark);
    assert_eq!(lab_dark.lerp(lab_accent, 1.0).to_color(), accent);
    let mid = lab_dark.lerp(lab_accent, 0.5).to_color();
    assert_ne!(mid, dark);
    assert_ne!(mid, accent);
}

#[test]
fn contrast_ratio_lift_and_seed_palette_satisfy_wcag_targets() {
    let white = Color::rgb(255, 255, 255);
    let black = Color::rgb(0, 0, 0);
    assert!((white.contrast_ratio(black) - 21.0).abs() < 0.05);
    assert!(white.meets_wcag_aa(black));

    let bg = Color::rgb(24, 28, 36);
    let low_fg = Color::rgb(60, 68, 82);
    assert!(!low_fg.meets_wcag_aa(bg));
    let lifted = low_fg.lift_contrast(bg, 4.5);
    assert!(lifted.contrast_ratio(bg) >= 4.5);

    let light_bg = Color::rgb(245, 247, 250);
    let low_light_fg = Color::rgb(190, 195, 205);
    let lifted_light = low_light_fg.lift_contrast(light_bg, 4.5);
    assert!(lifted_light.contrast_ratio(light_bg) >= 4.5);

    let seed = Color::rgb(24, 144, 255);
    let palette = seed.derive_interactive_palette(false);
    assert_eq!(*palette.base(), seed);
    assert_ne!(*palette.hover(), *palette.base());
    assert_ne!(*palette.pressed(), *palette.base());
    assert_ne!(*palette.subtle(), *palette.base());
    assert!(palette.on_accent().contrast_ratio(*palette.base()) >= 4.5);
}
