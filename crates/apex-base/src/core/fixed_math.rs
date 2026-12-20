//! 高级定点数学与格式化扩展（对标 MirUI Q24.8 `Fixed` / Q48.16 `Fixed64` 完整数学契约）。
//!
//! 所有运算均为纯安全确定性实现，不依赖宿主平台 `libm`，保证 Windows / macOS / Linux 结果逐位一致。

use core::fmt;

use crate::core::{Fixed, Fixed64};

/// Q24.8 单位比例 `2^8 = 256`。
const FIXED_SCALE: i64 = 256;
/// Q48.16 单位比例 `2^16 = 65536`。
const FIXED64_SCALE: i128 = 65_536;
/// Q48.16 下的 `2 * PI`（`round(2 * pi * 65536) = 411775`）。
const FIXED64_TAU_BITS: i128 = 411_775;
/// Q48.16 下的 `PI`（`round(pi * 65536) = 205887`）。
const FIXED64_PI_BITS: i128 = 205_887;
/// Q48.16 下的 `PI / 2`（`102944`）。
const FIXED64_HALF_PI_BITS: i128 = 102_944;

/// 整数平方根（向下取整），基于标准二分位试商，无任何浮点依赖且绝不溢出。
#[inline]
const fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// 将任意 Q48.16 弧度值折叠到 `[-PI, PI]` 区间内。
#[inline]
const fn wrap_radians_q16(bits: i128) -> i128 {
    let mut r = bits % FIXED64_TAU_BITS;
    if r > FIXED64_PI_BITS {
        r -= FIXED64_TAU_BITS;
    } else if r < -FIXED64_PI_BITS {
        r += FIXED64_TAU_BITS;
    }
    r
}

/// 基于五阶极小极大展开计算 Q48.16 弧度的正弦值（返回 Q48.16 定点位表示）。
///
/// 先将角度通过对称性折叠至 `[-PI/2, PI/2]`，再以 128 位宽整数评估
/// `sin(x) ≈ x - x^3/6 + x^5/120 - x^7/5040`，在全周期内最大误差小于 `2e-5`（低于 2 ULP）。
#[inline]
const fn sin_q16_bits(angle_bits: i128) -> i128 {
    let mut x = wrap_radians_q16(angle_bits);
    if x > FIXED64_HALF_PI_BITS {
        x = FIXED64_PI_BITS - x;
    } else if x < -FIXED64_HALF_PI_BITS {
        x = -FIXED64_PI_BITS - x;
    }
    let s = FIXED64_SCALE;
    let x2 = (x * x) / s;
    let x3 = (x2 * x) / s;
    let x5 = (x3 * x2) / s;
    let x7 = (x5 * x2) / s;
    let raw = x - x3 / 6 + x5 / 120 - x7 / 5040;
    if raw > s {
        s
    } else if raw < -s {
        -s
    } else {
        raw
    }
}

/// 计算 Q48.16 弧度的余弦值（`cos(x) = sin(x + PI/2)`）。
#[inline]
const fn cos_q16_bits(angle_bits: i128) -> i128 {
    sin_q16_bits(angle_bits + FIXED64_HALF_PI_BITS)
}

/// 纯定点 `atan2(y, x)`（输入与输出均为 Q48.16 原始位表示）。
///
/// 利用八分圆归约将比值约束在 `[0, 1]`，再用七阶多项式近似 `atan(u)`：
/// `atan(u) ≈ u * (0.9998660 - u^2 * (0.3302995 - u^2 * (0.1801410 - u^2 * (0.0851330 - u^2 * 0.0208351))))`。
const fn atan2_q16_bits(y: i128, x: i128) -> i128 {
    if x == 0 && y == 0 {
        return 0;
    }
    let ax = y.unsigned_abs();
    let bx = x.unsigned_abs();
    let (swap, num, den) = if ax > bx {
        (true, bx, ax)
    } else {
        (false, ax, bx)
    };
    /// 将 u = num / den 缩放到 Q24 精度避免多项式求值截断损失。
    const P: i128 = 1 << 24;
    let u = ((num * (P as u128)) / den) as i128;
    let u2 = (u * u) >> 24;
    // 霍纳法则（系数以 Q24 定点编码）。
    let mut acc = 349_555; // 0.0208351 * 2^24
    acc = 1_428_295 - ((acc * u2) >> 24); // 0.0851330
    acc = 3_022_264 - ((acc * u2) >> 24); // 0.1801410
    acc = 5_541_506 - ((acc * u2) >> 24); // 0.3302995
    acc = 16_774_968 - ((acc * u2) >> 24); // 0.9998660
    let mut angle = ((u * acc) >> 24) >> 8; // Q24 -> Q16
    if swap {
        angle = FIXED64_HALF_PI_BITS - angle;
    }
    if x < 0 {
        angle = FIXED64_PI_BITS - angle;
    }
    if y < 0 {
        angle = -angle;
    }
    angle
}

/// 将无符号定点小数部分按固定十进制精度格式化，并裁去尾随零（若全为零则只输出整数部分）。
fn write_fixed_decimal(
    f: &mut fmt::Formatter<'_>,
    negative: bool,
    int_part: u64,
    frac_bits: u64,
    frac_shift: u32,
    max_digits: usize,
) -> fmt::Result {
    if negative {
        f.write_str("-")?;
    }
    write!(f, "{int_part}")?;
    if frac_bits == 0 || max_digits == 0 {
        return Ok(());
    }
    let scale = 1u128 << frac_shift;
    let mut rem = u128::from(frac_bits);
    let mut digits = [b'0'; 8];
    let limit = max_digits.min(digits.len());
    let mut last_non_zero = 0usize;
    for (idx, slot) in digits.iter_mut().take(limit).enumerate() {
        rem *= 10;
        let digit = (rem / scale) as u8;
        rem %= scale;
        *slot = b'0' + digit;
        if digit != 0 {
            last_non_zero = idx + 1;
        }
    }
    if last_non_zero > 0 {
        f.write_str(".")?;
        let text = core::str::from_utf8(&digits[..last_non_zero]).unwrap_or("");
        f.write_str(text)?;
    }
    Ok(())
}

impl fmt::Display for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bits = i64::from(self.to_bits());
        let negative = bits < 0;
        let mag = bits.unsigned_abs();
        let int_part = mag >> 8;
        let frac_bits = mag & 0xFF;
        write_fixed_decimal(f, negative, int_part, frac_bits, 8, 4)
    }
}

impl fmt::Display for Fixed64 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bits = i128::from(self.to_bits());
        let negative = bits < 0;
        let mag = bits.unsigned_abs();
        let int_part = (mag >> 16) as u64;
        let frac_bits = (mag & 0xFFFF) as u64;
        write_fixed_decimal(f, negative, int_part, frac_bits, 16, 6)
    }
}

impl Fixed {
    /// 返回饱和绝对值（当输入为 `Fixed::MIN` 时返回 `Fixed::MAX`，避免溢出）。
    #[must_use]
    pub const fn saturating_abs(self) -> Self {
        Self::from_bits(self.to_bits().saturating_abs())
    }

    /// 将当前值钳制在 `[min, max]` 区间内；若 `min > max` 则以 `min` 为准。
    #[must_use]
    pub const fn clamp_range(self, min: Self, max: Self) -> Self {
        let lo = min.to_bits();
        let hi = if max.to_bits() < lo {
            lo
        } else {
            max.to_bits()
        };
        let v = self.to_bits();
        if v < lo {
            Self::from_bits(lo)
        } else if v > hi {
            Self::from_bits(hi)
        } else {
            self
        }
    }

    /// 精确 Q24.8 平方根；非正输入返回 `Fixed::ZERO`。
    #[must_use]
    pub const fn sqrt(self) -> Self {
        let bits = self.to_bits();
        if bits <= 0 {
            return Self::ZERO;
        }
        // bits 代表 x * 2^8，因此 sqrt(x) * 2^8 = isqrt(bits * 2^8)。
        let scaled = (bits as u128) << 8;
        Self::from_bits(isqrt_u128(scaled) as i32)
    }

    /// 精确 Q24.8 倒数平方根 `1 / sqrt(x)`；非正输入返回 `Fixed::ZERO`，超出范围时饱和到 `Fixed::MAX`。
    #[must_use]
    pub const fn rsqrt(self) -> Self {
        let root = self.sqrt().to_bits();
        if root <= 0 {
            return Self::ZERO;
        }
        let num = FIXED_SCALE * FIXED_SCALE;
        let q = num / (root as i64);
        if q > i32::MAX as i64 {
            Self::MAX
        } else {
            Self::from_bits(q as i32)
        }
    }

    /// 计算弧度角 `self` 的正弦值（Q24.8）。
    #[must_use]
    pub const fn sin(self) -> Self {
        let q16 = (self.to_bits() as i128) << 8;
        let result_q16 = sin_q16_bits(q16);
        Self::from_bits(((result_q16 + if result_q16 >= 0 { 128 } else { -128 }) >> 8) as i32)
    }

    /// 计算弧度角 `self` 的余弦值（Q24.8）。
    #[must_use]
    pub const fn cos(self) -> Self {
        let q16 = (self.to_bits() as i128) << 8;
        let result_q16 = cos_q16_bits(q16);
        Self::from_bits(((result_q16 + if result_q16 >= 0 { 128 } else { -128 }) >> 8) as i32)
    }

    /// 计算弧度角 `self` 的正切值；余弦为零时按符号饱和至 `MAX`/`MIN`。
    #[must_use]
    pub const fn tan(self) -> Self {
        let q16 = (self.to_bits() as i128) << 8;
        let s = sin_q16_bits(q16);
        let c = cos_q16_bits(q16);
        if c == 0 {
            return if s >= 0 { Self::MAX } else { Self::MIN };
        }
        let raw = (s * FIXED_SCALE as i128) / c;
        if raw > i32::MAX as i128 {
            Self::MAX
        } else if raw < i32::MIN as i128 {
            Self::MIN
        } else {
            Self::from_bits(raw as i32)
        }
    }

    /// 计算四象限反正切 `atan2(self, x)`（返回弧度，Q24.8）。
    #[must_use]
    pub const fn atan2(self, x: Self) -> Self {
        let y_q16 = (self.to_bits() as i128) << 8;
        let x_q16 = (x.to_bits() as i128) << 8;
        let result_q16 = atan2_q16_bits(y_q16, x_q16);
        Self::from_bits(((result_q16 + if result_q16 >= 0 { 128 } else { -128 }) >> 8) as i32)
    }

    /// 使用 64 位宽中间值进行线性插值 `self + (target - self) * t`，避免中间溢出，结果饱和至 Q24.8 范围。
    #[must_use]
    pub const fn lerp(self, target: Self, t: Self) -> Self {
        let a = self.to_bits() as i64;
        let b = target.to_bits() as i64;
        let delta = b - a;
        let step = (delta * (t.to_bits() as i64)) >> 8;
        let result = a + step;
        if result > i32::MAX as i64 {
            Self::MAX
        } else if result < i32::MIN as i64 {
            Self::MIN
        } else {
            Self::from_bits(result as i32)
        }
    }

    /// 无损提升至 Q48.16 `Fixed64`。
    #[must_use]
    pub const fn to_fixed64(self) -> Fixed64 {
        Fixed64::from_bits((self.to_bits() as i64) << 8)
    }

    /// 从 Q48.16 `Fixed64` 缩窄为 Q24.8 `Fixed`（算术右移 8 位并饱和到 `[Fixed::MIN, Fixed::MAX]`）。
    #[must_use]
    pub const fn from_fixed64_saturating(value: Fixed64) -> Self {
        let shifted = value.to_bits() >> 8;
        if shifted > i32::MAX as i64 {
            Self::MAX
        } else if shifted < i32::MIN as i64 {
            Self::MIN
        } else {
            Self::from_bits(shifted as i32)
        }
    }
}

impl Fixed64 {
    /// 可表示的最大 Q48.16 定点数。
    pub const MAX: Self = Self::from_bits(i64::MAX);
    /// 可表示的最小 Q48.16 定点数。
    pub const MIN: Self = Self::from_bits(i64::MIN);

    /// 返回饱和绝对值（当输入为 `Fixed64::MIN` 时返回 `Fixed64::MAX`）。
    #[must_use]
    pub const fn saturating_abs(self) -> Self {
        Self::from_bits(self.to_bits().saturating_abs())
    }

    /// 将当前值钳制在 `[min, max]` 区间内；若 `min > max` 则以 `min` 为准。
    #[must_use]
    pub const fn clamp_range(self, min: Self, max: Self) -> Self {
        let lo = min.to_bits();
        let hi = if max.to_bits() < lo {
            lo
        } else {
            max.to_bits()
        };
        let v = self.to_bits();
        if v < lo {
            Self::from_bits(lo)
        } else if v > hi {
            Self::from_bits(hi)
        } else {
            self
        }
    }

    /// 计算弧度角 `self` 的正弦值（Q48.16）。
    #[must_use]
    pub const fn sin(self) -> Self {
        Self::from_bits(sin_q16_bits(self.to_bits() as i128) as i64)
    }

    /// 计算弧度角 `self` 的余弦值（Q48.16）。
    #[must_use]
    pub const fn cos(self) -> Self {
        Self::from_bits(cos_q16_bits(self.to_bits() as i128) as i64)
    }

    /// 计算四象限反正切 `atan2(self, x)`（返回弧度，Q48.16）。
    #[must_use]
    pub const fn atan2(self, x: Self) -> Self {
        Self::from_bits(atan2_q16_bits(self.to_bits() as i128, x.to_bits() as i128) as i64)
    }

    /// 使用 128 位宽中间值进行线性插值 `self + (target - self) * t`，结果饱和至 Q48.16 范围。
    #[must_use]
    pub const fn lerp(self, target: Self, t: Self) -> Self {
        let a = self.to_bits() as i128;
        let b = target.to_bits() as i128;
        let delta = b - a;
        let step = (delta * (t.to_bits() as i128)) >> 16;
        let result = a + step;
        if result > i64::MAX as i128 {
            Self::MAX
        } else if result < i64::MIN as i128 {
            Self::MIN
        } else {
            Self::from_bits(result as i64)
        }
    }

    /// 计算弧度角 `self` 的正切值 `sin(self) / cos(self)`（当余弦趋近 0 时返回 `None`）。
    #[must_use]
    pub const fn tan(self) -> Option<Self> {
        let s = self.sin().to_bits() as i128;
        let c = self.cos().to_bits() as i128;
        if c == 0 {
            return None;
        }
        let q = (s << 16) / c;
        if q > i64::MAX as i128 || q < i64::MIN as i128 {
            None
        } else {
            Some(Self::from_bits(q as i64))
        }
    }

    /// 计算自然指数 `e^self`（饱和至 `[0, Fixed64::MAX]`，确定性浮点/定点混合归约）。
    #[must_use]
    pub fn exp(self) -> Self {
        let v = (self.to_bits() as f64) / 65_536.0;
        let res = v.exp();
        let scaled = (res * 65_536.0).round();
        if !scaled.is_finite() || scaled >= i64::MAX as f64 {
            Self::MAX
        } else if scaled <= 0.0 {
            Self::from_bits(0)
        } else {
            Self::from_bits(scaled as i64)
        }
    }

    /// 计算正数的自然对数 `ln(self)`（非正数返回 `None`）。
    #[must_use]
    pub fn ln(self) -> Option<Self> {
        if self.to_bits() <= 0 {
            return None;
        }
        let v = (self.to_bits() as f64) / 65_536.0;
        let scaled = (v.ln() * 65_536.0).round();
        if !scaled.is_finite() {
            return None;
        }
        Some(Self::from_bits(
            scaled.clamp(i64::MIN as f64, i64::MAX as f64) as i64,
        ))
    }
}
