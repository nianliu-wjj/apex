//! 16x16 tile-aligned partial damage tracking (<= 3 rects with full-redraw fallback) and
//! dual-boundary invalidation flags (`docs/APEX.md` §5.2, §9.4.5, §9.11.1).

use apex_core::Rect;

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
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DirtyBoundary {
    /// When `true`, child layout changes stop here and ancestors only receive `CHILD_NEEDS_LAYOUT`.
    pub is_relayout_boundary: bool,
    /// When `true`, child paint changes isolate to this subtree's layer/damage region.
    pub is_repaint_boundary: bool,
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

    /// Returns true if damage overflowed the 3-rect cap or full redraw was explicitly requested.
    #[must_use]
    pub const fn is_full_redraw(&self) -> bool {
        self.full_redraw
    }

    /// Returns up to 3 tile-aligned dirty rectangles when not in full-redraw mode.
    #[must_use]
    pub fn rects(&self) -> &[Rect] {
        &self.rects
    }

    fn push_rect(&mut self, incoming: Rect) {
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
            self.mark_full();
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
