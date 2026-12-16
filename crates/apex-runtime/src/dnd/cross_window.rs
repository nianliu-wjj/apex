//! 跨窗口拖拽会话接力与文件拖入/拖出协调（见 §6.8.3 DnD 扩展）。
//!
//! 补齐跨窗口 Drag & Drop 生命周期：源窗口发起拖拽 → 光标移入目标窗口接管预览 →
//! 放下提交或按 Esc 全局取消，保证源/目标窗口状态机永不残留悬垂拖拽态。

/// 跨窗口拖拽载荷类型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossWindowPayload {
    /// 内部节点/组件键标识。
    NodeKey(String),
    /// 纯文本数据。
    Text(String),
    /// 本地文件路径集合（拖入/拖出）。
    FilePaths(Vec<String>),
}

/// 跨窗口拖拽会话状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossWindowDragSession {
    source_window: u64,
    active_window: u64,
    payload: CrossWindowPayload,
    target_accepts: bool,
}

impl CrossWindowDragSession {
    /// 发起拖拽的源窗口 ID。
    #[must_use]
    pub const fn source_window(&self) -> u64 {
        self.source_window
    }

    /// 当前指针所在目标窗口 ID。
    #[must_use]
    pub const fn active_window(&self) -> u64 {
        self.active_window
    }

    /// 拖拽载荷。
    #[must_use]
    pub const fn payload(&self) -> &CrossWindowPayload {
        &self.payload
    }

    /// 目标窗口是否接受当前载荷。
    #[must_use]
    pub const fn target_accepts(&self) -> bool {
        self.target_accepts
    }
}

/// 跨窗口拖拽协调器（跨多窗口共享一份活跃拖拽态）。
#[derive(Debug, Default)]
pub struct CrossWindowDragCoordinator {
    active: Option<CrossWindowDragSession>,
}

impl CrossWindowDragCoordinator {
    /// 在源窗口发起跨窗口拖拽会话。
    pub fn begin(&mut self, source_window: u64, payload: CrossWindowPayload) {
        self.active = Some(CrossWindowDragSession {
            source_window,
            active_window: source_window,
            payload,
            target_accepts: false,
        });
    }

    /// 指针跨过边界进入目标窗口时更新活跃窗口与接受状态。
    pub fn enter_window(&mut self, target_window: u64, accepts: bool) -> bool {
        if let Some(session) = self.active.as_mut() {
            session.active_window = target_window;
            session.target_accepts = accepts;
            true
        } else {
            false
        }
    }

    /// 目标窗口放下并消费会话载荷；若目标不接受则自动取消并返回 `None`。
    pub fn complete_drop(&mut self) -> Option<(u64, u64, CrossWindowPayload)> {
        let session = self.active.take()?;
        session.target_accepts.then_some((
            session.source_window,
            session.active_window,
            session.payload,
        ))
    }

    /// Esc 或窗口失焦时全局取消拖拽。
    pub fn cancel(&mut self) -> bool {
        self.active.take().is_some()
    }

    /// 查询当前活跃跨窗口会话。
    #[must_use]
    pub const fn active(&self) -> Option<&CrossWindowDragSession> {
        self.active.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_window_drag_transfers_payload_or_cancels_cleanly() {
        let mut coord = CrossWindowDragCoordinator::default();
        coord.begin(1, CrossWindowPayload::NodeKey(String::from("tab-42")));
        assert!(coord.enter_window(2, true));
        let dropped = coord.complete_drop();
        assert_eq!(
            dropped,
            Some((1, 2, CrossWindowPayload::NodeKey(String::from("tab-42"))))
        );
        assert!(coord.active().is_none());

        // 不接受时放下返回 None 且清理状态。
        coord.begin(1, CrossWindowPayload::Text(String::from("hello")));
        coord.enter_window(3, false);
        assert!(coord.complete_drop().is_none());
        assert!(coord.active().is_none());
    }
}
