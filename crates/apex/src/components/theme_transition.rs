//! 明暗主题渐变（CPUI `ThemeTransition` 对标）。
//!
//! 主题切换如果瞬间换色，大面积深色↔浅色会显得突兀。本模块把一次主题切换表示成
//! 「起始主题 → 目标主题」在 OKLab 空间的插值，按时间采样出中间主题。
//!
//! 为什么用 OKLab 而不是 sRGB：深色与浅色主题的对应 token 在 sRGB 里直接插值会经过
//! 灰暗的低饱和区，观感上像「先变脏再变亮」。OKLab 的感知均匀性让过渡保持色相，
//! 这也是 [`crate::components::Theme::lerp_oklab`] 已经实现的能力。
//!
//! 布局不参与过渡：只有颜色变化，尺寸与间距仍然立即切换——对尺寸做补间会让控件在
//! 切换期间抖动，且需要重排，代价远高于收益。

use std::time::{Duration, Instant};

use crate::components::theme::Theme;

/// 一次主题渐变。
#[derive(Debug, Clone)]
pub struct ThemeTransition {
    from: Theme,
    to: Theme,
    duration: Duration,
    started: Option<Instant>,
    /// 已采样到的进度（`0.0..=1.0`），用于避免重复构造相同主题。
    last_progress: f64,
}

impl ThemeTransition {
    /// 用默认 `200 ms` 时长创建。
    #[must_use]
    pub fn new(from: Theme, to: Theme) -> Self {
        Self {
            from,
            to,
            duration: Duration::from_millis(200),
            started: None,
            last_progress: 0.0,
        }
    }

    /// 自定义时长；零时长表示立即切换。
    #[must_use]
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// 时长。
    #[must_use]
    pub const fn duration(&self) -> Duration {
        self.duration
    }

    /// 起始主题。
    pub const fn from(&self) -> Theme {
        self.from
    }

    /// 目标主题。
    pub const fn to(&self) -> Theme {
        self.to
    }

    /// 开始（或重新开始）过渡。从 `from` 采样，允许中途改向。
    pub fn start(&mut self, now: Instant) {
        self.started = Some(now);
        self.last_progress = 0.0;
    }

    /// 开始一次新过渡：把当前采样值作为起点，目标改为 `target`。
    ///
    /// 中途改向时这样处理可以避免颜色跳变：过渡被打断时视觉位置不重置。
    pub fn retarget(&mut self, target: Theme, now: Instant) {
        self.from = self.sample(now).unwrap_or(self.to);
        self.to = target;
        self.started = Some(now);
        self.last_progress = 0.0;
    }

    /// 是否正在过渡。
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.started.is_some()
    }

    /// 采样 `now` 时刻的主题。
    ///
    /// 未开始或已结束时返回 `None`；结束时会把状态复位为本终端主题，
    /// 调用方据此停止请求新帧。
    pub fn sample(&mut self, now: Instant) -> Option<Theme> {
        let started = self.started?;
        if self.duration.is_zero() {
            self.started = None;
            self.last_progress = 1.0;
            return Some(self.to);
        }
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= self.duration {
            self.started = None;
            self.last_progress = 1.0;
            return Some(self.to);
        }
        let raw = elapsed.as_secs_f64() / self.duration.as_secs_f64();
        // 缓出：起手快、收尾稳，避免末段长时间停在近似色上。
        let eased = 1.0 - (1.0 - raw).powi(2);
        self.last_progress = eased;
        Some(self.from.lerp_oklab(self.to, eased))
    }

    /// 最近一次采样的进度（`0.0..=1.0`）。
    #[must_use]
    pub const fn progress(&self) -> f64 {
        self.last_progress
    }

    /// 下一次需要采样的时刻；未运行时为 `None`。
    ///
    /// 与 `apex-runtime` 的帧调度一致：调用方把它并入排帧截止时间即可。
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.started.map(|started| started + self.duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_interpolates_and_finishes_at_target() -> Result<(), Box<dyn std::error::Error>> {
        let t0 = Instant::now();
        let mut transition = ThemeTransition::new(Theme::LIGHT, Theme::DARK)
            .with_duration(Duration::from_millis(100));
        assert!(!transition.is_running());
        assert!(transition.sample(t0).is_none(), "未开始时返回 None");

        transition.start(t0);
        assert!(transition.is_running());
        let mid = transition
            .sample(t0 + Duration::from_millis(50))
            .ok_or("mid")?;
        assert!(transition.progress() > 0.0 && transition.progress() < 1.0);
        // 中间主题既不是纯浅色也不是纯深色。
        let light_bg = Theme::LIGHT.color(crate::components::ColorToken::Surface);
        let dark_bg = Theme::DARK.color(crate::components::ColorToken::Surface);
        let mid_bg = mid.color(crate::components::ColorToken::Surface);
        assert_ne!(mid_bg, light_bg);
        assert_ne!(mid_bg, dark_bg);

        let end = transition
            .sample(t0 + Duration::from_millis(150))
            .ok_or("end")?;
        assert_eq!(end, Theme::DARK);
        assert!(!transition.is_running());
        assert!(transition.sample(t0 + Duration::from_millis(200)).is_none());
        Ok(())
    }

    #[test]
    fn zero_duration_applies_target_immediately() {
        let t0 = Instant::now();
        let mut transition =
            ThemeTransition::new(Theme::LIGHT, Theme::DARK).with_duration(Duration::ZERO);
        transition.start(t0);
        assert_eq!(transition.sample(t0), Some(Theme::DARK));
        assert!(!transition.is_running());
    }

    #[test]
    fn retarget_continues_from_the_current_sample() -> Result<(), Box<dyn std::error::Error>> {
        let t0 = Instant::now();
        let mut transition = ThemeTransition::new(Theme::LIGHT, Theme::DARK)
            .with_duration(Duration::from_millis(100));
        transition.start(t0);
        let mid_time = t0 + Duration::from_millis(50);
        let mid = transition.sample(mid_time).ok_or("mid")?;

        // 中途改回浅色：起点应是当前采样，颜色不应跳回纯浅色。
        transition.retarget(Theme::LIGHT, mid_time);
        let just_after = transition
            .sample(mid_time + Duration::from_millis(1))
            .ok_or("after retarget")?;
        let a = just_after.color(crate::components::ColorToken::Surface);
        let b = mid.color(crate::components::ColorToken::Surface);
        let channel = |x: u8, y: u8| (i32::from(x) - i32::from(y)).unsigned_abs() as f32 / 255.0;
        let jump = channel(*a.red(), *b.red())
            .max(channel(*a.green(), *b.green()))
            .max(channel(*a.blue(), *b.blue()));
        assert!(jump < 0.05, "retarget must not jump, delta={jump}");

        let end = transition
            .sample(mid_time + Duration::from_millis(200))
            .ok_or("end")?;
        assert_eq!(end, Theme::LIGHT);
        Ok(())
    }
}
