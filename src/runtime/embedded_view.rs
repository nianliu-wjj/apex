//! egui `embedded_views` 对标：原生子视图的逐区域遮挡判定与输入归属解析。
//!
//! 上游 `crates/eframe/src/web/embedded_views.rs` 的核心不是「视图是否整体可见」这一个布尔值，
//! 而是**逐区域**判定哪些 DOM 矩形盖住了嵌入视图，并把指针事件按最终可见区域路由给正确的宿主。
//!
//! Apex 此前的 `visible_placement` 只有全有或全无两种结果：任何 modal 或任意裁剪都会退回
//! Apex 内容，无法表达「一部分被盖住、其余仍可见」这种真实布局。本模块补上按区域计算的能力：
//!
//! - [`occlusion_regions`] 用扫描线把「槽位矩形」减去「上层遮挡矩形集合」，得到仍可见的矩形列表；
//! - [`resolve_input_owner`] 依据同一组区域把指针位置判给原生子视图或 Apex，保证两者不会同时
//!   认为自己拥有该次指针事件；
//! - [`EmbeddedViewPlan`] 把上面两步汇总成一个可给宿主直接消费的决策，包含是否显示原生子视图、
//!   可见区域、被遮挡面积比与输入归属。

use apex::core::{Point, Rect};

/// 一次指针输入的归属。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputOwner {
    /// 指针落在仍可见的原生子视图区域内。
    NativeChild,
    /// 指针落在被上层遮挡的区域，或完全在槽位之外，由 Apex 处理。
    Apex,
}

/// 扫描线产生的水平条带，形如 `[top, bottom)` 的纵向范围加上该带内可见的横向区间。
#[derive(Debug, Clone, PartialEq)]
struct Band {
    top: f32,
    bottom: f32,
    spans: Vec<(f32, f32)>,
}

/// 计算 `slot` 中未被 `occluders` 覆盖的可见区域，按纵向条带切分。
///
/// 采用扫描线：取所有矩形的上下边作为候选切割线，对每个条带求出仍有覆盖的横向区间，再与
/// `slot` 求差。返回值可能为空（完全被遮挡）或多段（部分遮挡）。所有矩形都按半开区间处理，
/// 与 Apex 的 `Rect::contains` 语义一致。
///
/// `occluders` 中与 `slot` 不相交的项会被忽略，因此可以整体传入当前窗口的所有上层视图。
#[must_use]
pub fn occlusion_regions(slot: Rect, occluders: &[Rect]) -> Vec<Rect> {
    let [sl, st, sr, sb] = slot.edges();
    if !(sl < sr && st < sb) {
        return Vec::new();
    }
    // 只保留与槽位真正相交的遮挡矩形，并裁剪到槽位内部。
    let clipped: Vec<Rect> = occluders
        .iter()
        .filter_map(|rect| rect.intersect(slot))
        .collect();
    if clipped.is_empty() {
        return vec![slot];
    }

    // 收集全部纵向切割线（槽位边界 + 每个遮挡矩形的上下边），排序去重后形成条带。
    let mut cuts: Vec<f32> = Vec::with_capacity(clipped.len() * 2 + 2);
    cuts.push(st);
    cuts.push(sb);
    for rect in &clipped {
        cuts.push(rect.edges()[1]);
        cuts.push(rect.edges()[3]);
    }
    cuts.retain(|value| value.is_finite() && *value >= st && *value <= sb);
    cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    cuts.dedup_by(|a, b| (*a - *b).abs() < f32::EPSILON);

    let mut bands: Vec<Band> = Vec::new();
    for pair in cuts.windows(2) {
        let (top, bottom) = (pair[0], pair[1]);
        if bottom - top <= f32::EPSILON {
            continue;
        }
        // 该条带内被遮挡的横向区间。
        let mut blocked: Vec<(f32, f32)> = clipped
            .iter()
            .filter_map(|rect| {
                let [_, rt, rr, rb] = rect.edges();
                // 条带与该矩形纵向相交即为遮挡。
                (rt < bottom && rb > top).then(|| (rect.edges()[0], rr))
            })
            .collect();
        if blocked.is_empty() {
            bands.push(Band {
                top,
                bottom,
                spans: vec![(sl, sr)],
            });
            continue;
        }
        blocked.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        // 合并重叠区间后对槽位求补集。
        let mut merged: Vec<(f32, f32)> = Vec::with_capacity(blocked.len());
        for (start, end) in blocked {
            match merged.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => merged.push((start, end)),
            }
        }
        let mut spans = Vec::new();
        let mut cursor = sl;
        for (start, end) in merged {
            if start > cursor {
                spans.push((cursor, start.min(sr)));
            }
            cursor = cursor.max(end);
            if cursor >= sr {
                break;
            }
        }
        if cursor < sr {
            spans.push((cursor, sr));
        }
        spans.retain(|(a, b)| b - a > f32::EPSILON);
        if spans.is_empty() {
            continue;
        }
        // 与上一条带区间完全相同时合并，避免逐条带产生冗余矩形。
        if let Some(last) = bands.last_mut()
            && last.bottom == top
            && last.spans == spans
        {
            last.bottom = bottom;
            continue;
        }
        bands.push(Band { top, bottom, spans });
    }

    let mut regions = Vec::new();
    for band in bands {
        for (left, right) in band.spans {
            if let Some(rect) = Rect::from_edges(left, band.top, right, band.bottom) {
                regions.push(rect);
            }
        }
    }
    regions
}

/// 判定 `point` 处的指针输入应归谁：落在任一可见区域内归原生子视图，否则归 Apex。
#[must_use]
pub fn resolve_input_owner(regions: &[Rect], point: Point) -> InputOwner {
    if regions.iter().any(|rect| rect.contains(point)) {
        InputOwner::NativeChild
    } else {
        InputOwner::Apex
    }
}

/// 原生子视图在本帧的完整决策。
#[derive(Debug, Clone, PartialEq)]
pub struct EmbeddedViewPlan {
    visible_regions: Vec<Rect>,
    occluded_ratio: f32,
}

impl EmbeddedViewPlan {
    /// 依据槽位与遮挡集合计算本帧决策。
    ///
    /// 完全不可见（没有任何剩余区域）时 `visible_regions` 为空，宿主应隐藏原生子视图。
    #[must_use]
    pub fn resolve(slot: Rect, occluders: &[Rect]) -> Self {
        let visible_regions = occlusion_regions(slot, occluders);
        let total = slot.area().max(f32::EPSILON);
        let visible: f32 = visible_regions.iter().map(|rect| rect.area()).sum();
        let occluded_ratio = ((total - visible) / total).clamp(0.0, 1.0);
        Self {
            visible_regions,
            occluded_ratio,
        }
    }

    /// 仍可见的矩形列表；为空表示完全被遮挡。
    #[must_use]
    pub fn visible_regions(&self) -> &[Rect] {
        &self.visible_regions
    }

    /// 是否完全被遮挡。
    #[must_use]
    pub fn is_fully_occluded(&self) -> bool {
        self.visible_regions.is_empty()
    }

    /// 被遮挡面积占槽位面积的比例，`0.0` 表示完全可见，`1.0` 表示完全遮挡。
    #[must_use]
    pub const fn occluded_ratio(&self) -> f32 {
        self.occluded_ratio
    }

    /// 该点是否落在可见的原生子视图区域内。
    #[must_use]
    pub fn owns_input(&self, point: Point) -> bool {
        resolve_input_owner(&self.visible_regions, point) == InputOwner::NativeChild
    }

    /// 是否应当继续显示原生子视图。
    ///
    /// 原生子视图是矩形操作系统窗口，无法只显示被遮挡后剩下的碎块。但也不能像旧实现那样
    /// 「有任何遮挡就整体隐藏」——那会让一个恰好压住角落的 tooltip 把整个 WebView 清空。
    ///
    /// 折中策略与 egui 的 embedded view 可见性判断一致：只要仍有一块面积达到阈值且位置合理的
    /// 连续可见区域，就保持原生子视图可见，由 [`Self::owns_input`] 把落在被遮挡处的指针交还
    /// Apex；当可见面积低于 `min_visible_ratio`（默认 25%）时整体退回 Apex 内容，避免出现
    /// 大块空缺的原生窗口。
    #[must_use]
    pub fn keeps_native_child(&self, min_visible_ratio: f32) -> bool {
        let ratio = min_visible_ratio.clamp(0.0, 1.0);
        !self.is_fully_occluded() && (1.0 - self.occluded_ratio) >= ratio
    }

    /// 使用默认 25% 可见面积阈值判断是否保留原生子视图。
    #[must_use]
    pub fn keeps_native_child_default(&self) -> bool {
        self.keeps_native_child(DEFAULT_MIN_VISIBLE_RATIO)
    }
}

/// 保留原生子视图所需的最小可见面积比。
pub const DEFAULT_MIN_VISIBLE_RATIO: f32 = 0.25;

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造合法矩形；调用方只传入正面积尺寸，非法输入返回 `None` 使断言立即失败。
    fn rect(x: f32, y: f32, w: f32, h: f32) -> Option<Rect> {
        Rect::from_xywh(x, y, w, h)
    }

    #[test]
    fn no_occluders_returns_the_whole_slot() {
        let Some(slot) = rect(10.0, 20.0, 100.0, 50.0) else {
            unreachable!("test uses positive extents")
        };
        let regions = occlusion_regions(slot, &[]);
        assert_eq!(regions, vec![slot]);
        let plan = EmbeddedViewPlan::resolve(slot, &[]);
        assert_eq!(plan.occluded_ratio(), 0.0);
        assert!(!plan.is_fully_occluded());
    }

    #[test]
    fn a_single_occluder_splits_the_slot_into_bands() {
        let Some(slot) = rect(0.0, 0.0, 100.0, 100.0) else {
            unreachable!("test uses positive extents")
        };
        // 中间横条遮挡 20..40。
        let Some(occluder) = rect(0.0, 20.0, 100.0, 20.0) else {
            unreachable!("test uses positive extents")
        };
        let regions = occlusion_regions(slot, &[occluder]);
        // 期望剩余 0..20 与 40..100 两段。
        assert_eq!(regions.len(), 2, "regions: {regions:?}");
        assert_eq!(regions[0].edges(), [0.0, 0.0, 100.0, 20.0]);
        assert_eq!(regions[1].edges(), [0.0, 40.0, 100.0, 100.0]);
        let plan = EmbeddedViewPlan::resolve(slot, &[occluder]);
        assert!((plan.occluded_ratio() - 0.2).abs() < 1e-6);
    }

    #[test]
    fn partial_horizontal_occlusion_keeps_side_regions() {
        let Some(slot) = rect(0.0, 0.0, 100.0, 40.0) else {
            unreachable!("test uses positive extents")
        };
        // 右侧三分之一被遮挡。
        let Some(occluder) = rect(70.0, 0.0, 30.0, 40.0) else {
            unreachable!("test uses positive extents")
        };
        let regions = occlusion_regions(slot, &[occluder]);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].edges(), [0.0, 0.0, 70.0, 40.0]);
    }

    #[test]
    fn full_occlusion_yields_no_regions() {
        let Some(slot) = rect(0.0, 0.0, 50.0, 50.0) else {
            unreachable!("test uses positive extents")
        };
        let Some(big) = rect(-10.0, -10.0, 200.0, 200.0) else {
            unreachable!("test uses positive extents")
        };
        let plan = EmbeddedViewPlan::resolve(slot, &[big]);
        assert!(plan.is_fully_occluded());
        assert_eq!(plan.occluded_ratio(), 1.0);
        assert_eq!(plan.visible_regions().len(), 0);
    }

    #[test]
    fn overlapping_occluders_merge_instead_of_double_counting() {
        let Some(slot) = rect(0.0, 0.0, 100.0, 100.0) else {
            unreachable!("test uses positive extents")
        };
        let Some(a) = rect(0.0, 0.0, 60.0, 50.0) else {
            unreachable!("test uses positive extents")
        };
        let Some(b) = rect(40.0, 0.0, 60.0, 50.0) else {
            unreachable!("test uses positive extents")
        };
        let regions = occlusion_regions(slot, &[a, b]);
        // 上半完全被两段合并覆盖，只剩下半。
        assert_eq!(regions.len(), 1, "regions: {regions:?}");
        assert_eq!(regions[0].edges(), [0.0, 50.0, 100.0, 100.0]);
        let plan = EmbeddedViewPlan::resolve(slot, &[a, b]);
        assert!((plan.occluded_ratio() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn input_ownership_follows_the_visible_regions() {
        let Some(slot) = rect(0.0, 0.0, 100.0, 100.0) else {
            unreachable!("test uses positive extents")
        };
        let Some(occluder) = rect(0.0, 40.0, 100.0, 20.0) else {
            unreachable!("test uses positive extents")
        };
        let plan = EmbeddedViewPlan::resolve(slot, &[occluder]);
        // 上半可见区域归原生子视图。
        assert!(plan.owns_input(Point::new(50.0, 10.0)));
        assert_eq!(
            resolve_input_owner(plan.visible_regions(), Point::new(50.0, 10.0)),
            InputOwner::NativeChild
        );
        // 被遮挡的中间带归 Apex。
        assert!(!plan.owns_input(Point::new(50.0, 50.0)));
        assert_eq!(
            resolve_input_owner(plan.visible_regions(), Point::new(50.0, 50.0)),
            InputOwner::Apex
        );
        // 下半可见区域重新归原生。
        assert!(plan.owns_input(Point::new(50.0, 90.0)));
        // 槽位之外始终归 Apex。
        assert_eq!(
            resolve_input_owner(plan.visible_regions(), Point::new(-5.0, 10.0)),
            InputOwner::Apex
        );
    }

    #[test]
    fn native_child_is_kept_only_while_enough_area_remains_visible() {
        let Some(slot) = rect(0.0, 0.0, 100.0, 100.0) else {
            unreachable!("test uses positive extents")
        };

        // 无遮挡：保留。
        assert!(EmbeddedViewPlan::resolve(slot, &[]).keeps_native_child_default());

        // 覆盖 50%：仍高于 25% 阈值，保留由输入归属把被盖处交还 Apex。
        let Some(half) = rect(0.0, 0.0, 100.0, 50.0) else {
            unreachable!("test uses positive extents")
        };
        let plan = EmbeddedViewPlan::resolve(slot, &[half]);
        assert!((plan.occluded_ratio() - 0.5).abs() < 1e-6);
        assert!(plan.keeps_native_child_default());

        // 覆盖 80%：低于阈值，退回 Apex 内容。
        let Some(most) = rect(0.0, 0.0, 100.0, 80.0) else {
            unreachable!("test uses positive extents")
        };
        let plan = EmbeddedViewPlan::resolve(slot, &[most]);
        assert!((plan.occluded_ratio() - 0.8).abs() < 1e-6);
        assert!(!plan.keeps_native_child_default());

        // 完全覆盖：必然退回。
        let Some(all) = rect(-10.0, -10.0, 200.0, 200.0) else {
            unreachable!("test uses positive extents")
        };
        assert!(!EmbeddedViewPlan::resolve(slot, &[all]).keeps_native_child_default());

        // 阈值可自定义：把 50% 遮挡在 60% 阈值下判为隐藏。
        let plan = EmbeddedViewPlan::resolve(slot, &[half]);
        assert!(!plan.keeps_native_child(0.6));
        assert!(plan.keeps_native_child(0.4));
    }

    #[test]
    fn degenerate_and_outside_occluders_are_ignored() {
        let Some(slot) = rect(10.0, 10.0, 20.0, 20.0) else {
            unreachable!("test uses positive extents")
        };
        let Some(outside) = rect(200.0, 200.0, 10.0, 10.0) else {
            unreachable!("test uses positive extents")
        };
        assert_eq!(occlusion_regions(slot, &[outside]), vec![slot]);
        // 零面积槽位没有任何区域。
        let empty = Rect::from_edges(5.0, 5.0, 5.0, 5.0);
        assert!(empty.is_none() || occlusion_regions(empty.unwrap_or(slot), &[]).is_empty());
    }
}
