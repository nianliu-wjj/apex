//! 优先级有序、支持滚出视口取消的图像解码调度器（对齐路线图 §8.11）。

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

/// 单个待解码作业描述符。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledDecodeJob {
    id: u64,
    key: String,
    priority: u32,
    bytes: Vec<u8>,
}

impl ScheduledDecodeJob {
    /// 作业编号。
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// 资源缓存键。
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// 优先级（数值越小越优先，例如距可见视口距离）。
    #[must_use]
    pub const fn priority(&self) -> u32 {
        self.priority
    }

    /// 原始编码字节。
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl Ord for ScheduledDecodeJob {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| self.id.cmp(&other.id))
    }
}

impl PartialOrd for ScheduledDecodeJob {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// 可取消、有并发上限的优先级图像解码调度器。
#[derive(Debug)]
pub struct DecodeScheduler {
    next_id: u64,
    max_concurrent: usize,
    active: usize,
    pending: BinaryHeap<Reverse<ScheduledDecodeJob>>,
    cancelled: HashSet<u64>,
}

impl Default for DecodeScheduler {
    fn default() -> Self {
        Self::new(4)
    }
}

impl DecodeScheduler {
    /// 按最大并发解码任务数创建调度器。
    #[must_use]
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            next_id: 1,
            max_concurrent: max_concurrent.max(1),
            active: 0,
            pending: BinaryHeap::new(),
            cancelled: HashSet::new(),
        }
    }

    /// 提交一个解码任务，返回可用于取消的作业 ID（`priority` 越小越先执行）。
    pub fn schedule(&mut self, key: impl Into<String>, priority: u32, bytes: Vec<u8>) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.pending.push(Reverse(ScheduledDecodeJob {
            id,
            key: key.into(),
            priority,
            bytes,
        }));
        id
    }

    /// 取消尚未开始的解码任务（例如列表项滚出视口）。
    pub fn cancel(&mut self, job_id: u64) {
        self.cancelled.insert(job_id);
    }

    /// 按优先级弹出下一个未被取消且未超并发上限的任务。
    pub fn pop_next(&mut self) -> Option<ScheduledDecodeJob> {
        if self.active >= self.max_concurrent {
            return None;
        }
        while let Some(Reverse(job)) = self.pending.pop() {
            if self.cancelled.remove(&job.id) {
                continue;
            }
            self.active += 1;
            return Some(job);
        }
        None
    }

    /// 标记一个活跃任务解码完成，释放并发槽位。
    pub fn complete(&mut self) {
        self.active = self.active.saturating_sub(1);
    }

    /// 当前活跃并发解码数。
    #[must_use]
    pub const fn active_count(&self) -> usize {
        self.active
    }

    /// 等待队列长度（含尚未惰性清理的已取消项）。
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduler_orders_by_priority_respects_cancel_and_concurrency_cap() {
        let mut sched = DecodeScheduler::new(1);
        let far = sched.schedule("far", 50, vec![1]);
        let near = sched.schedule("near", 5, vec![2]);
        let cancelled = sched.schedule("gone", 1, vec![3]);
        sched.cancel(cancelled);

        let first = sched.pop_next();
        assert_eq!(first.as_ref().map(ScheduledDecodeJob::id), Some(near));
        assert!(sched.pop_next().is_none(), "concurrency cap = 1");
        sched.complete();

        let second = sched.pop_next();
        assert_eq!(second.as_ref().map(ScheduledDecodeJob::id), Some(far));
        sched.complete();
        assert!(sched.pop_next().is_none());
    }
}
