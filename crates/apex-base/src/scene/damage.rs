//! 16x16 tile-aligned partial damage tracking (<= 3 rects with full-redraw fallback) and
//! dual-boundary invalidation flags (`docs/APEX.md` §5.2, §9.4.5, §9.11.1).

use crate::core::Rect;

const TILE_SIZE: f32 = 16.0;
const MAX_DAMAGE_RECTS: usize = 3;

/// Per-node invalidation bitmask separating Style, Layout, Transform, Paint, and child bubbling.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DirtyFlags(u8);

impl DirtyFlags {
    /// No invalidation flags set.
    pub const NONE: Self = Self(0);
    /// Visual/style tokens changed.
    pub const STYLE: Self = Self(1 << 0);
    /// Geometric layout constraints or content size changed.
    pub const LAYOUT: Self = Self(1 << 1);
    /// Local transform or scroll offset changed (no relayout required).
    pub const TRANSFORM: Self = Self(1 << 2);
    /// Visual paint appearance changed (color/opacity/border).
    pub const PAINT: Self = Self(1 << 3);
    /// At least one descendant requires relayout.
    pub const CHILD_NEEDS_LAYOUT: Self = Self(1 << 4);
    /// At least one descendant requires repaint.
    pub const CHILD_NEEDS_PAINT: Self = Self(1 << 5);

    /// Combines two flag sets.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns true if all bits in `other` are present in `self`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns true when no dirty bits are set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Dual-boundary descriptor controlling where layout and paint invalidation stop bubbling.
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct DirtyBoundary {
    is_relayout_boundary: bool,
    is_repaint_boundary: bool,
}

/// Partial redraw damage region aligning rects to 16x16 logical tiles with 3-sigma shadow
/// expansion and a strict 3-rectangle budget before promoting to full redraw.
#[derive(Debug, Default, Clone)]
pub struct DamageTracker {
    rects: Vec<Rect>,
    full_redraw: bool,
}

impl DamageTracker {
    /// Records an invalidation from `old_bounds` to `new_bounds`, expanding by `3.0 * shadow_radius`
    /// and snapping edges outward to 16x16 logical pixel tiles.
    pub fn record_change(
        &mut self,
        old_bounds: Option<Rect>,
        new_bounds: Option<Rect>,
        shadow_radius: f32,
    ) {
        if self.full_redraw {
            return;
        }
        let expand = if shadow_radius.is_finite() && shadow_radius > 0.0 {
            shadow_radius * 3.0
        } else {
            0.0
        };
        let combined = match (old_bounds, new_bounds) {
            (Some(a), Some(b)) => union_rect(a, b),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let Some(rect) = combined else {
            return;
        };
        let [l, t, r, b] = rect.edges();
        // 向外扩充 3σ 阴影半径并对齐到 16×16 瓦片网格，减少局部重绘锯齿与碎片。
        let aligned = Rect::from_edges(
            ((l - expand) / TILE_SIZE).floor() * TILE_SIZE,
            ((t - expand) / TILE_SIZE).floor() * TILE_SIZE,
            ((r + expand) / TILE_SIZE).ceil() * TILE_SIZE,
            ((b + expand) / TILE_SIZE).ceil() * TILE_SIZE,
        );
        let Some(tile_rect) = aligned else {
            return;
        };
        self.push_rect(tile_rect);
    }

    /// Marks the entire viewport for full redraw.
    pub fn mark_full(&mut self) {
        self.full_redraw = true;
        self.rects.clear();
    }

    /// Clears accumulated damage at frame end.
    pub fn clear(&mut self) {
        self.full_redraw = false;
        self.rects.clear();
    }

    /// Returns true if a full redraw was explicitly requested (scene reset, extent change, ...).
    ///
    /// Partial-damage overflow no longer forces a full redraw: rects are coalesced into a
    /// conservative bounding rectangle instead, which keeps large animated scenes on the
    /// damaged-region path without losing correctness.
    #[must_use]
    pub const fn is_full_redraw(&self) -> bool {
        self.full_redraw
    }

    /// Returns up to 3 tile-aligned dirty rectangles when not in full-redraw mode.
    #[must_use]
    pub fn rects(&self) -> &[Rect] {
        &self.rects
    }

    /// Returns the total count of 16x16 logical tiles covered by accumulated partial damage rects.
    #[must_use]
    pub fn tile_count(&self) -> usize {
        self.rects
            .iter()
            .map(|r| {
                let [w, h] = r.size();
                let cols = (w / TILE_SIZE).ceil().max(0.0) as usize;
                let rows = (h / TILE_SIZE).ceil().max(0.0) as usize;
                cols.saturating_mul(rows)
            })
            .sum()
    }

    /// Returns the total physical pixel area covered by accumulated partial damage rects at `scale`.
    #[must_use]
    pub fn dirty_pixel_area(&self, scale: f32) -> f64 {
        let s = if scale.is_finite() && scale > 0.0 {
            f64::from(scale)
        } else {
            1.0
        };
        self.rects.iter().map(|r| f64::from(r.area()) * s * s).sum()
    }

    /// 当已请求全帧重绘或脏区像素总面积占视口面积达到 `ratio`（如 `0.55`）时返回 `true`，
    /// 指示光栅器直接提升为整帧绘制以避开多块局部重绘开销（`cpui.render.partial-threshold`）。
    #[must_use]
    pub fn exceeds_threshold(
        &self,
        viewport: crate::core::PhysicalSize,
        scale: f32,
        ratio: f64,
    ) -> bool {
        if self.full_redraw {
            return true;
        }
        let vp_area = f64::from(*viewport.width()) * f64::from(*viewport.height());
        if vp_area <= 0.0 || !ratio.is_finite() || ratio <= 0.0 {
            return true;
        }
        self.dirty_pixel_area(scale) >= vp_area * ratio.clamp(0.0, 1.0)
    }

    fn push_rect(&mut self, incoming: Rect) {
        // 已有单块伤害矩形完全覆盖新矩形时直接返回（滚动等大面积重绘的稳态路径）。
        if self.rects.len() == 1 {
            let [el, et, er, eb] = self.rects[0].edges();
            let [il, it, ir, ib] = incoming.edges();
            if il >= el && it >= et && ir <= er && ib <= eb {
                return;
            }
        }
        // 先尝试与已有相交矩形合并，避免重复光栅重叠瓦片。
        for existing in &mut self.rects {
            if existing.intersect(incoming).is_some()
                && let Some(merged) = union_rect(*existing, incoming)
            {
                *existing = merged;
                return;
            }
        }
        if self.rects.len() >= MAX_DAMAGE_RECTS {
            // Over-invalidate into one bounding rectangle instead of escalating to a full
            // redraw; every changed pixel stays covered, and animated grids keep partial present.
            let mut merged = incoming;
            for existing in self.rects.drain(..) {
                if let Some(union) = union_rect(existing, merged) {
                    merged = union;
                }
            }
            self.rects.push(merged);
        } else {
            self.rects.push(incoming);
        }
    }
}

fn union_rect(a: Rect, b: Rect) -> Option<Rect> {
    let ae = a.edges();
    let be = b.edges();
    Rect::from_edges(
        ae[0].min(be[0]),
        ae[1].min(be[1]),
        ae[2].max(be[2]),
        ae[3].max(be[3]),
    )
}
