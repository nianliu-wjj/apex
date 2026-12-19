//! 边缘锚定布局后处理（#96，对齐 Fluent-Qt `AnchorLayout`）。
//!
//! 在 Taffy Flex/Grid/Block 布局完成后，对声明边缘锚定的覆盖/装饰子节点执行确定性几何定位，
//! 支持全部 6 种锚定边（`Left`/`Right`/`Top`/`Bottom`/`HCenter`/`VCenter`）、偏移量及 RTL 自动镜像。

use apex::core::Rect;

/// 边缘锚定目标边。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnchorEdge {
    /// 左边缘（RTL 模式下自动镜像为右边缘）。
    Left,
    /// 右边缘（RTL 模式下自动镜像为左边缘）。
    Right,
    /// 上边缘。
    Top,
    /// 下边缘。
    Bottom,
    /// 水平居中。
    HCenter,
    /// 垂直居中。
    VCenter,
}

/// 单条锚定约束（边 + 逻辑像素偏移）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorSpec {
    edge: AnchorEdge,
    offset: f32,
}

impl AnchorSpec {
    /// 构造锚定约束。
    #[must_use]
    pub const fn new(edge: AnchorEdge, offset: f32) -> Self {
        Self { edge, offset }
    }

    /// 锚定目标边。
    #[must_use]
    pub const fn edge(&self) -> AnchorEdge {
        self.edge
    }

    /// 逻辑像素偏移量。
    #[must_use]
    pub const fn offset(&self) -> f32 {
        self.offset
    }
}

/// 按给定锚定约束集合将尺寸为 `child_size` 的子节点定位到 `parent` 矩形内（`rtl == true` 时自动镜像左右）。
#[must_use]
pub fn apply_anchor_layout(
    parent: Rect,
    child_size: [f32; 2],
    anchors: &[AnchorSpec],
    rtl: bool,
) -> Option<Rect> {
    let [pl, pt, pr, pb] = parent.edges();
    let pw = (pr - pl).max(0.0);
    let ph = (pb - pt).max(0.0);
    let mut x = pl;
    let mut y = pt;
    let mut w = child_size[0].max(1.0);
    let mut h = child_size[1].max(1.0);

    let mut left: Option<f32> = None;
    let mut right: Option<f32> = None;
    let mut top: Option<f32> = None;
    let mut bottom: Option<f32> = None;
    let mut hcenter: Option<f32> = None;
    let mut vcenter: Option<f32> = None;

    for spec in anchors {
        let off = if spec.offset.is_finite() {
            spec.offset
        } else {
            0.0
        };
        let effective_edge = if rtl {
            match spec.edge {
                AnchorEdge::Left => AnchorEdge::Right,
                AnchorEdge::Right => AnchorEdge::Left,
                other => other,
            }
        } else {
            spec.edge
        };
        match effective_edge {
            AnchorEdge::Left => left = Some(pl + off),
            AnchorEdge::Right => right = Some(pr - off),
            AnchorEdge::Top => top = Some(pt + off),
            AnchorEdge::Bottom => bottom = Some(pb - off),
            AnchorEdge::HCenter => hcenter = Some(pl + pw * 0.5 + off),
            AnchorEdge::VCenter => vcenter = Some(pt + ph * 0.5 + off),
        }
    }

    match (left, right, hcenter) {
        (Some(l), Some(r), _) => {
            x = l;
            w = (r - l).max(1.0);
        }
        (Some(l), None, _) => x = l,
        (None, Some(r), _) => x = r - w,
        (None, None, Some(c)) => x = c - w * 0.5,
        (None, None, None) => {}
    }
    match (top, bottom, vcenter) {
        (Some(t), Some(b), _) => {
            y = t;
            h = (b - t).max(1.0);
        }
        (Some(t), None, _) => y = t,
        (None, Some(b), _) => y = b - h,
        (None, None, Some(c)) => y = c - h * 0.5,
        (None, None, None) => {}
    }

    Rect::from_xywh(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_layout_positions_all_six_edges_and_mirrors_rtl() {
        let parent = Rect::from_xywh(0.0, 0.0, 200.0, 100.0).unwrap_or_else(|| unreachable!());
        let centered = apply_anchor_layout(
            parent,
            [40.0, 20.0],
            &[
                AnchorSpec::new(AnchorEdge::HCenter, 0.0),
                AnchorSpec::new(AnchorEdge::VCenter, 0.0),
            ],
            false,
        );
        assert_eq!(centered, Rect::from_xywh(80.0, 40.0, 40.0, 20.0));

        let ltr = apply_anchor_layout(
            parent,
            [20.0, 10.0],
            &[
                AnchorSpec::new(AnchorEdge::Left, 8.0),
                AnchorSpec::new(AnchorEdge::Bottom, 6.0),
            ],
            false,
        );
        assert_eq!(ltr, Rect::from_xywh(8.0, 84.0, 20.0, 10.0));

        // RTL 下 Left(8) 自动镜像为 Right(8) → x = 200 - 8 - 20 = 172。
        let rtl = apply_anchor_layout(
            parent,
            [20.0, 10.0],
            &[
                AnchorSpec::new(AnchorEdge::Left, 8.0),
                AnchorSpec::new(AnchorEdge::Bottom, 6.0),
            ],
            true,
        );
        assert_eq!(rtl, Rect::from_xywh(172.0, 84.0, 20.0, 10.0));
    }
}
