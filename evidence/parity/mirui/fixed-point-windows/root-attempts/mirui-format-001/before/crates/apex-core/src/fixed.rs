//! Exact Q24.8 scalar arithmetic for application coordinates.

use core::cmp::Ordering;
use core::fmt;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

const FRAC_BITS: u32 = 8;
const SCALE: i32 = 1 << FRAC_BITS;

/// A signed Q24.8 number with 1/256 resolution and private integer storage.
///
/// Ordinary integer operations follow Rust's overflow checks: they panic with
/// checks enabled and wrap with checks disabled. Multiplication and division
/// by another `Fixed` use a wide intermediate, then retain the low 32 bits.
///
/// ```compile_fail
/// use apex_core::Fixed;
/// let value = Fixed(128);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Fixed(i32);

impl Fixed {
    /// Zero.
    pub const ZERO: Self = Self(0);
    /// One half.
    pub const HALF: Self = Self(SCALE / 2);
    /// One.
    pub const ONE: Self = Self(SCALE);
    /// Largest representable value.
    pub const MAX: Self = Self(i32::MAX);
    /// Smallest representable value.
    pub const MIN: Self = Self(i32::MIN);
    /// Pi rounded to Q24.8 resolution.
    pub const PI: Self = Self(804);

    /// Constructs a value from its signed Q24.8 representation.
    #[must_use]
    pub const fn from_bits(bits: i32) -> Self {
        Self(bits)
    }

    /// Returns the signed Q24.8 representation.
    #[must_use]
    pub const fn to_bits(self) -> i32 {
        self.0
    }

    /// Scales an integer, retaining the low 32 bits even with overflow checks.
    #[must_use]
    pub const fn from_int(value: i32) -> Self {
        Self(value << FRAC_BITS)
    }

    /// Constructs a ratio truncated toward zero, returning `None` for a zero
    /// denominator or a result outside the representable range.
    #[must_use]
    pub const fn checked_ratio(numerator: i32, denominator: i32) -> Option<Self> {
        if denominator == 0 {
            return None;
        }
        let bits = (numerator as i64 * SCALE as i64) / denominator as i64;
        if bits >= i32::MIN as i64 && bits <= i32::MAX as i64 {
            Some(Self(bits as i32))
        } else {
            None
        }
    }

    /// Constructs a ratio truncated toward zero.
    ///
    /// # Panics
    /// Panics for a zero denominator or an out-of-range scaled result.
    #[must_use]
    pub const fn from_ratio(numerator: i32, denominator: i32) -> Self {
        assert!(denominator != 0, "fixed-point denominator must not be zero");
        let bits = (numerator as i64 * SCALE as i64) / denominator as i64;
        assert!(
            bits >= i32::MIN as i64 && bits <= i32::MAX as i64,
            "fixed-point ratio is out of range"
        );
        Self(bits as i32)
    }

    /// Returns the integer floor, including for negative fractional values.
    #[must_use]
    pub const fn to_int(self) -> i32 {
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

    /// Truncates toward zero. At `MIN`, negating the storage panics with
    /// overflow checks enabled and wraps with checks disabled.
    #[must_use]
    pub const fn trunc_to_int(self) -> i32 {
        if self.0 >= 0 {
            self.0 >> FRAC_BITS
        } else {
            -((-self.0) >> FRAC_BITS)
        }
    }

    /// Rounds to an integer, taking an exact half toward positive infinity.
    /// The intermediate addition follows Rust's overflow checks.
    #[must_use]
    pub const fn round(self) -> Self {
        Self((self.0 + SCALE / 2) & !(SCALE - 1))
    }

    /// Rounds upward to an integer. The intermediate addition follows Rust's
    /// overflow checks.
    #[must_use]
    pub const fn ceil(self) -> Self {
        Self((self.0 + SCALE - 1) & !(SCALE - 1))
    }

    /// Rounds downward to an integer.
    #[must_use]
    pub const fn floor(self) -> Self {
        Self(self.0 & !(SCALE - 1))
    }

    /// Scales by 256 and casts to integer, truncating finite values toward
    /// zero, saturating infinities and out-of-range values, and mapping NaN
    /// to zero.
    #[must_use]
    pub const fn from_f32(value: f32) -> Self {
        Self((value * SCALE as f32) as i32)
    }

    /// Converts to `f32`; large magnitudes may lose fractional resolution.
    #[must_use]
    pub const fn to_f32(self) -> f32 {
        self.0 as f32 / SCALE as f32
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

    /// Returns whether this value is an integer.
    #[must_use]
    pub const fn is_integer(self) -> bool {
        self.0 & (SCALE - 1) == 0
    }

    /// Returns the nonnegative residue after subtracting the integer floor.
    #[must_use]
    pub const fn fract(self) -> Self {
        Self(self.0 & (SCALE - 1))
    }
}

impl Add for Fixed {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl AddAssign for Fixed {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
    }
}

impl Sub for Fixed {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

impl SubAssign for Fixed {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 -= rhs.0;
    }
}

impl Mul for Fixed {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        Self(((i64::from(self.0) * i64::from(rhs.0)) >> FRAC_BITS) as i32)
    }
}

impl Div for Fixed {
    type Output = Self;
    fn div(self, rhs: Self) -> Self {
        Self((((self.0 as i64) << FRAC_BITS) / rhs.0 as i64) as i32)
    }
}

impl Neg for Fixed {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}

impl Mul<i32> for Fixed {
    type Output = Self;
    fn mul(self, rhs: i32) -> Self {
        Self(self.0 * rhs)
    }
}

impl Div<i32> for Fixed {
    type Output = Self;
    fn div(self, rhs: i32) -> Self {
        Self(self.0 / rhs)
    }
}

impl From<i32> for Fixed {
    fn from(value: i32) -> Self {
        Self::from_int(value)
    }
}

impl From<u16> for Fixed {
    fn from(value: u16) -> Self {
        Self::from_int(i32::from(value))
    }
}

impl From<u32> for Fixed {
    fn from(value: u32) -> Self {
        Self::from_int(value as i32)
    }
}

impl From<f32> for Fixed {
    fn from(value: f32) -> Self {
        Self::from_f32(value)
    }
}

impl PartialEq<i32> for Fixed {
    fn eq(&self, other: &i32) -> bool {
        i64::from(self.0) == (i64::from(*other) << FRAC_BITS)
    }
}

impl PartialEq<Fixed> for i32 {
    fn eq(&self, other: &Fixed) -> bool {
        other == self
    }
}

impl PartialOrd<i32> for Fixed {
    fn partial_cmp(&self, other: &i32) -> Option<Ordering> {
        Some(i64::from(self.0).cmp(&(i64::from(*other) << FRAC_BITS)))
    }
}

impl PartialOrd<Fixed> for i32 {
    fn partial_cmp(&self, other: &Fixed) -> Option<Ordering> {
        Some((i64::from(*self) << FRAC_BITS).cmp(&i64::from(other.0)))
    }
}

impl fmt::Debug for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fixed({})", self.to_f32())
    }
}
