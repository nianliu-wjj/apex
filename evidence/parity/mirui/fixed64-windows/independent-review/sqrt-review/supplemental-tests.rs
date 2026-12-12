use apex_core::Fixed64;

#[test]
fn independent_sqrt_square_neighbours_and_reciprocal_cutoff() {
    // Each expected root satisfies root² <= raw*65536 < (root+1)².
    // Each expected reciprocal satisfies q*root <= 4294967296 < (q+1)*root.
    // Expected values were fixed as literals independently of candidate isqrt.
    for (raw, root, reciprocal) in [
        (281_474_976_710_656, 4_294_967_296, 1),
        (281_474_976_841_728, 4_294_967_296, 1),
        (281_474_976_841_729, 4_294_967_297, 0),
        (4_611_686_018_427_387_903, 549_755_813_887, 0),
        (4_611_686_018_427_387_904, 549_755_813_888, 0),
        (4_611_686_018_427_387_905, 549_755_813_888, 0),
    ] {
        let value = Fixed64::from_bits(raw);
        assert_eq!(value.sqrt().to_bits(), root);
        assert_eq!(value.rsqrt().to_bits(), reciprocal);
    }
}

#[test]
fn independent_f32_lsb_and_saturation_neighbours() {
    // IEEE-754 encodings and exact binary-rational expected integer values.
    for (encoding, expected) in [
        (0x0000_0001, 0),
        (0x007f_ffff, 0),
        (0x377f_ffff, 0),
        (0x3780_0000, 1),
        (0xb77f_ffff, 0),
        (0xb780_0000, -1),
        (0x56ff_ffff, 9_223_371_487_098_961_920),
        (0x5700_0000, 9_223_372_036_854_775_807),
        (0x5700_0001, 9_223_372_036_854_775_807),
        (0xd6ff_ffff, -9_223_371_487_098_961_920),
        (0xd700_0000, -9_223_372_036_854_775_808),
        (0xd700_0001, -9_223_372_036_854_775_808),
        (0x7fc0_0000, 0),
        (0xffc0_0000, 0),
    ] {
        assert_eq!(Fixed64::from_f32(f32::from_bits(encoding)).to_bits(), expected);
    }
}
