//! Pluggable collision detection (`PointerHit`, `RectIntersection`, `ClosestCenter`) and ranking.

use apex::core::{Point, Rect};

use crate::runtime::dnd::registry::DropTarget;

/// Collision detection algorithm configured per [`DropTarget`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CollisionKind {
    /// Pointer lies inside target bounds (highest kind priority).
    #[default]
    PointerHit,
    /// Dragged shape overlaps target rectangle, scored by IoU ratio.
    RectIntersection,
    /// Nearest rectangle center distance (ideal for lists, grids, and keyboard dragging).
    ClosestCenter,
}

impl CollisionKind {
    const fn rank(self) -> u8 {
        match self {
            Self::PointerHit => 3,
            Self::RectIntersection => 2,
            Self::ClosestCenter => 1,
        }
    }
}

/// Ranked collision candidate produced by [`detect_collision`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Collision {
    target_id: u64,
    priority: i32,
    kind_rank: u8,
    metric: f32,
}

impl Collision {
    /// Colliding drop target entity id.
    #[must_use]
    pub const fn target_id(self) -> u64 {
        self.target_id
    }

    /// Target priority weight.
    #[must_use]
    pub const fn priority(self) -> i32 {
        self.priority
    }

    /// Higher score indicates a stronger collision within the same priority and kind.
    #[must_use]
    pub const fn metric(self) -> f32 {
        self.metric
    }
}

/// Evaluates whether `(source_rect, pointer)` collides with `target` under `target.collision()`.
#[must_use]
pub fn detect_collision(
    source_rect: Rect,
    pointer: Point,
    target: &DropTarget,
) -> Option<Collision> {
    let target_rect = target.bounds();
    let [tl, tt, tr, tb] = target_rect.edges();
    let t_cx = (tl + tr) * 0.5;
    let t_cy = (tt + tb) * 0.5;
    let [sl, st, sr, sb] = source_rect.edges();
    let s_cx = (sl + sr) * 0.5;
    let s_cy = (st + sb) * 0.5;

    match target.collision() {
        CollisionKind::PointerHit => {
            let px = *pointer.x() as f32;
            let py = *pointer.y() as f32;
            if px >= tl && px <= tr && py >= tt && py <= tb {
                let dist = (px - t_cx).hypot(py - t_cy).max(1.0);
                Some(Collision {
                    target_id: target.id(),
                    priority: target.priority(),
                    kind_rank: CollisionKind::PointerHit.rank(),
                    metric: 1.0 / dist,
                })
            } else {
                None
            }
        }
        CollisionKind::RectIntersection => {
            let overlap = source_rect.intersect(target_rect)?;
            let [ow, oh] = overlap.size();
            let inter_area = ow * oh;
            if inter_area <= 0.0 {
                return None;
            }
            let [sw, sh] = source_rect.size();
            let [tw, th] = target_rect.size();
            let union_area = (sw * sh + tw * th - inter_area).max(f32::EPSILON);
            Some(Collision {
                target_id: target.id(),
                priority: target.priority(),
                kind_rank: CollisionKind::RectIntersection.rank(),
                metric: inter_area / union_area,
            })
        }
        CollisionKind::ClosestCenter => {
            let dist = (s_cx - t_cx).hypot(s_cy - t_cy).max(1.0);
            Some(Collision {
                target_id: target.id(),
                priority: target.priority(),
                kind_rank: CollisionKind::ClosestCenter.rank(),
                metric: 1.0 / dist,
            })
        }
    }
}

/// Selects the highest-ranked collision (`priority` desc -> `kind_rank` desc -> `metric` desc).
#[must_use]
pub fn resolve_best_collision(
    collisions: impl IntoIterator<Item = Collision>,
) -> Option<Collision> {
    collisions.into_iter().max_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.kind_rank.cmp(&b.kind_rank))
            .then_with(|| a.metric.total_cmp(&b.metric))
    })
}
