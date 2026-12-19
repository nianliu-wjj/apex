//! Tailwind/UnoCSS `transform` utilities: translate / scale about the element center.
//!
//! 限制：变换只作用于该节点自身绘制的图元（背景、边框、文字字形、图片），
//! 不移动子节点布局；命中测试仍使用布局盒（CSS 视觉变换的近似）。
//! `rotate` 尚未接线（需要四边形旋转与损伤盒扩展）。

use apex::core::Rect;

/// One axis translation: absolute pixels plus a fraction of the element size.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct AxisShift {
    /// Absolute offset in logical pixels.
    px: f32,
    /// Offset as a fraction of the element's own width/height (e.g. `-translate-x-1/2` = -0.5).
    fraction: f32,
}

impl AxisShift {
    /// Absolute offset in logical pixels.
    #[must_use]
    pub const fn px(self) -> f32 {
        self.px
    }

    /// Offset as a fraction of the element's own width/height.
    #[must_use]
    pub const fn fraction(self) -> f32 {
        self.fraction
    }

    /// 用绝对像素与尺寸比例构造。
    #[must_use]
    pub const fn new(px: f32, fraction: f32) -> Self {
        Self { px, fraction }
    }
}

/// One parsed transform utility contribution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransformOp {
    /// `translate-x-*` / `translate-y-*`.
    Translate {
        /// `0` = x axis, `1` = y axis.
        axis: usize,
        /// Parsed shift.
        shift: AxisShift,
    },
    /// `scale-*` (both axes) or `scale-x-*` / `scale-y-*`.
    Scale {
        /// `None` scales both axes.
        axis: Option<usize>,
        /// Multiplier (`1.0` neutral).
        factor: f32,
    },
    /// `rotate-*` / `-rotate-*`（顺时针角度，单位度）。
    Rotate {
        /// 顺时针旋转角度（度）。
        degrees: f32,
    },
}

/// Accumulated transform for one element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformSpec {
    translate: [AxisShift; 2],
    scale: [f32; 2],
    rotate_deg: f32,
}

impl Default for TransformSpec {
    fn default() -> Self {
        Self {
            translate: [AxisShift::default(); 2],
            scale: [1.0; 2],
            rotate_deg: 0.0,
        }
    }
}

impl TransformSpec {
    /// Merges one utility contribution.
    pub fn apply_op(&mut self, op: TransformOp) {
        match op {
            TransformOp::Translate { axis, shift } => self.translate[axis] = shift,
            TransformOp::Scale { axis, factor } => match axis {
                Some(axis) => self.scale[axis] = factor,
                None => self.scale = [factor; 2],
            },
            TransformOp::Rotate { degrees } => {
                if degrees.is_finite() {
                    self.rotate_deg = degrees;
                }
            }
        }
    }

    /// 返回当前旋转角度（度）。
    #[must_use]
    pub const fn rotate_deg(&self) -> f32 {
        self.rotate_deg
    }

    /// Whether the transform is a no-op.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        self.translate
            .iter()
            .all(|shift| shift.px == 0.0 && shift.fraction == 0.0)
            && self.scale == [1.0; 2]
            && self.rotate_deg == 0.0
    }

    /// Maps `rect` with the transform anchored at the center of `bounds`.
    ///
    /// Returns `None` when the scaled size collapses or is non-finite.
    #[must_use]
    pub fn map_rect(&self, bounds: Rect, rect: Rect) -> Option<Rect> {
        if self.is_identity() {
            return Some(rect);
        }
        let [w, h] = bounds.size();
        let [bl, bt, br, bb] = bounds.edges();
        let (cx, cy) = ((bl + br) * 0.5, (bt + bb) * 0.5);
        let [left, top, right, bottom] = rect.edges();
        let (rx, ry) = ((left + right) * 0.5, (top + bottom) * 0.5);
        let scale = [self.scale[0], self.scale[1]];
        if !scale.iter().all(|v| v.is_finite()) {
            return None;
        }
        let translate = [
            self.translate[0].px + self.translate[0].fraction * w,
            self.translate[1].px + self.translate[1].fraction * h,
        ];
        let nx = cx + (rx - cx) * scale[0] + translate[0];
        let ny = cy + (ry - cy) * scale[1] + translate[1];
        let sw = (right - left) * scale[0].abs();
        let sh = (bottom - top) * scale[1].abs();
        // 旋转时按 AABB 外接包围盒扩展，避免损伤区和裁剪截断旋转角。
        let (width, height) = if self.rotate_deg != 0.0 {
            let rad = self.rotate_deg.to_radians();
            let c = rad.cos().abs();
            let s = rad.sin().abs();
            (sw * c + sh * s, sw * s + sh * c)
        } else {
            (sw, sh)
        };
        Rect::from_xywh(nx - width * 0.5, ny - height * 0.5, width, height)
    }

    /// Resolved components relative to `bounds`: translation in pixels and scale.
    #[must_use]
    pub fn components(&self, bounds: Rect) -> ([f32; 2], [f32; 2]) {
        let [w, h] = bounds.size();
        (
            [
                self.translate[0].px + self.translate[0].fraction * w,
                self.translate[1].px + self.translate[1].fraction * h,
            ],
            self.scale,
        )
    }

    /// 只取像素部分的位移与缩放（不解析分数位移）。
    ///
    /// 用于类名解析阶段：此时还没有元素尺寸，分数位移无法换算。
    #[must_use]
    pub fn pixel_components(&self) -> ([f32; 2], [f32; 2]) {
        ([self.translate[0].px(), self.translate[1].px()], self.scale)
    }

    /// Builds a transform from already-resolved pixel translation and scale.
    #[must_use]
    pub const fn from_px(translate: [f32; 2], scale: [f32; 2]) -> Self {
        Self {
            translate: [
                AxisShift::new(translate[0], 0.0),
                AxisShift::new(translate[1], 0.0),
            ],
            scale,
            rotate_deg: 0.0,
        }
    }

    /// Uniform factor used to scale corner radii and feather distances.
    #[must_use]
    pub fn radius_factor(&self) -> f32 {
        self.scale[0].abs().min(self.scale[1].abs())
    }

    /// Average factor used to scale glyph content.
    #[must_use]
    pub fn glyph_factor(&self) -> f32 {
        self.scale[0].abs().min(self.scale[1].abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translate_and_scale_map_about_the_element_center() -> Result<(), Box<dyn std::error::Error>>
    {
        let bounds = Rect::from_xywh(0.0, 0.0, 100.0, 50.0).ok_or("bounds")?;
        let rect = Rect::from_xywh(10.0, 10.0, 20.0, 20.0).ok_or("rect")?;
        let mut spec = TransformSpec::default();
        assert!(spec.is_identity());
        assert_eq!(spec.map_rect(bounds, rect), Some(rect));

        spec.apply_op(TransformOp::Translate {
            axis: 0,
            shift: AxisShift::new(8.0, 0.0),
        });
        let shifted = spec.map_rect(bounds, rect).ok_or("shifted")?;
        assert_eq!(shifted.edges(), [18.0, 10.0, 38.0, 30.0]);

        let mut spec = TransformSpec::default();
        spec.apply_op(TransformOp::Scale {
            axis: None,
            factor: 2.0,
        });
        let scaled = spec.map_rect(bounds, rect).ok_or("scaled")?;
        // 中心 (20,20) 相对元素中心 (50,25) 放大两倍。
        assert_eq!(scaled.edges(), [-30.0, -5.0, 10.0, 35.0]);
        assert!((spec.radius_factor() - 2.0).abs() < 1e-6);

        let mut spec = TransformSpec::default();
        spec.apply_op(TransformOp::Translate {
            axis: 0,
            shift: AxisShift::new(0.0, -0.5),
        });
        let centered = spec.map_rect(bounds, rect).ok_or("centered")?;
        assert_eq!(centered.edges()[0], -40.0);
        Ok(())
    }

    #[test]
    fn axis_shift_accessors_expose_resolved_components() {
        let shift = AxisShift::new(12.0, -0.25);
        assert!((shift.px() - 12.0).abs() < f32::EPSILON);
        assert!((shift.fraction() + 0.25).abs() < f32::EPSILON);
        let default = AxisShift::default();
        assert!((default.px()).abs() < f32::EPSILON);
        assert!((default.fraction()).abs() < f32::EPSILON);
    }
}
