//! Q48.16 scalar arithmetic matching MirUI v0.61.1's public `Fixed64`.

// Numeric semantics adapted from W-Mai/mirui, commit
// 7fcb3b33cc083fdd9635b9a300d72854d3b7b624, src/types/fixed.rs.
//
// MIT License
//
// Copyright (c) 2026 Benign X
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

use core::fmt;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

use crate::Fixed;

const FRAC_BITS: u32 = 16;
const SCALE: i64 = 1 << FRAC_BITS;

/// A signed Q48.16 number with 1/65,536 resolution and private storage.
///
/// Ordinary addition, subtraction, negation, and multiplication follow Rust's
/// overflow checks. Multiplication by another `Fixed64` uses an `i64`
/// intermediate before rescaling. Division by another `Fixed64` shifts the
/// numerator in `i64`, discarding high bits in every profile. Use
/// [`Self::mul_wide`] and [`Self::div_wide`] for `i128` intermediates.
///
/// ```compile_fail
/// use apex_core::Fixed64;
/// let value = Fixed64(65_536);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(transparent)]
pub struct Fixed64(i64);

impl Fixed64 {
    /// Zero.
    pub const ZERO: Self = Self(0);
    /// One.
    pub const ONE: Self = Self(SCALE);

    /// Constructs a value from its signed Q48.16 representation.
    #[must_use]
    pub const fn from_bits(bits: i64) -> Self {
        Self(bits)
    }

    /// Returns the signed Q48.16 representation.
    #[must_use]
    pub const fn to_bits(self) -> i64 {
        self.0
    }

    /// Scales an integer, retaining the low 64 bits in every profile.
    #[must_use]
    pub const fn from_int(value: i64) -> Self {
        Self(value << FRAC_BITS)
    }

    /// Constructs a ratio truncated toward zero using an `i128` intermediate.
    ///
    /// # Panics
    /// Panics for a zero denominator or an out-of-range scaled result.
    #[must_use]
    pub const fn from_ratio(numerator: i64, denominator: i64) -> Self {
        assert!(denominator != 0, "fixed-point denominator must not be zero");
        let bits = (numerator as i128 * SCALE as i128) / denominator as i128;
        assert!(
            bits >= i64::MIN as i128 && bits <= i64::MAX as i128,
            "fixed-point ratio is out of range"
        );
        Self(bits as i64)
    }

    /// Returns the integer floor, including for negative fractional values.
    #[must_use]
    pub const fn to_int(self) -> i64 {
        self.0 >> FRAC_BITS
    }

    /// Returns whether this value is zero.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// Returns whether this value is greater than zero.
    #[must_use]
    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    /// Returns whether this value is less than zero.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// Returns the absolute value, following Rust's overflow checks at `MIN`.
    #[must_use]
    pub const fn abs(self) -> Self {
        if self.0 < 0 {
            Self(-self.0)
        } else {
            self
        }
    }

    /// Lifts Q24.8 to Q48.16 exactly by shifting the representation left by 8.
    #[must_use]
    pub const fn from_fixed(value: Fixed) -> Self {
        Self((value.to_bits() as i64) << 8)
    }

    /// Shifts right by 8 with negative values rounded down, then saturates to
    /// the Q24.8 representation's limits.
    #[must_use]
    pub fn to_fixed(self) -> Fixed {
        let bits = (self.0 >> 8).clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        Fixed::from_bits(bits as i32)
    }

    /// Scales by 65,536 and casts to integer, truncating finite values toward
    /// zero, saturating out-of-range values, and mapping NaN to zero.
    #[must_use]
    pub const fn from_f32(value: f32) -> Self {
        Self((value * SCALE as f32) as i64)
    }

    /// Converts to `f32`; large magnitudes may lose fractional resolution.
    #[must_use]
    pub const fn to_f32(self) -> f32 {
        self.0 as f32 / SCALE as f32
    }

    /// Returns the nonnegative square root rounded down to Q48.16 resolution.
    /// Nonpositive inputs return zero.
    #[must_use]
    pub fn sqrt(self) -> Self {
        if self.0 <= 0 {
            return Self::ZERO;
        }
        Self(((self.0 as u128) << FRAC_BITS).isqrt() as i64)
    }

    /// Returns `1 / sqrt(self)`, truncated toward zero. Nonpositive inputs
    /// return the value with `i64::MAX` bits.
    #[must_use]
    pub fn rsqrt(self) -> Self {
        if self.0 <= 0 {
            return Self(i64::MAX);
        }
        let root = self.sqrt();
        if root.0 == 0 {
            return Self(i64::MAX);
        }
        Self::ONE / root
    }

    /// Multiplies using an `i128` intermediate, rounds down when rescaling,
    /// then retains the low 64 bits of the result.
    #[must_use]
    pub fn mul_wide(self, rhs: Self) -> Self {
        Self(((i128::from(self.0) * i128::from(rhs.0)) >> FRAC_BITS) as i64)
    }

    /// Divides using an `i128` intermediate, truncates toward zero, then
    /// retains the low 64 bits of the result.
    ///
    /// # Panics
    /// Panics when the denominator is zero.
    #[must_use]
    pub fn div_wide(self, rhs: Self) -> Self {
        Self(((i128::from(self.0) << FRAC_BITS) / i128::from(rhs.0)) as i64)
    }
}

impl Add for Fixed64 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl AddAssign for Fixed64 {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
    }
}

impl Sub for Fixed64 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

impl SubAssign for Fixed64 {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 -= rhs.0;
    }
}

impl Mul for Fixed64 {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        Self((self.0 * rhs.0) >> FRAC_BITS)
    }
}

impl Div for Fixed64 {
    type Output = Self;
    fn div(self, rhs: Self) -> Self {
        Self((self.0 << FRAC_BITS) / rhs.0)
    }
}

impl Neg for Fixed64 {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}

impl Mul<i64> for Fixed64 {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        Self(self.0 * rhs)
    }
}

impl Div<i64> for Fixed64 {
    type Output = Self;
    fn div(self, rhs: i64) -> Self {
        Self(self.0 / rhs)
    }
}

impl From<Fixed> for Fixed64 {
    fn from(value: Fixed) -> Self {
        Self::from_fixed(value)
    }
}

impl From<Fixed64> for Fixed {
    fn from(value: Fixed64) -> Self {
        value.to_fixed()
    }
}

impl fmt::Debug for Fixed64 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fixed64({})", self.to_f32())
    }
}
