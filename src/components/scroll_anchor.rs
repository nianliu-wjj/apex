//! 滚动锚点补偿、惯性滚动物理引擎与 2D 旋转变换逆命中映射（§8.5 / §8.8 / §8.9）。

use std::rc::Rc;

use apex::core::Point;

/// 滚动锚点：在列表/流式内容上方插入或删除项目前后保持视口视觉稳定不跳动（§8.9）。
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollAnchor {
    key: Option<Rc<str>>,
    offset_from_viewport_top: f32,
}

impl ScrollAnchor {
    /// 捕获指定锚点元素当前距离视口顶部的偏移量。
    #[must_use]
    pub fn capture(key: Option<Rc<str>>, element_top: f32, scroll_offset: f32) -> Self {
        Self {
            key,
            offset_from_viewport_top: element_top - scroll_offset,
        }
    }

    /// 内容变更重新布局后，根据锚点的新纵向位置计算补偿后的目标 `scroll_offset`。
    #[must_use]
    pub fn compensated_scroll_offset(&self, new_element_top: f32) -> f32 {
        (new_element_top - self.offset_from_viewport_top).max(0.0)
    }

    /// 锚点稳定键。
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }
}

/// 触控板惯性 + 滚轮平滑物理引擎（`reduced_motion == true` 时立即归零，§8.5）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollPhysics {
    velocity: f32,
    friction: f32,
}

impl Default for ScrollPhysics {
    fn default() -> Self {
        Self::new(0.92)
    }
}

impl ScrollPhysics {
    /// 以每 60Hz 帧衰减系数（默认 `0.92`）创建惯性物理器。
    #[must_use]
    pub fn new(friction: f32) -> Self {
        Self {
            velocity: 0.0,
            friction: friction.clamp(0.5, 0.99),
        }
    }

    /// 推进一帧；返回本帧应叠加的逻辑像素增量；速度衰减至阈值以下返回 `None`（空闲 0 帧）。
    pub fn step(&mut self, dt_secs: f32, wheel_delta: f32, reduced_motion: bool) -> Option<f32> {
        let dt = dt_secs.clamp(1.0 / 240.0, 0.1);
        if reduced_motion {
            self.velocity = 0.0;
            return (wheel_delta.abs() > f32::EPSILON).then_some(wheel_delta);
        }
        if wheel_delta.abs() > f32::EPSILON {
            self.velocity = wheel_delta / dt;
            return Some(wheel_delta);
        }
        if self.velocity.abs() < 8.0 {
            self.velocity = 0.0;
            return None;
        }
        let delta = self.velocity * dt;
        self.velocity *= self.friction.powf(dt * 60.0);
        Some(delta)
    }

    /// 当前速度（逻辑像素/秒）。
    #[must_use]
    pub const fn velocity(&self) -> f32 {
        self.velocity
    }
}

/// 节点 2D 组合变换（平移 + 缩放 + 旋转）与逆变换命中测试（§8.8）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeTransform {
    translate: [f32; 2],
    scale: [f32; 2],
    rotate_radians: f32,
}

impl Default for NodeTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl NodeTransform {
    /// 单位变换。
    pub const IDENTITY: Self = Self {
        translate: [0.0, 0.0],
        scale: [1.0, 1.0],
        rotate_radians: 0.0,
    };

    /// 构造 2D 节点变换。
    #[must_use]
    pub const fn new(translate: [f32; 2], scale: [f32; 2], rotate_radians: f32) -> Self {
        Self {
            translate,
            scale,
            rotate_radians,
        }
    }

    /// 将屏幕空间指针点经逆变换映射回节点局部布局空间（用于旋转/缩放后的精确命中测试）。
    #[must_use]
    pub fn inverse_point(&self, point: Point) -> Option<Point> {
        if self.scale[0].abs() < 1e-6 || self.scale[1].abs() < 1e-6 {
            return None;
        }
        let (sin, cos) = self.rotate_radians.sin_cos();
        let dx = *point.x() as f32 - self.translate[0];
        let dy = *point.y() as f32 - self.translate[1];
        // 先逆旋转，再逆缩放。
        let rx = (dx * cos + dy * sin) / self.scale[0];
        let ry = (-dx * sin + dy * cos) / self.scale[1];
        if rx.is_finite() && ry.is_finite() {
            Some(Point::new(f64::from(rx), f64::from(ry)))
        } else {
            None
        }
    }

    /// 平移分量。
    #[must_use]
    pub const fn translate(&self) -> [f32; 2] {
        self.translate
    }

    /// 缩放分量。
    #[must_use]
    pub const fn scale(&self) -> [f32; 2] {
        self.scale
    }

    /// 旋转弧度。
    #[must_use]
    pub const fn rotate_radians(&self) -> f32 {
        self.rotate_radians
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_anchor_physics_and_rotated_inverse_hit_test_work() {
        let anchor = ScrollAnchor::capture(Some(Rc::from("row-50")), 500.0, 420.0);
        // 上方插入 120px 新内容后，元素移到 620px，滚动补偿应将偏移调至 540px。
        assert!((anchor.compensated_scroll_offset(620.0) - 540.0).abs() < 1e-4);

        let mut phys = ScrollPhysics::default();
        assert_eq!(phys.step(1.0 / 60.0, 24.0, false), Some(24.0));
        assert!(phys.step(1.0 / 60.0, 0.0, false).is_some());
        assert_eq!(phys.step(1.0 / 60.0, 0.0, true), None);

        // 绕原点顺时针旋转 90° 后，(0, 10) 逆映射回局部 (10, 0)。
        let t = NodeTransform::new([0.0, 0.0], [1.0, 1.0], std::f32::consts::FRAC_PI_2);
        let local = t
            .inverse_point(Point::new(0.0, 10.0))
            .unwrap_or_else(|| unreachable!());
        assert!((*local.x() - 10.0).abs() < 1e-4);
        assert!(local.y().abs() < 1e-4);
    }
}
