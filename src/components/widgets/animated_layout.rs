//! FLIP transitions for direct, keyed layout children.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use apex::core::{NodeId, Rect};

use crate::components::{CubicBezier, Element, MotionTokens, Ui};

const FRAME_STEP: Duration = Duration::from_nanos(5_555_555);

/// Animates position and size changes of retained, keyed children in a layout group.
/// New or removed children do not animate. Scrolling is independent of the transition.
/// The layout solver computes the destination once; paint, hit testing and accessibility
/// use interpolated boxes. Text retains its destination wrapping and natural glyph size.
#[derive(Clone, Copy)]
#[must_use]
pub struct AnimatedLayout {
    duration: Duration,
    curve: CubicBezier,
}

impl Default for AnimatedLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl AnimatedLayout {
    /// Uses the standard motion tokens.
    pub fn new() -> Self {
        let motion = MotionTokens::defaults();
        Self {
            duration: motion.normal(),
            curve: motion.standard(),
        }
    }

    /// Overrides the duration and easing. A zero duration snaps to layout immediately.
    pub fn with_timing(mut self, duration: Duration, curve: CubicBezier) -> Self {
        self.duration = duration;
        self.curve = curve;
        self
    }

    /// Opts a column, row, grid or stack into transitions without adding a layout node.
    /// Use stable, unique keys on its direct children. The container keeps its role and name.
    pub fn view(self, mut group: Element) -> Element {
        group.animated_layout = Some(Box::new(self));
        group
    }
}

pub(crate) struct LayoutGroup {
    spec: AnimatedLayout,
    last: HashMap<NodeId, Rect>,
}

pub(crate) struct LayoutFlip {
    from: Rect,
    to: Rect,
    current: Rect,
    start: Instant,
    end: Instant,
    curve: CubicBezier,
}

impl LayoutFlip {
    fn sample(&self, now: Instant) -> Rect {
        if now >= self.end {
            return self.to;
        }
        let t = now.saturating_duration_since(self.start).as_secs_f64()
            / self.end.duration_since(self.start).as_secs_f64();
        let eased = self.curve.sample(t);
        let t = if eased.is_finite() {
            eased.clamp(0.0, 1.0)
        } else {
            t
        };
        let from = self.from.edges();
        let to = self.to.edges();
        let [x, y, r, b] = std::array::from_fn(|i| {
            (f64::from(from[i]) + (f64::from(to[i]) - f64::from(from[i])) * t) as f32
        });
        Rect::from_edges(x, y, r, b).unwrap_or(self.to)
    }

    pub(crate) fn transform(&self) -> ([f32; 2], [f32; 2]) {
        let [x, y, ..] = self.current.edges();
        let [tx, ty, ..] = self.to.edges();
        let [w, h] = self.current.size();
        let [tw, th] = self.to.size();
        ([x - tx, y - ty], [w / tw, h / th])
    }
}

impl Ui {
    pub(crate) fn set_animated_layout(&mut self, id: NodeId, spec: Option<AnimatedLayout>) {
        let stop = match spec {
            Some(spec) => {
                let group = self.layout_groups.entry(id).or_insert_with(|| {
                    self.geometry_dirty = true;
                    LayoutGroup {
                        spec,
                        last: HashMap::new(),
                    }
                });
                group.spec = spec;
                spec.duration.is_zero()
            }
            None => self.layout_groups.remove(&id).is_some(),
        };
        if stop {
            for &child in self
                .nodes
                .get(&id)
                .into_iter()
                .flat_map(|node| &node.children)
            {
                if self.layout_flips.remove(&child).is_some() {
                    self.transform_dirty.insert(child);
                }
            }
        }
    }

    pub(crate) fn remove_layout_child(&mut self, id: NodeId, parent: Option<NodeId>) {
        self.layout_groups.remove(&id);
        self.layout_flips.remove(&id);
        if let Some(group) = parent.and_then(|parent| self.layout_groups.get_mut(&parent)) {
            group.last.remove(&id);
        }
    }

    pub(crate) fn retarget_layout_animations(&mut self, now: Instant, animate: bool) {
        for (&id, group) in &mut self.layout_groups {
            let origin = self.layout.rect(id).map(Rect::edges);
            let end = (animate && !group.spec.duration.is_zero())
                .then(|| now.checked_add(group.spec.duration))
                .flatten();
            for &child in &self.nodes[&id].children {
                if self.nodes[&child].key.is_none() {
                    continue;
                }
                let target = self
                    .layout
                    .rect(child)
                    .zip(origin)
                    .and_then(|(rect, [x, y, ..])| {
                        let [left, top, right, bottom] = rect.edges();
                        Rect::from_edges(left - x, top - y, right - x, bottom - y)
                    });
                let Some(to) = target else {
                    self.layout_flips.remove(&child);
                    group.last.remove(&child);
                    continue;
                };
                if let Some(previous) = group.last.insert(child, to)
                    && previous != to
                {
                    let from = self
                        .layout_flips
                        .remove(&child)
                        .map_or(previous, |flip| flip.sample(now));
                    if let Some(end) = end
                        && from != to
                    {
                        self.layout_flips.insert(
                            child,
                            LayoutFlip {
                                from,
                                to,
                                current: from,
                                start: now,
                                end,
                                curve: group.spec.curve,
                            },
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn sample_layout_animations(&mut self, now: Instant) {
        self.layout_deadline = None;
        let reduce = self.preferences.reduced_motion();
        self.layout_flips.retain(|&id, flip| {
            if reduce || now >= flip.end {
                self.transform_dirty.insert(id);
                return false;
            }
            let current = flip.sample(now);
            if current != flip.current {
                flip.current = current;
                self.transform_dirty.insert(id);
            }
            let next = now
                .checked_add(FRAME_STEP)
                .unwrap_or(flip.end)
                .min(flip.end);
            self.layout_deadline = Some(self.layout_deadline.map_or(next, |old| old.min(next)));
            true
        });
    }
}
