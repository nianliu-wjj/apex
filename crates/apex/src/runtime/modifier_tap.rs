//! 单修饰键轻点识别：按下并快速释放同一修饰键时产生轻点事件。

use std::time::{Duration, Instant};

use apex::platform::ModifiersState;

/// 一次单修饰键轻点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModifierTap {
    modifiers: ModifiersState,
    held: Duration,
}

impl ModifierTap {
    /// 被轻点的修饰键组合（单键）。
    #[must_use]
    pub const fn modifiers(self) -> ModifiersState {
        self.modifiers
    }

    /// 从按下到释放的保持时长。
    #[must_use]
    pub const fn held(self) -> Duration {
        self.held
    }
}

/// 轻点状态机；由宿主把平台 `Event::Modifiers` 依时序喂入。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModifierTapTracker {
    active: Option<(ModifiersState, Instant)>,
    window: Duration,
}

impl Default for ModifierTapTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl ModifierTapTracker {
    /// 使用默认 300ms 轻点窗口。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active: None,
            window: Duration::from_millis(300),
        }
    }

    /// 设置轻点窗口。
    pub fn set_window(&mut self, window: Duration) {
        self.window = window.max(Duration::from_millis(1));
    }

    /// 轻点窗口。
    #[must_use]
    pub const fn window(&self) -> Duration {
        self.window
    }

    /// 丢弃未完成的按下（例如窗口失焦）。
    pub fn cancel(&mut self) {
        self.active = None;
    }

    /// 处理一次修饰键状态变化；快速松开同一单键时返回轻点。
    pub fn on_modifiers(&mut self, state: ModifiersState, now: Instant) -> Option<ModifierTap> {
        let count = state.bits().count_ones();
        if count == 1 {
            if self.active.is_none_or(|(held, _)| held != state) {
                self.active = Some((state, now));
            }
            return None;
        }
        if count == 0 {
            let (modifiers, at) = self.active.take()?;
            let held = now.saturating_duration_since(at);
            return (held <= self.window).then_some(ModifierTap { modifiers, held });
        }
        // 同时按住多个修饰键不构成单键轻点。
        self.active = None;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_single_modifier_release_is_a_tap() -> Result<(), Box<dyn std::error::Error>> {
        let t0 = Instant::now();
        let mut tracker = ModifierTapTracker::new();
        assert_eq!(tracker.on_modifiers(ModifiersState::SHIFT, t0), None);
        let tap = tracker
            .on_modifiers(ModifiersState::empty(), t0 + Duration::from_millis(120))
            .ok_or("expected a tap")?;
        assert_eq!(tap.modifiers(), ModifiersState::SHIFT);
        assert_eq!(tap.held(), Duration::from_millis(120));
        Ok(())
    }

    #[test]
    fn release_outside_the_window_is_not_a_tap() {
        let t0 = Instant::now();
        let mut tracker = ModifierTapTracker::new();
        tracker.on_modifiers(ModifiersState::CONTROL, t0);
        assert_eq!(
            tracker.on_modifiers(ModifiersState::empty(), t0 + Duration::from_millis(500)),
            None
        );
    }

    #[test]
    fn multiple_modifiers_do_not_tap() {
        let t0 = Instant::now();
        let mut tracker = ModifierTapTracker::new();
        let combo = ModifiersState::CONTROL | ModifiersState::SHIFT;
        tracker.on_modifiers(combo, t0);
        assert_eq!(
            tracker.on_modifiers(ModifiersState::empty(), t0 + Duration::from_millis(50)),
            None
        );
    }

    #[test]
    fn switching_modifier_restarts_the_window() -> Result<(), Box<dyn std::error::Error>> {
        let t0 = Instant::now();
        let mut tracker = ModifierTapTracker::new();
        tracker.on_modifiers(ModifiersState::SHIFT, t0);
        tracker.on_modifiers(ModifiersState::ALT, t0 + Duration::from_millis(200));
        let tap = tracker
            .on_modifiers(ModifiersState::empty(), t0 + Duration::from_millis(300))
            .ok_or("expected ALT tap")?;
        assert_eq!(tap.modifiers(), ModifiersState::ALT);
        assert_eq!(tap.held(), Duration::from_millis(100));
        Ok(())
    }

    #[test]
    fn cancel_drops_a_pending_press() {
        let t0 = Instant::now();
        let mut tracker = ModifierTapTracker::new();
        tracker.on_modifiers(ModifiersState::SHIFT, t0);
        tracker.cancel();
        assert_eq!(
            tracker.on_modifiers(ModifiersState::empty(), t0 + Duration::from_millis(10)),
            None
        );
    }

    #[test]
    fn window_is_clamped_to_at_least_one_millisecond() {
        let mut tracker = ModifierTapTracker::new();
        tracker.set_window(Duration::ZERO);
        assert_eq!(tracker.window(), Duration::from_millis(1));
    }
}
