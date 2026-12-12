//! Literal boundary expectations from independent mathematical certificates.

use apex_core::Fixed64;
use std::panic::catch_unwind;

#[test]
fn independent_ratio_range_endpoints_and_signed_wide_words() {
    for (numerator, denominator, expected) in [
        (140_737_488_355_327, 1, 9_223_372_036_854_710_272),
        (-140_737_488_355_328, 1, i64::MIN),
        (140_737_488_355_328, -1, i64::MIN),
        (i64::MAX, i64::MAX, 65_536),
        (i64::MIN, i64::MIN, 65_536),
        (i64::MAX, i64::MIN, -65_535),
        (i64::MIN, i64::MAX, -65_536),
    ] {
        assert_eq!(
            Fixed64::from_ratio(numerator, denominator).to_bits(),
            expected
        );
    }
    for (numerator, denominator) in [
        (140_737_488_355_328, 1),
        (-140_737_488_355_329, 1),
        (-140_737_488_355_328, -1),
        (0, 0),
    ] {
        assert!(catch_unwind(|| Fixed64::from_ratio(numerator, denominator)).is_err());
    }
    for (left, right, expected) in [
        (i64::MAX, i64::MIN, 140_737_488_355_328),
        (i64::MIN, i64::MAX, 140_737_488_355_328),
        (i64::MAX, -1, -140_737_488_355_328),
        (i64::MIN, -1, 140_737_488_355_328),
        (i64::MAX, 65_536, i64::MAX),
        (i64::MIN, 65_536, i64::MIN),
    ] {
        assert_eq!(
            Fixed64::from_bits(left)
                .mul_wide(Fixed64::from_bits(right))
                .to_bits(),
            expected
        );
    }
    for (left, right, expected) in [
        (i64::MAX, 1, -65_536),
        (i64::MAX, -1, 65_536),
        (i64::MIN, 1, 0),
        (i64::MIN, -1, 0),
        (i64::MAX, i64::MIN, -65_535),
        (i64::MIN, i64::MAX, -65_536),
    ] {
        assert_eq!(
            Fixed64::from_bits(left)
                .div_wide(Fixed64::from_bits(right))
                .to_bits(),
            expected
        );
    }
    // The ordinary path overflows its i64 product before rescaling; wide does not.
    let ordinary = || Fixed64::from_bits(i64::MIN) * Fixed64::from_bits(-1);
    #[cfg(debug_assertions)]
    assert!(catch_unwind(ordinary).is_err());
    #[cfg(not(debug_assertions))]
    assert_eq!(ordinary().to_bits(), -140_737_488_355_328);
}

#[test]
fn independent_sqrt_square_neighbours_and_reciprocal_cutoff() {
    // The expected roots and quotients are literals certified by integer
    // inequalities. The test contains no replacement sqrt/rsqrt implementation.
    for (raw, root, reciprocal) in [
        (281_474_976_710_656, 4_294_967_296, 1),
        (281_474_976_841_728, 4_294_967_296, 1),
        (281_474_976_841_729, 4_294_967_297, 0),
        (4_611_686_018_427_387_903, 549_755_813_887, 0),
        (4_611_686_018_427_387_904, 549_755_813_888, 0),
        (4_611_686_018_427_387_905, 549_755_813_888, 0),
        (4_611_686_018_444_165_120, 549_755_813_888, 0),
        (4_611_686_018_444_165_121, 549_755_813_889, 0),
        (9_223_372_030_926_249_000, 777_472_127_743, 0),
        (9_223_372_030_926_249_001, 777_472_127_744, 0),
        (9_223_372_030_926_249_002, 777_472_127_744, 0),
        (i64::MAX, 777_472_127_993, 0),
    ] {
        let value = Fixed64::from_bits(raw);
        assert_eq!(value.sqrt().to_bits(), root);
        assert_eq!(value.rsqrt().to_bits(), reciprocal);
    }
}

#[test]
fn independent_f32_lsb_and_saturation_neighbours() {
    // IEEE-754 encodings were decoded as exact binary rational values.
    for (encoding, expected) in [
        (0x0000_0001, 0),
        (0x007f_ffff, 0),
        (0x377f_ffff, 0),
        (0x3780_0000, 1),
        (0xb77f_ffff, 0),
        (0xb780_0000, -1),
        (0x56ff_ffff, 9_223_371_487_098_961_920),
        (0x5700_0000, i64::MAX),
        (0x5700_0001, i64::MAX),
        (0xd6ff_ffff, -9_223_371_487_098_961_920),
        (0xd700_0000, i64::MIN),
        (0xd700_0001, i64::MIN),
        (0x7fc0_0000, 0),
        (0xffc0_0000, 0),
    ] {
        assert_eq!(
            Fixed64::from_f32(f32::from_bits(encoding)).to_bits(),
            expected
        );
    }
}

#[test]
fn independent_to_f32_rounds_ties_to_even() {
    for (raw, encoding) in [
        (16_777_217, 0x4380_0000),
        (16_777_218, 0x4380_0001),
        (16_777_219, 0x4380_0002),
        (-16_777_217, 0xc380_0000),
        (-16_777_219, 0xc380_0002),
        (9_223_371_761_976_868_864, 0x5700_0000),
        (9_223_371_761_976_868_863, 0x56ff_ffff),
        (-9_223_371_761_976_868_864, 0xd700_0000),
        (-9_223_371_761_976_868_863, 0xd6ff_ffff),
        (i64::MAX, 0x5700_0000),
        (i64::MIN, 0xd700_0000),
        (-1, 0xb780_0000),
    ] {
        assert_eq!(Fixed64::from_bits(raw).to_f32().to_bits(), encoding);
    }
}
