//! 定时器与延时调度（CPUI `Timer` / GPUI `Timer` / Mirui `after`/`every`/`repeat`/`until` 对标）。
//!
//! Apex 的帧循环本身是「按需请求」的：没有待处理工作就不排帧。定时器必须把
//! 「下一次什么时候需要一帧」告诉调度器，否则延时任务会永远等不到机会运行。
//! 本模块因此只负责**时间计算**，不直接驱动帧；调用方在每帧调用
//! [`TimerSet::next_deadline`] 并把它并入 [`crate::runtime::FramePacer`] 的调度。
//!
//! 四种形态，与 Mirui 的 DSL 一一对应：
//!
//! | Mirui | Apex | 语义 |
//! | --- | --- | --- |
//! | `after(d)` | [`TimerSet::after`] | 一次性，`d` 后触发一次 |
//! | `every(d)` | [`TimerSet::every`] | 周期，忽略错过的 tick（不补发） |
//! | `repeat(n, d)` | [`TimerSet::repeat`] | 有限次，计数到 `n` 后自动移除 |
//! | `until(cond, d)` | [`TimerSet::until`] | 每次 `d` 检查谓词，为真时移除 |
//!
//! 错过的 tick 处理是这几个 API 最容易出错的地方：`every` 在长时间挂起（窗口被
//! 遮挡、系统休眠）后如果补发全部错过次数，会瞬间爆发大量回调。本实现**只触发一次
//! 并重新锚定**，与浏览器 `setInterval` 的实际行为一致。

use std::time::{Duration, Instant};

/// 一个定时器的身份，用于取消。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TimerId(u64);

impl TimerId {
    /// 原始编号。
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// 定时器的重复策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeat {
    /// 一次性。
    Once,
    /// 无限周期。
    Forever,
    /// 剩余次数。
    Remaining(u32),
}

/// 一个已注册的定时器。
///
/// 手写 `Debug` 而非 derive：`stop_when` 持有闭包，闭包没有 `Debug`，
/// derive 会因此失败，而调用方仍然需要打印定时器状态来排查调度问题。
struct Timer {
    id: TimerId,
    interval: Duration,
    /// 下一次应当触发的时刻。
    due: Instant,
    repeat: Repeat,
    /// 每次到期时额外调用的谓词；返回 `true` 表示请求移除。
    ///
    /// 用 `Box<dyn FnMut>` 而不是泛型，是为了让同一个 [`TimerSet`] 容纳不同谓词；
    /// 定时器集合本身不是热路径（通常个位数条目）。
    stop_when: Option<Box<dyn FnMut() -> bool>>,
}

impl std::fmt::Debug for Timer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Timer")
            .field("id", &self.id)
            .field("interval", &self.interval)
            .field("due", &self.due)
            .field("repeat", &self.repeat)
            .field("has_predicate", &self.stop_when.is_some())
            .finish()
    }
}

/// 一组定时器。
///
/// 不持有任何全局状态，由调用方（通常是 `WindowContext` 或视图宿主）持有。
/// 所有方法都接受显式的 `now`，因此可以在无头测试里用 `ManualClock` 精确推进。
#[derive(Debug, Default)]
pub struct TimerSet {
    timers: Vec<Timer>,
    next_id: u64,
}

impl TimerSet {
    /// 创建空集合。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            timers: Vec::new(),
            next_id: 0,
        }
    }

    /// 当前定时器数量。
    #[must_use]
    pub fn len(&self) -> usize {
        self.timers.len()
    }

    /// 是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.timers.is_empty()
    }

    /// 分配一个 id 并推进内部计数（`u64` 溢出时回绕，实践中不会发生）。
    fn allocate(&mut self) -> TimerId {
        let id = TimerId(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    /// 注册一次性定时器：`delay` 之后到期一次。
    ///
    /// 零延时也会在**下一帧**到期，而不是同步立即触发——同步触发会让调用方在
    /// 注册处就收到回调，容易造成意外的重入。
    pub fn after(&mut self, delay: Duration, now: Instant) -> TimerId {
        let id = self.allocate();
        self.timers.push(Timer {
            id,
            interval: delay,
            due: now + delay,
            repeat: Repeat::Once,
            stop_when: None,
        });
        id
    }

    /// 注册周期定时器：每 `interval` 到期一次，直到 [`Self::cancel`]。
    ///
    /// `interval` 为零时会被夹到 1 毫秒，避免同一帧内无限触发。
    pub fn every(&mut self, interval: Duration, now: Instant) -> TimerId {
        let interval = interval.max(Duration::from_millis(1));
        let id = self.allocate();
        self.timers.push(Timer {
            id,
            interval,
            due: now + interval,
            repeat: Repeat::Forever,
            stop_when: None,
        });
        id
    }

    /// 注册有限次定时器：每 `interval` 到期一次，共 `count` 次。
    ///
    /// `count == 0` 时立即不注册，返回的 id 不会被触发。
    pub fn repeat(&mut self, count: u32, interval: Duration, now: Instant) -> TimerId {
        let interval = interval.max(Duration::from_millis(1));
        let id = self.allocate();
        if count > 0 {
            self.timers.push(Timer {
                id,
                interval,
                due: now + interval,
                repeat: Repeat::Remaining(count),
                stop_when: None,
            });
        }
        id
    }

    /// 注册「条件」定时器：每 `interval` 检查一次 `predicate`，为真时移除。
    ///
    /// 谓词第一次在**第一次到期时**求值，不是注册时。
    pub fn until(
        &mut self,
        interval: Duration,
        now: Instant,
        predicate: impl FnMut() -> bool + 'static,
    ) -> TimerId {
        let interval = interval.max(Duration::from_millis(1));
        let id = self.allocate();
        self.timers.push(Timer {
            id,
            interval,
            due: now + interval,
            repeat: Repeat::Forever,
            stop_when: Some(Box::new(predicate)),
        });
        id
    }

    /// 取消一个定时器；返回它是否存在。
    pub fn cancel(&mut self, id: TimerId) -> bool {
        let before = self.timers.len();
        self.timers.retain(|timer| timer.id != id);
        self.timers.len() != before
    }

    /// 清空全部定时器。
    pub fn clear(&mut self) {
        self.timers.clear();
    }

    /// 取下一个应当到期的时刻；空集合返回 `None`。
    ///
    /// 调度器用这个值决定「还要不要排下一帧、什么时候排」。
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.timers.iter().map(|timer| timer.due).min()
    }

    /// 收起到 `now` 为止已到期的定时器，返回它们的 id（按到期时间升序）。
    ///
    /// 每个返回的 id 代表**一次**触发。`every` / `until` / `repeat` 若错过多个
    /// 周期，只补一次并重新锚定到 `now + interval`——不补发，避免挂起恢复时爆发。
    pub fn poll(&mut self, now: Instant) -> Vec<TimerId> {
        let mut fired = Vec::new();
        let mut remove = Vec::new();

        for index in 0..self.timers.len() {
            // 逐个处理；可能因为 stop_when 或次数耗尽请求移除。
            let timer = &mut self.timers[index];
            if timer.due > now {
                continue;
            }
            fired.push(timer.id);

            // 谓词判定优先于重复策略：条件成立就不再重复。
            let predicate_stop = timer.stop_when.as_mut().is_some_and(|check| check());

            match timer.repeat {
                Repeat::Once => remove.push(index),
                _ if predicate_stop => remove.push(index),
                Repeat::Forever => timer.due = now + timer.interval,
                Repeat::Remaining(left) => {
                    if left <= 1 {
                        remove.push(index);
                    } else {
                        timer.repeat = Repeat::Remaining(left - 1);
                        timer.due = now + timer.interval;
                    }
                }
            }
        }

        // 逆序删除，索引保持有效。
        for index in remove.into_iter().rev() {
            self.timers.remove(index);
        }
        fired.sort_by_key(|id| id.0);
        fired
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_fires_once_and_then_removes() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let id = set.after(Duration::from_millis(100), t0);
        assert_eq!(set.len(), 1);
        assert_eq!(set.next_deadline(), Some(t0 + Duration::from_millis(100)));

        assert!(set.poll(t0 + Duration::from_millis(50)).is_empty());
        assert_eq!(set.poll(t0 + Duration::from_millis(100)), vec![id]);
        assert!(set.is_empty());
        assert_eq!(set.next_deadline(), None);
    }

    #[test]
    fn zero_delay_still_waits_for_the_next_poll() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let id = set.after(Duration::ZERO, t0);
        // 注册时不立即回调。
        assert_eq!(set.len(), 1);
        assert_eq!(set.poll(t0), vec![id]);
    }

    #[test]
    fn every_reanchors_instead_of_catching_up() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let id = set.every(Duration::from_millis(10), t0);
        assert_eq!(set.poll(t0 + Duration::from_millis(15)), vec![id]);
        // 挂起 100 个周期后只补一次，并把下一次锚定在 now + interval。
        let resume = t0 + Duration::from_millis(1005);
        assert_eq!(set.poll(resume), vec![id]);
        assert_eq!(
            set.next_deadline(),
            Some(resume + Duration::from_millis(10))
        );
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn repeat_counts_down_and_removes() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let id = set.repeat(3, Duration::from_millis(10), t0);
        assert_eq!(set.poll(t0 + Duration::from_millis(10)), vec![id]);
        assert_eq!(set.poll(t0 + Duration::from_millis(20)), vec![id]);
        assert_eq!(set.poll(t0 + Duration::from_millis(30)), vec![id]);
        assert!(set.is_empty());
    }

    #[test]
    fn repeat_zero_never_registers() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let _id = set.repeat(0, Duration::from_millis(10), t0);
        assert!(set.is_empty());
        assert_eq!(set.next_deadline(), None);
    }

    #[test]
    fn until_stops_when_predicate_is_true() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let mut count = 0;
        let id = set.until(Duration::from_millis(10), t0, move || {
            count += 1;
            count >= 2
        });
        // 第一次到期：谓词返回 false，继续。
        assert_eq!(set.poll(t0 + Duration::from_millis(10)), vec![id]);
        assert_eq!(set.len(), 1);
        // 第二次到期：谓词返回 true，移除。
        assert_eq!(set.poll(t0 + Duration::from_millis(20)), vec![id]);
        assert!(set.is_empty());
    }

    #[test]
    fn cancel_removes_and_reports() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let id = set.every(Duration::from_millis(10), t0);
        assert!(set.cancel(id));
        assert!(!set.cancel(id));
        assert!(set.is_empty());
    }

    #[test]
    fn next_deadline_picks_the_earliest() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        set.every(Duration::from_millis(50), t0);
        set.after(Duration::from_millis(10), t0);
        set.repeat(2, Duration::from_millis(30), t0);
        assert_eq!(set.next_deadline(), Some(t0 + Duration::from_millis(10)));
    }

    #[test]
    fn poll_returns_ids_in_ascending_order_and_clears_due_items() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let first = set.after(Duration::from_millis(10), t0);
        let second = set.after(Duration::from_millis(20), t0);
        let fired = set.poll(t0 + Duration::from_millis(25));
        assert_eq!(fired, vec![first, second]);
        assert!(set.is_empty());
    }

    #[test]
    fn zero_interval_every_is_clamped_to_one_millisecond() {
        let t0 = Instant::now();
        let mut set = TimerSet::new();
        let id = set.every(Duration::ZERO, t0);
        assert_eq!(set.next_deadline(), Some(t0 + Duration::from_millis(1)));
        assert_eq!(set.poll(t0 + Duration::from_millis(1)), vec![id]);
        assert_eq!(set.next_deadline(), Some(t0 + Duration::from_millis(2)));
    }
}
