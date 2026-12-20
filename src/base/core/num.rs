//! 泛型数值抽象 [`Num`]（对齐 `cpui.core-widgets.num-trait`），供滑块、数值框、图表与步进器统一复用。

/// 统一有限数值抽象，支持浮点与有/无符号整数在滑块、步进器与动画插值中无缝共享逻辑。
pub trait Num: Copy + PartialOrd + 'static {
    /// 转换为 `f64` 用于归一化比例计算与插值。
    fn to_f64(self) -> f64;
    /// 从 `f64` 转换回目标数值类型（整数四舍五入并饱和钳制）。
    fn from_f64(value: f64) -> Self;
    /// 钳制到 `[min, max]` 闭区间。
    fn clamp_range(self, min: Self, max: Self) -> Self {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        if self < lo {
            lo
        } else if self > hi {
            hi
        } else {
            self
        }
    }
    /// 归一化到 `0.0..=1.0`。
    fn normalize(self, min: Self, max: Self) -> f64 {
        let lo = min.to_f64();
        let hi = max.to_f64();
        let span = hi - lo;
        if !span.is_finite() || span <= 0.0 {
            0.0
        } else {
            ((self.to_f64() - lo) / span).clamp(0.0, 1.0)
        }
    }
    /// 由归一化比例 `t ∈ [0.0, 1.0]` 反算数值。
    fn from_normalized(t: f64, min: Self, max: Self) -> Self {
        let clamped = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self::from_f64(min.to_f64() + (max.to_f64() - min.to_f64()) * clamped)
    }
}

impl Num for f32 {
    fn to_f64(self) -> f64 {
        f64::from(self)
    }
    fn from_f64(value: f64) -> Self {
        value as Self
    }
}

impl Num for f64 {
    fn to_f64(self) -> f64 {
        self
    }
    fn from_f64(value: f64) -> Self {
        value
    }
}

impl Num for i32 {
    fn to_f64(self) -> f64 {
        f64::from(self)
    }
    fn from_f64(value: f64) -> Self {
        value
            .round()
            .clamp(f64::from(Self::MIN), f64::from(Self::MAX)) as Self
    }
}

impl Num for i64 {
    fn to_f64(self) -> f64 {
        self as f64
    }
    fn from_f64(value: f64) -> Self {
        value.round().clamp(Self::MIN as f64, Self::MAX as f64) as Self
    }
}

impl Num for u32 {
    fn to_f64(self) -> f64 {
        f64::from(self)
    }
    fn from_f64(value: f64) -> Self {
        value.round().clamp(0.0, f64::from(Self::MAX)) as Self
    }
}

impl Num for usize {
    fn to_f64(self) -> f64 {
        self as f64
    }
    fn from_f64(value: f64) -> Self {
        value.round().clamp(0.0, Self::MAX as f64) as Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn num_trait_normalizes_and_roundtrips_integers_and_floats() {
        assert!((50i32.normalize(0, 100) - 0.5).abs() < 1e-6);
        assert_eq!(i32::from_normalized(0.75, 0, 100), 75);
        assert!((f32::from_normalized(0.25, 10.0, 30.0) - 15.0).abs() < 1e-5);
        assert_eq!(150u32.clamp_range(0, 100), 100);
    }
}
