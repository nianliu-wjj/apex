//! Apex 通知与 Toast 模块（占位骨架）。
//!
//! 本 crate 为通知能力预留独立归属：先提供零依赖的通知数据结构与内存通知中心
//! （[`NotifyCenter`]），后续可在此对接各平台原生通知服务、权限申请与持久化策略，
//! 而不污染 `apex` 引擎层。`apex` 已通过 `apex::notify` 重导出本 crate。

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::collections::VecDeque;

/// 默认内存队列容量上限。
pub const DEFAULT_CAPACITY: usize = 64;

/// 通知严重级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotifyLevel {
    /// 普通信息。
    Info,
    /// 成功反馈。
    Success,
    /// 警告。
    Warning,
    /// 错误。
    Error,
}

/// 单条通知记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    id: u64,
    title: String,
    body: String,
    level: NotifyLevel,
}

impl Notification {
    /// 创建一条通知（`id` 由 [`NotifyCenter`] 分配）。
    #[must_use]
    pub fn new(title: impl Into<String>, body: impl Into<String>, level: NotifyLevel) -> Self {
        Self {
            id: 0,
            title: title.into(),
            body: body.into(),
            level,
        }
    }

    /// 通知唯一标识。
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// 通知标题。
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// 通知正文。
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// 通知级别。
    #[must_use]
    pub fn level(&self) -> NotifyLevel {
        self.level
    }
}

/// 内存通知中心：FIFO 有界队列，超出容量时丢弃最旧通知。
///
/// 后续接入平台通知服务（Windows Toast / macOS UserNotifications / Linux
/// `org.freedesktop.Notifications`）时，本类型作为统一的排队与去重入口。
#[derive(Debug)]
pub struct NotifyCenter {
    queue: VecDeque<Notification>,
    next_id: u64,
    capacity: usize,
}

impl Default for NotifyCenter {
    fn default() -> Self {
        Self::new()
    }
}

impl NotifyCenter {
    /// 以默认容量（[`DEFAULT_CAPACITY`]）创建通知中心。
    #[must_use]
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_CAPACITY)
    }

    /// 以指定容量创建通知中心；容量为 0 时按 1 处理。
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            queue: VecDeque::new(),
            next_id: 1,
            capacity: capacity.max(1),
        }
    }

    /// 推入一条通知并返回其分配到的 `id`；超出容量时丢弃最旧通知。
    pub fn push(
        &mut self,
        title: impl Into<String>,
        body: impl Into<String>,
        level: NotifyLevel,
    ) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        while self.queue.len() >= self.capacity {
            let _ = self.queue.pop_front();
        }
        self.queue.push_back(Notification {
            id,
            title: title.into(),
            body: body.into(),
            level,
        });
        id
    }

    /// 按 `id` 关闭通知；存在并移除时返回 `true`。
    pub fn dismiss(&mut self, id: u64) -> bool {
        let Some(pos) = self.queue.iter().position(|n| n.id == id) else {
            return false;
        };
        let _ = self.queue.remove(pos);
        true
    }

    /// 清空全部通知。
    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// 当前排队通知数量。
    #[must_use]
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// 队列是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// 按入队顺序迭代全部通知。
    pub fn iter(&self) -> impl Iterator<Item = &Notification> {
        self.queue.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::{NotifyCenter, NotifyLevel};

    #[test]
    fn push_assigns_increasing_ids_and_keeps_fifo_order() {
        let mut center = NotifyCenter::new();
        let first = center.push("saved", "document written", NotifyLevel::Success);
        let second = center.push("warn", "disk almost full", NotifyLevel::Warning);
        assert!(first < second);
        assert_eq!(center.len(), 2);
        let titles: Vec<&str> = center.iter().map(|n| n.title()).collect();
        assert_eq!(titles, ["saved", "warn"]);
    }

    #[test]
    fn capacity_overflow_drops_oldest_and_dismiss_removes_by_id() {
        let mut center = NotifyCenter::with_capacity(2);
        let first = center.push("a", "", NotifyLevel::Info);
        let second = center.push("b", "", NotifyLevel::Info);
        let third = center.push("c", "", NotifyLevel::Error);
        assert_eq!(center.len(), 2);
        assert!(!center.dismiss(first));
        assert!(center.dismiss(second));
        assert_eq!(center.len(), 1);
        assert_eq!(center.iter().next().map(|n| n.id()), Some(third));
        center.clear();
        assert!(center.is_empty());
    }
}
