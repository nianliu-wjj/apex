//! `position: sticky` 的偏移计算。
//!
//! CSS 的 sticky 不是布局属性而是**滚动时的视觉约束**：元素在正常流里占位，但当它
//! 要滚出滚动容器的可视区上边界时，被「贴」在距边界 `inset` 处。Taffy 只提供
//! `Position::Sticky` 的语义占位，并明确说明偏移由调用方在知道滚动位置后应用。
//!
//! 本模块就是那一层计算：给定元素在滚动内容坐标系里的矩形、滚动容器的可视矩形、
//! 以及上/左 inset，返回需要施加的平移量。
//!
//! 边界条件（与浏览器一致）：
//!
//! - 元素滚到可视区下方之外时不再贴顶，随内容继续上移；
//! - 元素不能超出其**包含块**（这里用可视矩形近似，因为 Apex 的滚动容器就是包含块）；
//! - 负 inset 合法（允许贴上边界外侧），但平移量仍受包含块约束。

use apex::core::Rect;

/// 一个轴向的 sticky 约束。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct StickyAxis {
    /// 距可视区起始边的距离（逻辑像素）。负值允许贴到边界外。
    inset: f32,
    /// 是否启用该轴。
    enabled: bool,
}

impl StickyAxis {
    /// 启用该轴并给定 inset。
    #[must_use]
    pub fn new(inset: f32) -> Self {
        Self {
            inset: if inset.is_finite() { inset } else { 0.0 },
            enabled: true,
        }
    }

    /// 是否启用。
    #[must_use]
    pub const fn is_enabled(self) -> bool {
        self.enabled
    }

    /// inset 值。
    #[must_use]
    pub const fn inset(self) -> f32 {
        self.inset
    }
}

/// 一次 sticky 计算的结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickyRect {
    /// 需要施加的平移量（逻辑像素，加到元素的绘制位置上）。
    translation: [f32; 2],
    /// 是否处于「贴住」状态（用于绘制阴影/分隔线等附着反馈）。
    sticking: bool,
}

impl StickyRect {
    /// 平移量。
    #[must_use]
    pub const fn translation(self) -> [f32; 2] {
        self.translation
    }

    /// 是否处于贴住状态。
    #[must_use]
    pub const fn is_sticking(self) -> bool {
        self.sticking
    }
}

/// 计算一个 sticky 元素在给定可视区里的平移。
///
/// - `rect`：元素在**滚动内容坐标系**中的矩形（未应用滚动偏移）。
/// - `viewport`：滚动容器的可视矩形，同样在内容坐标系里（即已扣除滚动偏移后，
///   内容可见的区间）。
/// - `top` / `left`：两个轴的约束；未启用则该轴不平移。
///
/// 返回的平移量已经过包含块夹取：元素不会越过可视区末端，也不会反向移出内容。
#[must_use]
pub fn sticky_translation(
    rect: Rect,
    viewport: Rect,
    top: StickyAxis,
    left: StickyAxis,
) -> StickyRect {
    let [rl, rt, rr, rb] = rect.edges();
    let [vl, vt, vr, vb] = viewport.edges();
    let mut translation = [0.0_f32; 2];
    let mut sticking = false;

    if top.is_enabled() {
        let target_top = vt + top.inset();
        // 元素顶端已高于贴附线：需要向下平移补足。
        if rt < target_top {
            let shift = target_top - rt;
            // 但不能把元素推出可视区底边，也不能超过其包含块末端。
            let max_shift = (vb - rb).max(0.0);
            let shift = shift.min(max_shift);
            if shift > 0.0 {
                translation[1] = shift;
                sticking = true;
            }
        }
    }

    if left.is_enabled() {
        let target_left = vl + left.inset();
        if rl < target_left {
            let shift = target_left - rl;
            let max_shift = (vr - rr).max(0.0);
            let shift = shift.min(max_shift);
            if shift > 0.0 {
                translation[0] = shift;
                sticking = true;
            }
        }
    }

    StickyRect {
        translation,
        sticking,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Result<Rect, &'static str> {
        Rect::from_xywh(x, y, w, h).ok_or("rect")
    }

    fn viewport() -> Result<Rect, &'static str> {
        // 可视区在内容坐标系中：y 从 100 到 400。
        Rect::from_xywh(0.0, 100.0, 300.0, 300.0).ok_or("viewport")
    }

    #[test]
    fn no_translation_when_element_is_below_the_stick_line() -> Result<(), &'static str> {
        let element = rect(0.0, 200.0, 300.0, 40.0)?;
        let view = viewport()?;
        let result = sticky_translation(element, view, StickyAxis::new(0.0), StickyAxis::default());
        assert_eq!(result.translation(), [0.0, 0.0]);
        assert!(!result.is_sticking());
        Ok(())
    }

    #[test]
    fn element_above_the_stick_line_is_pushed_down() -> Result<(), &'static str> {
        // 可视区顶 100、inset 8 → 贴附线 108。元素顶 90 在贴附线之上，需下移 18。
        let element = rect(0.0, 90.0, 300.0, 40.0)?;
        let view = viewport()?;
        let result = sticky_translation(element, view, StickyAxis::new(8.0), StickyAxis::default());
        assert!((result.translation()[1] - 18.0).abs() < 0.01);
        assert!(result.is_sticking());
        Ok(())
    }

    #[test]
    fn element_below_the_stick_line_is_untouched() -> Result<(), &'static str> {
        // 元素顶 120 已在贴附线 108 之下：不该平移。
        let element = rect(0.0, 120.0, 300.0, 40.0)?;
        let view = viewport()?;
        let result = sticky_translation(element, view, StickyAxis::new(8.0), StickyAxis::default());
        assert_eq!(result.translation(), [0.0, 0.0]);
        assert!(!result.is_sticking());
        Ok(())
    }

    #[test]
    fn translation_is_capped_by_the_viewport_end() -> Result<(), &'static str> {
        // 贴附线 100+50=150，元素顶 90 → 想移 60；但元素底 90+280=370，
        // 可视区底 400，最多只能再移 30。
        let element = rect(0.0, 90.0, 300.0, 280.0)?;
        let view = viewport()?;
        let result =
            sticky_translation(element, view, StickyAxis::new(50.0), StickyAxis::default());
        assert!((result.translation()[1] - 30.0).abs() < 0.01);
        Ok(())
    }

    #[test]
    fn disabled_axis_is_ignored() -> Result<(), &'static str> {
        let element = rect(120.0, 120.0, 40.0, 40.0)?;
        let view = viewport()?;
        let result =
            sticky_translation(element, view, StickyAxis::default(), StickyAxis::default());
        assert_eq!(result.translation(), [0.0, 0.0]);
        Ok(())
    }

    #[test]
    fn horizontal_sticky_works_symmetrically() -> Result<(), &'static str> {
        // 可视区左 0、inset 12 → 贴附线 12；元素左 10 在其之上，需右移 2。
        let element = rect(10.0, 200.0, 40.0, 40.0)?;
        let view = viewport()?;
        let result =
            sticky_translation(element, view, StickyAxis::default(), StickyAxis::new(12.0));
        assert!((result.translation()[0] - (0.0 + 12.0 - 10.0)).abs() < 0.01);
        assert!(result.is_sticking());
        Ok(())
    }

    #[test]
    fn non_finite_inset_falls_back_to_zero() {
        let axis = StickyAxis::new(f32::NAN);
        assert_eq!(axis.inset(), 0.0);
        assert!(axis.is_enabled());
    }
}
