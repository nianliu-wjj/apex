//! Independent boundary expectations for MirUI v0.61.1 Q48.16 semantics.

use apex_core::{Fixed, Fixed64};
use std::panic::catch_unwind;

#[test]
fn representation_and_integer_shifts() {
    for bits in [i64::MIN, -65_537, -1, 0, 1, 65_537, i64::MAX] {
        assert_eq!(Fixed64::from_bits(bits).to_bits(), bits);
    }
    assert_eq!(Fixed64::ZERO, Fixed64::default());
    assert_eq!(Fixed64::ONE.to_bits(), 65_536);
    assert_eq!(core::mem::size_of::<Fixed64>(), 8);
    assert_eq!(core::mem::align_of::<Fixed64>(), core::mem::align_of::<i64>());
    assert_eq!(Fixed64::from_int(42).to_bits(), 2_752_512);
    assert_eq!(Fixed64::from_int(i64::MAX).to_bits(), -65_536);
    assert_eq!(Fixed64::from_int(i64::MIN).to_bits(), 0);
    assert_eq!(Fixed64::from_int(1_i64 << 48).to_bits(), 0);
    assert_eq!(Fixed64::from_int(1_i64 << 47).to_bits(), i64::MIN);
    assert_eq!(Fixed64::from_bits(-1).to_int(), -1);
    assert_eq!(Fixed64::from_bits(-65_537).to_int(), -2);
}

#[test]
fn ratios_truncate_and_check_the_final_range() {
    for (numerator, denominator, expected) in [
        (1, 3, 21_845),
        (-1, 3, -21_845),
        (1, -3, -21_845),
        (-1, -3, 21_845),
        (i64::MAX, 65_536, i64::MAX),
        (i64::MIN, 65_536, i64::MIN),
    ] {
        assert_eq!(
            Fixed64::from_ratio(numerator, denominator).to_bits(),
            expected
        );
    }
    for (numerator, denominator) in [(1, 0), (i64::MAX, 1), (i64::MIN, -1)] {
        assert!(catch_unwind(|| Fixed64::from_ratio(numerator, denominator)).is_err());
    }
}

#[test]
fn fixed_lift_roundtrips_and_narrowing_floors_before_saturation() {
    for bits in [i32::MIN, -257, -1, 0, 1, 257, i32::MAX] {
        let value = Fixed::from_bits(bits);
        assert_eq!(Fixed64::from_fixed(value).to_fixed(), value);
        assert_eq!(Fixed::from(Fixed64::from(value)), value);
    }
    assert_eq!(Fixed64::from_fixed(Fixed::MAX).to_bits(), 549_755_813_632);
    assert_eq!(Fixed64::from_fixed(Fixed::MIN).to_bits(), -549_755_813_888);
    for (bits, expected) in [
        (255, 0),
        (-1, -1),
        (-255, -1),
        (-256, -1),
        (-257, -2),
        (549_755_813_887, i32::MAX),
        (549_755_813_888, i32::MAX),
        (-549_755_813_889, i32::MIN),
        (i64::MAX, i32::MAX),
        (i64::MIN, i32::MIN),
    ] {
        assert_eq!(Fixed64::from_bits(bits).to_fixed().to_bits(), expected);
    }
}

#[test]
fn ordinary_arithmetic_rescales_with_signed_rounding() {
    let half = Fixed64::from_ratio(1, 2);
    let negative_lsb = Fixed64::from_bits(-1);
    assert_eq!((negative_lsb * half).to_bits(), -1);
    assert_eq!(negative_lsb.mul_wide(half).to_bits(), -1);
    assert_eq!((negative_lsb / half).to_bits(), -2);
    assert_eq!(negative_lsb.div_wide(half).to_bits(), -2);
    assert_eq!((Fixed64::from_bits(-3) / 2_i64).to_bits(), -1);
    assert_eq!((half * 3_i64).to_bits(), 98_304);
    assert_eq!(
        (Fixed64::from_bits(1_i64 << 31) * Fixed64::from_bits(1_i64 << 31)).to_bits(),
        70_368_744_177_664
    );
    let mut value = half;
    value += Fixed64::ONE;
    assert_eq!(value.to_bits(), 98_304);
    value -= Fixed64::from_int(2);
    assert_eq!(value.to_bits(), -32_768);
    assert_eq!((-value).to_bits(), 32_768);
    assert_eq!(value.abs().to_bits(), 32_768);
    assert!(value.is_negative());
    assert!((-value).is_positive());
    assert!(Fixed64::ZERO.is_zero());
    assert!(!Fixed64::ZERO.is_positive());
    assert!(!Fixed64::ZERO.is_negative());
}

#[test]
fn ordinary_division_discards_shifted_high_bits_in_every_profile() {
    for (bits, expected) in [
        (140_737_488_355_327, 140_737_488_355_327),
        (140_737_488_355_328, -140_737_488_355_328),
        (281_474_976_710_656, 0),
        (i64::MAX, -1),
        (i64::MIN, 0),
    ] {
        assert_eq!(
            (Fixed64::from_bits(bits) / Fixed64::ONE).to_bits(),
            expected
        );
        assert_eq!(
            Fixed64::from_bits(bits).div_wide(Fixed64::ONE).to_bits(),
            bits
        );
    }
}

#[test]
fn wide_intermediates_retain_the_low_word_instead_of_saturating() {
    let large = Fixed64::from_bits(4_294_967_296);
    assert_eq!(large.mul_wide(large).to_bits(), 281_474_976_710_656);
    assert_eq!(
        Fixed64::from_bits(i64::MAX)
            .mul_wide(Fixed64::from_bits(i64::MAX))
            .to_bits(),
        -281_474_976_710_656
    );
    assert_eq!(
        Fixed64::from_bits(i64::MIN)
            .mul_wide(Fixed64::from_bits(i64::MIN))
            .to_bits(),
        0
    );
    assert_eq!(
        Fixed64::from_bits(i64::MIN)
            .div_wide(Fixed64::from_bits(-1))
            .to_bits(),
        0
    );
    assert_eq!(
        Fixed64::from_bits(140_737_488_355_328)
            .div_wide(Fixed64::from_bits(-1))
            .to_bits(),
        i64::MIN
    );
}

#[test]
fn division_errors_panic_in_every_profile() {
    assert!(catch_unwind(|| Fixed64::ONE / Fixed64::ZERO).is_err());
    assert!(catch_unwind(|| Fixed64::ONE.div_wide(Fixed64::ZERO)).is_err());
    assert!(catch_unwind(|| Fixed64::ONE / 0_i64).is_err());
    assert!(catch_unwind(|| Fixed64::from_bits(i64::MIN) / -1_i64).is_err());
    assert!(
        catch_unwind(|| Fixed64::from_bits(140_737_488_355_328) / Fixed64::from_bits(-1))
            .is_err()
    );
}

#[test]
fn ordinary_overflow_matches_default_debug_and_release_profiles() {
    let operations: [fn() -> Fixed64; 8] = [
        || Fixed64::from_bits(i64::MAX) + Fixed64::from_bits(1),
        || Fixed64::from_bits(i64::MIN) - Fixed64::from_bits(1),
        || -Fixed64::from_bits(i64::MIN),
        || Fixed64::from_bits(i64::MIN).abs(),
        || Fixed64::from_bits(i64::MAX) * 2_i64,
        || Fixed64::from_bits(4_294_967_296) * Fixed64::from_bits(4_294_967_296),
        || {
            let mut value = Fixed64::from_bits(i64::MAX);
            value += Fixed64::from_bits(1);
            value
        },
        || {
            let mut value = Fixed64::from_bits(i64::MIN);
            value -= Fixed64::from_bits(1);
            value
        },
    ];
    #[cfg(debug_assertions)]
    for operation in operations {
        assert!(catch_unwind(operation).is_err());
    }
    #[cfg(not(debug_assertions))]
    for (operation, expected) in operations.into_iter().zip([
        i64::MIN, i64::MAX, i64::MIN, i64::MIN, -2, 0, i64::MIN, i64::MAX,
    ]) {
        assert_eq!(operation().to_bits(), expected);
    }
}

#[test]
fn square_root_has_independent_integer_boundary_expectations() {
    for (bits, expected) in [
        (i64::MIN, 0),
        (-1, 0),
        (0, 0),
        (1, 256),
        (2, 362),
        (65_535, 65_535),
        (65_536, 65_536),
        (65_537, 65_536),
        (131_072, 92_681),
        (262_144, 131_072),
        (4_611_686_018_427_387_903, 549_755_813_887),
        (i64::MAX, 777_472_127_993),
    ] {
        assert_eq!(Fixed64::from_bits(bits).sqrt().to_bits(), expected);
    }
}

#[test]
fn inverse_square_root_preserves_nonpositive_sentinel_and_truncation() {
    for (bits, expected) in [
        (i64::MIN, i64::MAX),
        (-1, i64::MAX),
        (0, i64::MAX),
        (1, 16_777_216),
        (65_536, 65_536),
        (262_144, 32_768),
        (i64::MAX, 0),
    ] {
        assert_eq!(Fixed64::from_bits(bits).rsqrt().to_bits(), expected);
    }
}

#[test]
fn float_conversion_truncates_saturates_and_loses_large_resolution() {
    assert_eq!(Fixed64::from_f32(0.5).to_bits(), 32_768);
    assert_eq!(Fixed64::from_f32(-1.5).to_bits(), -98_304);
    assert_eq!(Fixed64::from_f32(1.0 / 131_072.0).to_bits(), 0);
    assert_eq!(Fixed64::from_f32(-1.0 / 131_072.0).to_bits(), 0);
    assert_eq!(Fixed64::from_f32(f32::NAN).to_bits(), 0);
    assert_eq!(Fixed64::from_f32(f32::INFINITY).to_bits(), i64::MAX);
    assert_eq!(Fixed64::from_f32(f32::NEG_INFINITY).to_bits(), i64::MIN);
    assert_eq!(Fixed64::from_f32(f32::MAX).to_bits(), i64::MAX);
    assert_eq!(Fixed64::from_f32(-f32::MAX).to_bits(), i64::MIN);
    assert_eq!(Fixed64::from_bits(32_768).to_f32(), 0.5);
    assert_eq!(Fixed64::from_bits(i64::MAX).to_f32(), 2.0_f32.powi(47));
    assert_eq!(Fixed64::from_bits(i64::MIN).to_f32(), -2.0_f32.powi(47));
}

#[test]
fn debug_and_derived_traits_use_the_fixed_value() {
    let value = Fixed64::from_f32(0.5);
    assert_eq!(format!("{value:?}"), "Fixed64(0.5)");
    assert_eq!(format!("{:?}", Fixed64::from_f32(-1.5)), "Fixed64(-1.5)");
    assert!(Fixed64::ZERO < value);
    assert!(value < Fixed64::ONE);
    let values = std::collections::HashSet::from([value, Fixed64::from_bits(32_768), Fixed64::ONE]);
    assert_eq!(values.len(), 2);
}
