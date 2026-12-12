//! Observable Q24.8 numeric and existing geometry integration boundaries.

use apex_core::{Fixed, Point, Rect};

#[test]
fn bits_and_integer_conversions_preserve_the_declared_representation() {
    for bits in [i32::MIN, -257, -256, -1, 0, 1, 255, 256, i32::MAX] {
        assert_eq!(Fixed::from_bits(bits).to_bits(), bits);
    }
    assert_eq!(Fixed::from_int(42).to_bits(), 10_752);
    assert_eq!(Fixed::from_int(i32::MAX).to_bits(), -256);
    assert_eq!(Fixed::from_int(i32::MIN).to_bits(), 0);
    assert_eq!(Fixed::from(u32::MAX).to_bits(), -256);
    assert_eq!(Fixed::from(u16::MAX).to_int(), 65_535);
    assert_eq!(Fixed::ZERO, Fixed::default());
    assert_eq!(Fixed::ONE.to_bits(), 256);
    assert_eq!(Fixed::PI.to_bits(), 804);
}

#[test]
fn checked_ratios_reject_errors_and_truncate_toward_zero() {
    for (n, d, expected) in [(1, 3, 85), (-1, 3, -85), (1, -3, -85), (-1, -3, 85)] {
        assert_eq!(Fixed::checked_ratio(n, d), Some(Fixed::from_bits(expected)));
        assert_eq!(Fixed::from_ratio(n, d).to_bits(), expected);
    }
    assert_eq!(Fixed::checked_ratio(1, 0), None);
    assert_eq!(Fixed::checked_ratio(i32::MAX, 1), None);
    assert_eq!(Fixed::checked_ratio(i32::MIN, -1), None);
    assert_eq!(Fixed::checked_ratio(i32::MIN, 256), Some(Fixed::MIN));
    assert_eq!(Fixed::checked_ratio(i32::MAX, 256), Some(Fixed::MAX));
    assert!(std::panic::catch_unwind(|| Fixed::from_ratio(1, 0)).is_err());
    assert!(std::panic::catch_unwind(|| Fixed::from_ratio(i32::MAX, 1)).is_err());
}

#[test]
fn negative_floor_truncation_fraction_and_half_rounding_are_distinct() {
    for (bits, floor, trunc, round, ceil, fraction) in [
        (-385, -2, -1, -2, -1, 127),
        (-384, -2, -1, -1, -1, 128),
        (-129, -1, 0, -1, 0, 127),
        (-128, -1, 0, 0, 0, 128),
        (-1, -1, 0, 0, 0, 255),
        (0, 0, 0, 0, 0, 0),
        (127, 0, 0, 0, 1, 127),
        (128, 0, 0, 1, 1, 128),
        (255, 0, 0, 1, 1, 255),
    ] {
        let value = Fixed::from_bits(bits);
        assert_eq!(value.to_int(), floor);
        assert_eq!(value.floor().to_int(), floor);
        assert_eq!(value.trunc_to_int(), trunc);
        assert_eq!(value.round().to_int(), round);
        assert_eq!(value.ceil().to_int(), ceil);
        assert_eq!(value.fract().to_bits(), fraction);
        assert_eq!(value.is_integer(), fraction == 0);
        assert_eq!(value.is_zero(), bits == 0);
        assert_eq!(value.is_negative(), bits < 0);
        assert_eq!(value.is_positive(), bits > 0);
        assert_eq!(value.abs().to_bits(), bits.abs());
    }
}

#[test]
fn floating_inputs_keep_cast_semantics() {
    for (input, bits) in [
        (1.5, 384), (-1.5, -384), (1.0 / 512.0, 0),
        (-1.0 / 512.0, 0), (f32::NAN, 0),
        (f32::INFINITY, i32::MAX), (f32::NEG_INFINITY, i32::MIN),
        (f32::MAX, i32::MAX), (-f32::MAX, i32::MIN),
    ] {
        assert_eq!(Fixed::from_f32(input).to_bits(), bits);
    }
    assert_eq!(Fixed::from_f32(1.5).to_f32(), 1.5);
    assert_eq!(Fixed::MAX.to_f32(), 8_388_608.0);
}

#[test]
fn wide_rescaling_and_narrowing_are_observable() {
    let negative_lsb = Fixed::from_bits(-1);
    assert_eq!((negative_lsb * Fixed::HALF).to_bits(), -1);
    assert_eq!((negative_lsb / Fixed::HALF).to_bits(), -2);
    let large = Fixed::from_int(40_000);
    assert_eq!((large * Fixed::ONE).to_bits(), 10_240_000);
    assert_eq!((large / Fixed::ONE).to_bits(), 10_240_000);
    assert_eq!((Fixed::MIN / Fixed::from_bits(-1)).to_bits(), 0);
    assert_eq!((Fixed::MAX * Fixed::MAX).to_bits(), -16_777_216);
    assert!(std::panic::catch_unwind(|| Fixed::ONE / Fixed::ZERO).is_err());
    assert!(std::panic::catch_unwind(|| Fixed::ONE / 0_i32).is_err());
    assert!(std::panic::catch_unwind(|| Fixed::MIN / -1_i32).is_err());
    let mut sum = Fixed::from_int(2);
    sum += Fixed::HALF;
    sum -= Fixed::ONE;
    assert_eq!(sum.to_bits(), 384);
    assert_eq!((-sum).to_bits(), -384);
    assert_eq!((sum * 2_i32).to_bits(), 768);
    assert_eq!((sum / 2_i32).to_bits(), 192);
}

#[test]
fn integer_comparisons_do_not_wrap_the_integer_operand() {
    assert!(Fixed::MAX < i32::MAX);
    assert!(i32::MAX > Fixed::MAX);
    assert!(Fixed::MIN > i32::MIN);
    assert!(i32::MIN < Fixed::MIN);
    assert!(Fixed::ONE == 1);
    assert!(1 == Fixed::ONE);
    assert!(Fixed::HALF != 0);
}

#[test]
#[cfg(debug_assertions)]
fn checked_builds_preserve_integer_overflow_failures() {
    let operations: [fn() -> Fixed; 7] = [
        || Fixed::MAX + Fixed::from_bits(1),
        || Fixed::MIN - Fixed::from_bits(1),
        || -Fixed::MIN,
        || Fixed::MIN.abs(),
        || Fixed::MAX * 2_i32,
        || Fixed::MAX.round(),
        || Fixed::MAX.ceil(),
    ];
    for operation in operations {
        assert!(std::panic::catch_unwind(operation).is_err());
    }
    assert!(std::panic::catch_unwind(|| Fixed::MIN.trunc_to_int()).is_err());
}

#[test]
#[cfg(not(debug_assertions))]
fn unchecked_builds_preserve_integer_wrap_results() {
    assert_eq!(Fixed::MAX + Fixed::from_bits(1), Fixed::MIN);
    assert_eq!(Fixed::MIN - Fixed::from_bits(1), Fixed::MAX);
    assert_eq!(-Fixed::MIN, Fixed::MIN);
    assert_eq!(Fixed::MIN.abs(), Fixed::MIN);
    assert_eq!((Fixed::MAX * 2_i32).to_bits(), -2);
    assert_eq!(Fixed::MAX.round(), Fixed::MIN);
    assert_eq!(Fixed::MAX.ceil(), Fixed::MIN);
    assert_eq!(Fixed::MIN.trunc_to_int(), 8_388_608);
}

#[test]
fn debug_output_preserves_the_upstream_prefix_and_float_precision() {
    assert_eq!(format!("{:?}", Fixed::ZERO), "Fixed(0)");
    assert_eq!(format!("{:?}", Fixed::from_bits(-1)), "Fixed(-0.00390625)");
    assert_eq!(format!("{:?}", Fixed::MAX), "Fixed(8388608)");
}

#[test]
fn fixed_coordinates_use_existing_half_open_hit_geometry() -> Result<(), &'static str> {
    let bounds = Rect::from_xywh(-1.0, -1.0, 2.0, 2.0).ok_or("bounds")?;
    let y = Fixed::from_ratio(1, 3);
    assert!(bounds.contains(Point::from_fixed(Fixed::from_bits(255), y)));
    assert!(!bounds.contains(Point::from_fixed(Fixed::ONE, y)));
    assert!(bounds.contains(Point::from_fixed(-Fixed::ONE, y)));
    let edge = Point::from_fixed(Fixed::MAX, Fixed::MIN);
    assert_eq!(*edge.x(), 8_388_607.996_093_75);
    assert_eq!(*edge.y(), -8_388_608.0);
    Ok(())
}
