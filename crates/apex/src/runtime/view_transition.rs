//! 命名视图过渡（CSS `@view-transition` / View Transitions API 对标）。
//!
//! 导航切换时，同名元素从旧位置平滑移动到新位置，只出现在一侧的元素淡入/淡出。
//! 这与 [`crate::runtime::FlipAnimator`] 的区别是：FLIP 处理「同一批键的位置变化」，本模块
//! 加入**命名**与**进入/退出**语义——名字在两次快照间配对，只在一侧出现的元素按
//! 进入或退出的方式处理。
//!
//! 使用顺序固定为三步：
//!
//! 1. 导航前：对每个带 `view-transition-name` 的元素调用 [`ViewTransition::capture`]；
//! 2. 导航后：调用 [`ViewTransition::begin`] 传入新布局，开始过渡；
//! 3. 每帧：调用 [`ViewTransition::sample`] 取得每个名字当前的视觉矩形与不透明度。
//!
//! 命名唯一性是硬约束：同名元素在同一快照里第二次 `capture` 会被拒绝，与浏览器
//! 「`view-transition-name` 不得重复」的规则一致。

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use apex::core::Rect;

use crate::runtime::{Easing, MotionPolicy};

/// 一次命名过渡的形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionKind {
    /// 两侧都有该名字：位置与尺寸做变形。
    Morph,
    /// 只有新状态有该名字：淡入。
    Enter,
    /// 只有旧状态有该名字：淡出。
    Exit,
}

/// 单个名字的采样结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NamedFrame {
    name: &'static str,
    kind: TransitionKind,
    rect: Rect,
    opacity: f32,
}

impl NamedFrame {
    /// 过渡名。
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// 过渡形态。
    #[must_use]
    pub const fn kind(self) -> TransitionKind {
        self.kind
    }

    /// 当前视觉矩形。
    #[must_use]
    pub const fn rect(self) -> Rect {
        self.rect
    }

    /// 当前不透明度（`0.0..=1.0`）。变形恒为 1.0。
    #[must_use]
    pub const fn opacity(self) -> f32 {
        self.opacity
    }
}

/// 一次快照里某个名字的记录。
#[derive(Debug, Clone, Copy)]
struct NamedEntry {
    rect: Rect,
}

/// 一个进行中的命名过渡。
#[derive(Debug, Clone, Copy)]
struct Running {
    name: &'static str,
    kind: TransitionKind,
    from: Rect,
    to: Rect,
    started: Option<Instant>,
    duration: Duration,
    easing: Easing,
}

/// 命名视图过渡控制器。
#[derive(Debug, Default, Clone)]
pub struct ViewTransition {
    captured: BTreeMap<&'static str, NamedEntry>,
    running: Vec<Running>,
}

impl ViewTransition {
    /// 创建空控制器。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 导航前记录一个命名元素的当前矩形。
    ///
    /// 返回 `false` 表示该名字在本快照里已存在（重复名），**不覆盖**已有记录——
    /// 与浏览器把重复 `view-transition-name` 视为无效的规则一致。
    pub fn capture(&mut self, name: &'static str, rect: Rect) -> bool {
        if self.captured.contains_key(name) {
            return false;
        }
        self.captured.insert(name, NamedEntry { rect });
        true
    }

    /// 清空已记录的快照（开始新一轮捕获前调用）。
    pub fn clear(&mut self) {
        self.captured.clear();
    }

    /// 已捕获的名字数量。
    #[must_use]
    pub fn captured_len(&self) -> usize {
        self.captured.len()
    }

    /// 导航后用新布局开始过渡。
    ///
    /// `new_rects` 是新状态下每个名字的矩形。两侧都有的名字做变形；只在新侧的淡入；
    /// 只在旧侧的淡出（`Rect` 沿用旧值）。返回参与的过渡数量。
    pub fn begin(
        &mut self,
        new_rects: BTreeMap<&'static str, Rect>,
        now: Instant,
        policy: MotionPolicy,
    ) -> usize {
        let duration = policy.duration(Duration::from_millis(250));
        self.running.clear();
        // 变形与进入：遍历新状态。
        for (name, to) in &new_rects {
            let (kind, from) = match self.captured.get(name) {
                Some(entry) => (TransitionKind::Morph, entry.rect),
                None => (TransitionKind::Enter, *to),
            };
            self.running.push(Running {
                name,
                kind,
                from,
                to: *to,
                started: (!duration.is_zero()).then_some(now),
                duration,
                easing: Easing::Smooth,
            });
        }
        // 退出：只在旧状态出现的名字，原地淡出。
        for (name, entry) in &self.captured {
            if !new_rects.contains_key(name) {
                self.running.push(Running {
                    name,
                    kind: TransitionKind::Exit,
                    from: entry.rect,
                    to: entry.rect,
                    started: (!duration.is_zero()).then_some(now),
                    duration,
                    easing: Easing::Smooth,
                });
            }
        }
        let count = self.running.len();
        self.captured.clear();
        count
    }

    /// 是否仍有进行中的过渡。
    #[must_use]
    pub fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// 采样当前的每名字视觉状态。已结束的过渡会被移除。
    pub fn sample(&mut self, now: Instant) -> Vec<NamedFrame> {
        let mut frames = Vec::with_capacity(self.running.len());
        self.running.retain_mut(|running| {
            let Some(started) = running.started else {
                // 时长为零：不做过渡，直接给出终态。
                frames.push(final_frame(running));
                return false;
            };
            let elapsed = now.saturating_duration_since(started);
            if elapsed >= running.duration {
                frames.push(final_frame(running));
                return false;
            }
            let t = progress(running.easing, elapsed, running.duration);
            let rect = interpolate(running.from, running.to, t);
            let opacity = match running.kind {
                TransitionKind::Morph => 1.0,
                TransitionKind::Enter => t,
                TransitionKind::Exit => 1.0 - t,
            };
            frames.push(NamedFrame {
                name: running.name,
                kind: running.kind,
                rect,
                opacity,
            });
            true
        });
        frames
    }

    /// 下一次需要采样的截止时刻；无过渡时为 `None`。
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.running
            .iter()
            .filter_map(|running| running.started.map(|started| started + running.duration))
            .max()
    }
}

fn final_frame(running: &Running) -> NamedFrame {
    NamedFrame {
        name: running.name,
        kind: running.kind,
        rect: running.to,
        opacity: match running.kind {
            TransitionKind::Exit => 0.0,
            _ => 1.0,
        },
    }
}

/// 缓动进度，`0.0..=1.0`。
fn progress(easing: Easing, elapsed: Duration, duration: Duration) -> f32 {
    let raw = (elapsed.as_secs_f64() / duration.as_secs_f64()).clamp(0.0, 1.0) as f32;
    match easing {
        Easing::Linear => raw,
        // Smooth 是缓出：起手快、收尾稳。
        _ => 1.0 - (1.0 - raw) * (1.0 - raw),
    }
}

/// 在两个矩形之间线性插值。
fn interpolate(from: Rect, to: Rect, t: f32) -> Rect {
    let a = from.edges();
    let b = to.edges();
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    Rect::from_xywh(
        lerp(a[0], b[0]),
        lerp(a[1], b[1]),
        lerp(a[2] - a[0], b[2] - b[0]),
        lerp(a[3] - a[1], b[3] - b[1]),
    )
    .unwrap_or(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::MotionMode;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Result<Rect, &'static str> {
        Rect::from_xywh(x, y, w, h).ok_or("rect")
    }

    fn full() -> MotionPolicy {
        MotionPolicy::new(MotionMode::Full)
    }

    #[test]
    fn duplicate_names_are_rejected_without_overwriting() -> Result<(), &'static str> {
        let mut transition = ViewTransition::new();
        assert!(transition.capture("hero", r(0.0, 0.0, 10.0, 10.0)?));
        assert!(!transition.capture("hero", r(99.0, 99.0, 10.0, 10.0)?));
        assert_eq!(transition.captured_len(), 1);
        Ok(())
    }

    #[test]
    fn morph_interpolates_between_captured_and_new_rects() -> Result<(), &'static str> {
        let t0 = Instant::now();
        let mut transition = ViewTransition::new();
        let from = r(0.0, 0.0, 10.0, 10.0)?;
        transition.capture("hero", from);
        let to = r(100.0, 50.0, 20.0, 20.0)?;
        let count = transition.begin(BTreeMap::from([("hero", to)]), t0, full());
        assert_eq!(count, 1);

        let frames = transition.sample(t0);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].kind(), TransitionKind::Morph);
        assert_eq!(frames[0].rect(), from, "at t=0 the rect is the old one");
        assert_eq!(frames[0].opacity(), 1.0);

        let end = transition.sample(t0 + Duration::from_millis(400));
        assert_eq!(end.len(), 1);
        assert_eq!(end[0].rect(), to);
        assert!(!transition.is_running(), "settled transitions are removed");
        Ok(())
    }

    #[test]
    fn enter_fades_in_and_exit_fades_out() -> Result<(), &'static str> {
        let t0 = Instant::now();
        let mut transition = ViewTransition::new();
        let gone = r(5.0, 5.0, 8.0, 8.0)?;
        transition.capture("old", gone);
        let fresh = r(20.0, 20.0, 8.0, 8.0)?;
        let count = transition.begin(BTreeMap::from([("new", fresh)]), t0, full());
        assert_eq!(count, 2, "one enter plus one exit");

        let start = transition.sample(t0);
        let enter = start
            .iter()
            .find(|frame| frame.name() == "new")
            .copied()
            .ok_or("enter frame")?;
        assert_eq!(enter.kind(), TransitionKind::Enter);
        assert_eq!(enter.opacity(), 0.0, "enter starts fully transparent");

        let exit = start
            .iter()
            .find(|frame| frame.name() == "old")
            .copied()
            .ok_or("exit frame")?;
        assert_eq!(exit.kind(), TransitionKind::Exit);
        assert_eq!(exit.opacity(), 1.0, "exit starts fully opaque");

        let end = transition.sample(t0 + Duration::from_millis(400));
        let enter_end = end
            .iter()
            .find(|frame| frame.name() == "new")
            .copied()
            .ok_or("enter end")?;
        assert_eq!(enter_end.opacity(), 1.0);
        let exit_end = end
            .iter()
            .find(|frame| frame.name() == "old")
            .copied()
            .ok_or("exit end")?;
        assert_eq!(exit_end.opacity(), 0.0);
        Ok(())
    }

    #[test]
    fn reduced_motion_settles_immediately() -> Result<(), &'static str> {
        let t0 = Instant::now();
        let mut transition = ViewTransition::new();
        transition.capture("hero", r(0.0, 0.0, 10.0, 10.0)?);
        let to = r(50.0, 50.0, 10.0, 10.0)?;
        transition.begin(
            BTreeMap::from([("hero", to)]),
            t0,
            MotionPolicy::new(MotionMode::Disabled),
        );
        let frames = transition.sample(t0);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].rect(), to, "disabled motion jumps to the target");
        assert!(!transition.is_running());
        Ok(())
    }

    #[test]
    fn capture_is_cleared_after_begin() -> Result<(), &'static str> {
        let t0 = Instant::now();
        let mut transition = ViewTransition::new();
        transition.capture("a", r(0.0, 0.0, 4.0, 4.0)?);
        transition.begin(BTreeMap::new(), t0, full());
        assert_eq!(transition.captured_len(), 0);
        Ok(())
    }
}
