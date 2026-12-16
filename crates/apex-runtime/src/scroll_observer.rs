//! 滚动驱动动画观察器 [`ScrollObserver`]（见 `docs/REQUIREMENTS.md` §4 `F-J06` / §6.8 `L-ANIME-06`）。
//!
//! 监听滚动容器偏移与目标元素的视口交集进度（`0.0..=1.0`），在进入/离开视口时发出边缘事件，
//! 并按当前归一化进度驱动关联时间线或样式插值。

/// 滚动观察器对单个元素的采样快照。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollProgressSample {
    id: u64,
    progress: f32,
    intersecting: bool,
    just_entered: bool,
    just_left: bool,
}

impl ScrollProgressSample {
    /// 元素标识。
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// 元素在视口中的归一化穿越进度（`0.0..=1.0`）。
    #[must_use]
    pub const fn progress(&self) -> f32 {
        self.progress
    }

    /// 元素当前是否与视口相交可见。
    #[must_use]
    pub const fn is_intersecting(&self) -> bool {
        self.intersecting
    }

    /// 是否在本帧刚进入视口。
    #[must_use]
    pub const fn just_entered(&self) -> bool {
        self.just_entered
    }

    /// 是否在本帧刚离开视口。
    #[must_use]
    pub const fn just_left(&self) -> bool {
        self.just_left
    }
}

#[derive(Debug, Clone)]
struct ObservedTarget {
    id: u64,
    /// 元素在内容坐标系中的 `[top, bottom]`。
    top: f32,
    bottom: f32,
    was_intersecting: bool,
}

/// 滚动视口进度观察器。
#[derive(Debug, Default)]
pub struct ScrollObserver {
    targets: Vec<ObservedTarget>,
}

impl ScrollObserver {
    /// 注册或更新一个被观察元素的纵向区间 `[top, bottom]`（内容逻辑像素）。
    pub fn observe(&mut self, id: u64, top: f32, bottom: f32) {
        let (t, b) = if top <= bottom {
            (top, bottom)
        } else {
            (bottom, top)
        };
        if let Some(existing) = self.targets.iter_mut().find(|item| item.id == id) {
            existing.top = t;
            existing.bottom = b;
        } else {
            self.targets.push(ObservedTarget {
                id,
                top: t,
                bottom: b,
                was_intersecting: false,
            });
        }
    }

    /// 取消观察指定元素。
    pub fn unobserve(&mut self, id: u64) {
        self.targets.retain(|item| item.id != id);
    }

    /// 根据当前滚动偏移 `scroll_y` 与视口高度 `viewport_height` 采样所有目标的进度与进入/离开事件。
    pub fn sample(&mut self, scroll_y: f32, viewport_height: f32) -> Vec<ScrollProgressSample> {
        let vh = viewport_height.max(1.0);
        let view_top = scroll_y;
        let view_bottom = scroll_y + vh;
        let mut out = Vec::with_capacity(self.targets.len());

        for target in &mut self.targets {
            let intersecting = target.bottom > view_top && target.top < view_bottom;
            let elem_h = (target.bottom - target.top).max(1.0);
            let total_travel = vh + elem_h;
            let progress = ((view_bottom - target.top) / total_travel).clamp(0.0, 1.0);
            let just_entered = intersecting && !target.was_intersecting;
            let just_left = !intersecting && target.was_intersecting;
            target.was_intersecting = intersecting;
            out.push(ScrollProgressSample {
                id: target.id,
                progress,
                intersecting,
                just_entered,
                just_left,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_observer_tracks_enter_progress_and_leave_transitions() {
        let mut obs = ScrollObserver::default();
        obs.observe(1, 200.0, 300.0);

        // 视口 [0, 150]：元素在视口下方未进入
        let s0 = obs.sample(0.0, 150.0);
        assert!(!s0[0].intersecting);
        assert!((s0[0].progress - 0.0).abs() < 1e-6);

        // 视口 [150, 300]：元素刚进入
        let s1 = obs.sample(150.0, 150.0);
        assert!(s1[0].intersecting);
        assert!(s1[0].just_entered);
        assert!(s1[0].progress > 0.3 && s1[0].progress < 0.5);

        // 视口 [350, 500]：元素已离开顶部
        let s2 = obs.sample(350.0, 150.0);
        assert!(!s2[0].intersecting);
        assert!(s2[0].just_left);
        assert!((s2[0].progress - 1.0).abs() < 1e-6);
    }
}
