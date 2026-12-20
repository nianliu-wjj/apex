//! MirUI Q24.8 `Fixed` 与 Q48.16 `Fixed64` 高级数学及格式化回归测试。

extern crate apex as apex_base;
use apex_base::core::{Fixed, Fixed64};

#[test]
fn fixed_display_formats_integers_fractions_and_extremes() {
    assert_eq!(Fixed::ZERO.to_string(), "0");
    assert_eq!(Fixed::ONE.to_string(), "1");
    assert_eq!(Fixed::HALF.to_string(), "0.5");
    assert_eq!(Fixed::from_ratio(-3, 4).to_string(), "-0.75");
    assert_eq!(Fixed::from_ratio(1, 8).to_string(), "0.125");
    assert_eq!(Fixed::MIN.to_string(), "-8388608");
    assert_eq!(Fixed64::ZERO.to_string(), "0");
    assert_eq!(Fixed64::from_ratio(-5, 4).to_string(), "-1.25");
    assert_eq!(Fixed64::MIN.to_string(), "-140737488355328");
}

#[test]
fn fixed_sqrt_and_rsqrt_cover_boundaries_and_accuracy() {
    assert_eq!(Fixed::ZERO.sqrt(), Fixed::ZERO);
    assert_eq!(Fixed::from_int(-9).sqrt(), Fixed::ZERO);
    assert_eq!(Fixed::from_int(1).sqrt(), Fixed::ONE);
    assert_eq!(Fixed::from_int(4).sqrt(), Fixed::from_int(2));
    assert_eq!(Fixed::from_int(9).sqrt(), Fixed::from_int(3));
    assert_eq!(Fixed::from_int(100).sqrt(), Fixed::from_int(10));
    let root2 = Fixed::from_int(2).sqrt().to_f32();
    assert!((root2 - core::f32::consts::SQRT_2).abs() < 0.01);

    assert_eq!(Fixed::ZERO.rsqrt(), Fixed::ZERO);
    assert_eq!(Fixed::from_int(-4).rsqrt(), Fixed::ZERO);
    assert_eq!(Fixed::from_int(4).rsqrt(), Fixed::HALF);
    assert_eq!(Fixed::ONE.rsqrt(), Fixed::ONE);
}

#[test]
fn fixed_and_fixed64_trig_and_atan2_match_reference() {
    let angles = [
        -core::f64::consts::PI,
        -core::f64::consts::FRAC_PI_2,
        -0.5,
        0.0,
        0.5,
        core::f64::consts::FRAC_PI_4,
        core::f64::consts::FRAC_PI_2,
        core::f64::consts::PI,
        5.0,
    ];
    for rad in angles {
        let f32_fix = Fixed::from_bits((rad * 256.0).round() as i32);
        assert!(
            (f64::from(f32_fix.sin().to_f32()) - rad.sin()).abs() < 0.02,
            "Fixed::sin({rad})"
        );
        assert!(
            (f64::from(f32_fix.cos().to_f32()) - rad.cos()).abs() < 0.02,
            "Fixed::cos({rad})"
        );

        let f64_fix = Fixed64::from_bits((rad * 65_536.0).round() as i64);
        let sin_val = f64_fix.sin().to_bits() as f64 / 65_536.0;
        let cos_val = f64_fix.cos().to_bits() as f64 / 65_536.0;
        assert!(
            (sin_val - rad.sin()).abs() < 0.001,
            "Fixed64::sin({rad}) got {sin_val}"
        );
        assert!(
            (cos_val - rad.cos()).abs() < 0.001,
            "Fixed64::cos({rad}) got {cos_val}"
        );
    }

    for (y, x) in [
        (1.0_f64, 1.0_f64),
        (1.0, -1.0),
        (-1.0, 1.0),
        (-1.0, -1.0),
        (0.0, 1.0),
        (1.0, 0.0),
        (0.0, -1.0),
        (-1.0, 0.0),
        (3.0, 4.0),
    ] {
        let expected = y.atan2(x);
        let fy = Fixed64::from_bits((y * 65_536.0).round() as i64);
        let fx = Fixed64::from_bits((x * 65_536.0).round() as i64);
        let actual = fy.atan2(fx).to_bits() as f64 / 65_536.0;
        assert!(
            (actual - expected).abs() < 0.002,
            "atan2({y}, {x}): got {actual}, expected {expected}"
        );
    }
    assert_eq!(Fixed64::ZERO.atan2(Fixed64::ZERO), Fixed64::ZERO);
}

#[test]
fn lerp_clamp_abs_and_widening_narrowing_roundtrip() {
    assert_eq!(Fixed::MIN.saturating_abs(), Fixed::MAX);
    assert_eq!(Fixed64::MIN.saturating_abs(), Fixed64::MAX);
    assert_eq!(
        Fixed::from_int(10).clamp_range(Fixed::ZERO, Fixed::from_int(5)),
        Fixed::from_int(5)
    );
    assert_eq!(
        Fixed::from_int(0).lerp(Fixed::from_int(10), Fixed::HALF),
        Fixed::from_int(5)
    );
    assert_eq!(
        Fixed64::from_int(-100).lerp(Fixed64::from_int(100), Fixed64::from_ratio(1, 4)),
        Fixed64::from_int(-50)
    );
    let sample = Fixed::from_ratio(-123, 8);
    assert_eq!(Fixed::from_fixed64_saturating(sample.to_fixed64()), sample);
    assert_eq!(Fixed::from_fixed64_saturating(Fixed64::MAX), Fixed::MAX);
    assert_eq!(Fixed::from_fixed64_saturating(Fixed64::MIN), Fixed::MIN);
}
