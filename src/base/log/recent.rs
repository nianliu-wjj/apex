//! 统一诊断可观测性：固定内存环形最近事件 [`RecentRing`] 与脱敏故障快照 [`FaultContext`]（#100，对齐 Viva / MyGo）。
//!
//! 用于在框架崩溃、panic 钩子或异常重绘排查时，零额外堆膨胀地导出最近 N 条输入/命令/路由/帧标记事件。

use std::collections::VecDeque;

use crate::log::record::redact;

/// 单条诊断环形事件（字段默认脱敏，禁止记录文档正文或凭据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentEvent {
    timestamp_ms: u64,
    category: &'static str,
    summary: String,
    frame_id: u64,
}

impl RecentEvent {
    /// 构造并自动脱敏一条最近诊断事件。
    #[must_use]
    pub fn new(timestamp_ms: u64, category: &'static str, summary: &str, frame_id: u64) -> Self {
        let safe = format!("{}", redact(summary));
        Self {
            timestamp_ms,
            category,
            summary: safe,
            frame_id,
        }
    }

    /// 事件时间戳（毫秒）。
    #[must_use]
    pub const fn timestamp_ms(&self) -> u64 {
        self.timestamp_ms
    }

    /// 事件类别（如 `"input"` / `"command"` / `"route"` / `"frame_marker"`）。
    #[must_use]
    pub const fn category(&self) -> &'static str {
        self.category
    }

    /// 已脱敏的事件摘要。
    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }

    /// 关联帧序号。
    #[must_use]
    pub const fn frame_id(&self) -> u64 {
        self.frame_id
    }
}

/// 固定容量环形最近事件缓冲（写入 O(1)，达到容量时覆盖最旧条目，内存有严格上界）。
#[derive(Debug, Clone)]
pub struct RecentRing {
    capacity: usize,
    events: VecDeque<RecentEvent>,
}

impl Default for RecentRing {
    fn default() -> Self {
        Self::with_capacity(128)
    }
}

impl RecentRing {
    /// 创建固定容量的环形缓冲（最小容量 8）。
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity.max(8);
        Self {
            capacity: cap,
            events: VecDeque::with_capacity(cap),
        }
    }

    /// 写入一条事件（满时自动淘汰最旧条目）。
    pub fn push(&mut self, event: RecentEvent) {
        if self.events.len() >= self.capacity {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    /// 便捷记录一次帧请求来源标记（对齐 `VIVA_TRACE` 帧追踪）。
    pub fn push_frame_marker(&mut self, timestamp_ms: u64, frame_id: u64, reason: &str) {
        self.push(RecentEvent::new(
            timestamp_ms,
            "frame_marker",
            reason,
            frame_id,
        ));
    }

    /// 按时间正序导出全部最近事件快照。
    #[must_use]
    pub fn snapshot(&self) -> Vec<RecentEvent> {
        self.events.iter().cloned().collect()
    }

    /// 当前已记录条数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// 是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// 固定容量上限。
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.capacity
    }
}

/// 故障发生时的交互状态摘要（仅含 ID 与布尔状态，不含敏感文本）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InteractionSnapshot {
    focused_node: Option<u64>,
    modal_depth: usize,
    pointer_captured: bool,
}

impl InteractionSnapshot {
    /// 构造交互状态摘要。
    #[must_use]
    pub const fn new(
        focused_node: Option<u64>,
        modal_depth: usize,
        pointer_captured: bool,
    ) -> Self {
        Self {
            focused_node,
            modal_depth,
            pointer_captured,
        }
    }

    /// 当前焦点节点编号。
    #[must_use]
    pub const fn focused_node(&self) -> Option<u64> {
        self.focused_node
    }

    /// 当前模态栈深度。
    #[must_use]
    pub const fn modal_depth(&self) -> usize {
        self.modal_depth
    }

    /// 当前是否处于指针捕获态。
    #[must_use]
    pub const fn pointer_captured(&self) -> bool {
        self.pointer_captured
    }
}

/// 统一脱敏故障上下文快照（供崩溃日志与诊断导出使用，#100）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultContext {
    recent: Vec<RecentEvent>,
    frame: u64,
    interaction: InteractionSnapshot,
    panic_site: Option<String>,
}

impl FaultContext {
    /// 从当前环形事件与交互状态采集一份脱敏故障快照。
    #[must_use]
    pub fn capture(
        ring: &RecentRing,
        frame: u64,
        interaction: InteractionSnapshot,
        panic_site: Option<String>,
    ) -> Self {
        Self {
            recent: ring.snapshot(),
            frame,
            interaction,
            panic_site,
        }
    }

    /// 最近事件列表。
    #[must_use]
    pub fn recent(&self) -> &[RecentEvent] {
        &self.recent
    }

    /// 故障发生时的帧序号。
    #[must_use]
    pub const fn frame(&self) -> u64 {
        self.frame
    }

    /// 故障发生时的交互状态摘要。
    #[must_use]
    pub const fn interaction(&self) -> InteractionSnapshot {
        self.interaction
    }

    /// 可选 panic 定位信息。
    #[must_use]
    pub fn panic_site(&self) -> Option<&str> {
        self.panic_site.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_ring_is_bounded_redacts_secrets_and_captures_fault_context() {
        let mut ring = RecentRing::with_capacity(8);
        for i in 0..20 {
            ring.push_frame_marker(i * 16, i, "password=secret_token");
        }
        assert_eq!(ring.len(), 8);
        let ctx = FaultContext::capture(
            &ring,
            19,
            InteractionSnapshot::new(Some(42), 1, false),
            Some(String::from("view.rs:100")),
        );
        assert_eq!(ctx.recent().len(), 8);
        assert_eq!(ctx.recent()[0].frame_id(), 12);
        assert!(!ctx.recent()[0].summary().contains("secret_token"));
        assert_eq!(ctx.interaction().focused_node(), Some(42));
    }
}
