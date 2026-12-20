//! 窗口级统一输入路由、焦点停靠点、中央 IME 状态机与跨边界指针捕获（见 §2.3.3 / §2.3.4.4）。
//!
//! 严禁在保留树与立即面板之间运行两套焦点栈或两套 IME 组合态：
//! - **焦点**：`InputRouter` 维护统一有序的停靠点列表（可聚焦保留节点 + 声明可聚焦的面板）；
//! - **IME**：组合串与候选框矩形全部由 `InputRouter` 中央持有，面板每帧重建绝不吞字；
//! - **指针捕获**：面板调用 `capture_pointer()` 后，矩形外的 move/up 仍直送该面板直至 up/cancel。

use apex::components::{FocusMove, FocusOutcome, PanelImeEvent, RetainedNodeId};
use apex::core::Rect;

/// 停靠点类型：普通保留控件节点或嵌入的立即式面板。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusStopKind {
    /// 保留式控件节点。
    Retained,
    /// 立即式面板宿主节点（内部拥有独立 `FocusScope`）。
    ImmediatePanel,
}

/// 窗口焦点遍历序列中的单个停靠点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusStop {
    node: RetainedNodeId,
    kind: FocusStopKind,
    tab_index: u32,
}

impl FocusStop {
    /// 构造焦点停靠点。
    #[must_use]
    pub const fn new(node: RetainedNodeId, kind: FocusStopKind, tab_index: u32) -> Self {
        Self {
            node,
            kind,
            tab_index,
        }
    }

    /// 单一保留树中的稳定节点 ID。
    #[must_use]
    pub const fn node(&self) -> RetainedNodeId {
        self.node
    }

    /// 停靠点种类。
    #[must_use]
    pub const fn kind(&self) -> FocusStopKind {
        self.kind
    }

    /// 显式 `tab_index`。
    #[must_use]
    pub const fn tab_index(&self) -> u32 {
        self.tab_index
    }
}

/// 中央持有的 IME 组合态（跨立即/保留边界永不丢失）。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ImeSession {
    /// 当前组合目标节点。
    target: Option<RetainedNodeId>,
    /// 正在组合中的预编辑文本。
    preedit: String,
    /// 预编辑内光标字节位置。
    cursor: usize,
    /// 候选框锚定矩形（由面板 `ui.set_ime_rect` 或保留输入控件更新）。
    caret_rect: Option<Rect>,
    /// 变更计数器（供 `measure` 投机纯度校验断言零变化）。
    change_count: u64,
}

impl ImeSession {
    /// 更新预编辑组合串并返回待下发事件。
    pub fn update_preedit(
        &mut self,
        target: RetainedNodeId,
        text: impl Into<String>,
        cursor: usize,
    ) -> PanelImeEvent {
        let text = text.into();
        let clamped = cursor.min(text.len());
        self.target = Some(target);
        self.preedit = text.clone();
        self.cursor = clamped;
        self.change_count = self.change_count.saturating_add(1);
        PanelImeEvent::Preedit {
            text,
            cursor: clamped,
        }
    }

    /// 确认提交组合文本并清空预编辑态。
    pub fn commit(&mut self, text: impl Into<String>) -> Option<(RetainedNodeId, PanelImeEvent)> {
        let target = self.target?;
        let text = text.into();
        self.preedit.clear();
        self.cursor = 0;
        self.change_count = self.change_count.saturating_add(1);
        Some((target, PanelImeEvent::Commit(text)))
    }

    /// 强制取消组合态（焦点离开、弹窗抢焦或面板卸载时调用）。
    pub fn cancel(&mut self) -> Option<(RetainedNodeId, PanelImeEvent)> {
        let target = self.target.take()?;
        let had_preedit = !self.preedit.is_empty();
        self.preedit.clear();
        self.cursor = 0;
        self.caret_rect = None;
        if had_preedit {
            self.change_count = self.change_count.saturating_add(1);
            Some((target, PanelImeEvent::Cancel))
        } else {
            None
        }
    }

    /// 更新光标候选框矩形。
    pub fn set_caret_rect(&mut self, rect: Rect) {
        self.caret_rect = Some(rect);
    }

    /// 当前候选框矩形。
    #[must_use]
    pub const fn caret_rect(&self) -> Option<Rect> {
        self.caret_rect
    }

    /// 当前预编辑串。
    #[must_use]
    pub fn preedit(&self) -> &str {
        &self.preedit
    }

    /// 变更计数。
    #[must_use]
    pub const fn change_count(&self) -> u64 {
        self.change_count
    }
}

/// 指针事件路由目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerRouteTarget {
    /// 命中当前指针捕获持有者（即使指针已移出其矩形外）。
    Captured(RetainedNodeId),
    /// 命中普通几何测试节点。
    Hit(RetainedNodeId),
    /// 未命中任何节点。
    None,
}

/// 窗口级统一输入路由器（焦点停靠点 + 模态陷阱 + 中央 IME + 指针捕获）。
#[derive(Debug, Default)]
pub struct InputRouter {
    stops: Vec<FocusStop>,
    focused: Option<RetainedNodeId>,
    /// 模态弹窗栈：每层保存 `(弹窗内停靠点集合, 打开前焦点用于关闭还原)`。
    modal_stack: Vec<(Vec<FocusStop>, Option<RetainedNodeId>)>,
    /// 当前跨边界指针捕获节点。
    pointer_capture: Option<RetainedNodeId>,
    /// 中央 IME 状态机。
    ime: ImeSession,
    /// 焦点变更计数（供投机 measure 纯度校验）。
    focus_changes: u64,
}

impl InputRouter {
    /// 设置当前窗口的规范化焦点停靠点列表（自动按 `tab_index > 0` 优先、其余保自然序稳定排序）。
    pub fn set_focus_stops(&mut self, mut stops: Vec<FocusStop>) {
        stops.sort_by_key(|s| {
            if s.tab_index == 0 {
                (1u8, 0u32)
            } else {
                (0u8, s.tab_index)
            }
        });
        self.stops = stops;
    }

    /// 当前生效的停靠点列表（有模态弹窗时仅限顶层弹窗内焦点陷阱）。
    #[must_use]
    pub fn active_stops(&self) -> &[FocusStop] {
        self.modal_stack
            .last()
            .map_or(self.stops.as_slice(), |(stops, _)| stops.as_slice())
    }

    /// 当前焦点节点。
    #[must_use]
    pub const fn focused(&self) -> Option<RetainedNodeId> {
        self.focused
    }

    /// 焦点变更次数。
    #[must_use]
    pub const fn focus_changes(&self) -> u64 {
        self.focus_changes
    }

    /// 访问中央 IME 状态机。
    #[must_use]
    pub const fn ime(&self) -> &ImeSession {
        &self.ime
    }

    /// 可变访问中央 IME 状态机。
    pub fn ime_mut(&mut self) -> &mut ImeSession {
        &mut self.ime
    }

    /// 显式聚焦某个停靠点，若焦点变化自动取消旧节点的 IME 组合。
    pub fn focus(
        &mut self,
        target: Option<RetainedNodeId>,
    ) -> Option<(RetainedNodeId, PanelImeEvent)> {
        if self.focused == target {
            return None;
        }
        let cancelled = self.ime.cancel();
        self.focused = target;
        self.focus_changes = self.focus_changes.saturating_add(1);
        cancelled
    }

    /// 打开模态弹窗：保存当前焦点并激活弹窗内焦点陷阱，聚焦首个停靠点。
    pub fn push_modal(
        &mut self,
        mut modal_stops: Vec<FocusStop>,
    ) -> Option<(RetainedNodeId, PanelImeEvent)> {
        modal_stops.sort_by_key(|s| {
            if s.tab_index == 0 {
                (1u8, 0u32)
            } else {
                (0u8, s.tab_index)
            }
        });
        let previous = self.focused;
        let first = modal_stops.first().map(|s| s.node);
        self.modal_stack.push((modal_stops, previous));
        self.focus(first)
    }

    /// 关闭模态弹窗：焦点自动还原到打开前的节点（§2.3.5 #5 / §9.4 Dialog 契约）。
    pub fn pop_modal(&mut self) -> Option<(RetainedNodeId, PanelImeEvent)> {
        let (_, restore) = self.modal_stack.pop()?;
        self.focus(restore)
    }

    /// 统一跨边界 Tab / Shift+Tab 导航（见 §2.3.4.4 焦点协议）。
    ///
    /// `panel_step` 由调用方桥接到对应立即面板的 `dispatch_focus_move`：
    /// - 当焦点位于立即面板内部时先询问面板；返回 `Moved` 则留在面板内；
    /// - 返回 `Exhausted` 时由 `InputRouter` 切到相邻停靠点，若相邻也是立即面板则发送 `First`/`Last`。
    pub fn tab_move(
        &mut self,
        backward: bool,
        mut panel_step: impl FnMut(RetainedNodeId, FocusMove) -> FocusOutcome,
    ) -> (
        Option<RetainedNodeId>,
        Option<(RetainedNodeId, PanelImeEvent)>,
    ) {
        let stops = self.active_stops().to_vec();
        if stops.is_empty() {
            return (None, None);
        }

        // 若当前焦点在立即面板中，优先在面板内部移动。
        if let Some(cur) = self.focused
            && let Some(stop) = stops.iter().find(|s| s.node == cur)
            && stop.kind == FocusStopKind::ImmediatePanel
        {
            let mv = if backward {
                FocusMove::Prev
            } else {
                FocusMove::Next
            };
            if panel_step(cur, mv) == FocusOutcome::Moved {
                return (Some(cur), None);
            }
        }

        let cur_idx = self
            .focused
            .and_then(|f| stops.iter().position(|s| s.node == f));
        let len = stops.len();
        let next_idx = match cur_idx {
            None => {
                if backward {
                    len - 1
                } else {
                    0
                }
            }
            Some(i) => {
                if backward {
                    (i + len - 1) % len
                } else {
                    (i + 1) % len
                }
            }
        };

        // 环形遍历寻找下一个可接受焦点的停靠点（跳过内部空项的不可聚焦面板）。
        for step in 0..len {
            let idx = if backward {
                (next_idx + len - step) % len
            } else {
                (next_idx + step) % len
            };
            let stop = stops[idx];
            if stop.kind == FocusStopKind::ImmediatePanel {
                let entry = if backward {
                    FocusMove::Last
                } else {
                    FocusMove::First
                };
                if panel_step(stop.node, entry) == FocusOutcome::Exhausted {
                    continue;
                }
            }
            let ime_cancel = self.focus(Some(stop.node));
            return (Some(stop.node), ime_cancel);
        }
        (self.focused, None)
    }

    /// 开始跨边界指针捕获（例如滑块拖出面板、跨面板拖拽）。
    pub fn capture_pointer(&mut self, owner: RetainedNodeId) {
        self.pointer_capture = Some(owner);
    }

    /// 释放指针捕获（pointer up / cancel 时调用）。
    pub fn release_pointer_capture(&mut self) {
        self.pointer_capture = None;
    }

    /// 当前指针捕获持有者。
    #[must_use]
    pub const fn pointer_capture(&self) -> Option<RetainedNodeId> {
        self.pointer_capture
    }

    /// 路由指针事件：存在捕获时无视几何边界直送捕获面板；否则交付命中节点。
    #[must_use]
    pub fn route_pointer(&self, hit_node: Option<RetainedNodeId>) -> PointerRouteTarget {
        if let Some(captured) = self.pointer_capture {
            PointerRouteTarget::Captured(captured)
        } else if let Some(hit) = hit_node {
            PointerRouteTarget::Hit(hit)
        } else {
            PointerRouteTarget::None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use apex::components::{FocusScope, NodeKind, NodeProps, RetainedElement, RetainedTree};

    use super::*;

    fn setup_nodes() -> (RetainedTree, RetainedNodeId, RetainedNodeId, RetainedNodeId) {
        let mut tree = RetainedTree::default();
        let root = tree.root();
        let elems = vec![
            RetainedElement::new(NodeKind::Button, Arc::new(NodeProps::with_label("before")))
                .with_key("before"),
            RetainedElement::new(NodeKind::Panel, Arc::new(NodeProps::with_label("panel")))
                .with_key("panel"),
            RetainedElement::new(NodeKind::Button, Arc::new(NodeProps::with_label("after")))
                .with_key("after"),
        ];
        let _ = tree.reconcile_children(root, &elems);
        let children = tree
            .get(root)
            .map(|n| n.children().to_vec())
            .unwrap_or_default();
        (tree, children[0], children[1], children[2])
    }

    #[test]
    fn cross_boundary_tab_and_modal_focus_trap_restore_work_consistently() {
        let (_tree, before, panel, after) = setup_nodes();
        let mut router = InputRouter::default();
        router.set_focus_stops(vec![
            FocusStop {
                node: before,
                kind: FocusStopKind::Retained,
                tab_index: 0,
            },
            FocusStop {
                node: panel,
                kind: FocusStopKind::ImmediatePanel,
                tab_index: 0,
            },
            FocusStop {
                node: after,
                kind: FocusStopKind::Retained,
                tab_index: 0,
            },
        ]);

        let mut panel_scope = FocusScope::default();
        panel_scope.set_item_count(2);

        // Tab 序列：before → panel[0] → panel[1] → after → before。
        let step_next = |router: &mut InputRouter, scope: &mut FocusScope| {
            router
                .tab_move(false, |id, mv| {
                    if id == panel {
                        scope.apply_move(mv)
                    } else {
                        FocusOutcome::Exhausted
                    }
                })
                .0
        };
        assert_eq!(step_next(&mut router, &mut panel_scope), Some(before));
        assert_eq!(step_next(&mut router, &mut panel_scope), Some(panel));
        assert_eq!(panel_scope.active(), Some(0));
        assert_eq!(step_next(&mut router, &mut panel_scope), Some(panel));
        assert_eq!(panel_scope.active(), Some(1));
        assert_eq!(step_next(&mut router, &mut panel_scope), Some(after));

        // 打开弹窗抢焦点并在关闭后准确还原到 after。
        router.push_modal(vec![FocusStop {
            node: before,
            kind: FocusStopKind::Retained,
            tab_index: 0,
        }]);
        assert_eq!(router.focused(), Some(before));
        router.pop_modal();
        assert_eq!(router.focused(), Some(after));
    }

    #[test]
    fn central_ime_and_pointer_capture_survive_across_panel_boundaries() {
        let (_tree, before, panel, after) = setup_nodes();
        let mut router = InputRouter::default();
        router.focus(Some(panel));

        // 中央 IME 组合：面板每帧重建不影响 preedit。
        let ev = router.ime_mut().update_preedit(panel, "nihao", 5);
        assert_eq!(
            ev,
            PanelImeEvent::Preedit {
                text: String::from("nihao"),
                cursor: 5
            }
        );
        // 焦点离开面板时自动向原面板发送 Cancel，防丢字/防串入下一输入框。
        let cancelled = router.focus(Some(after));
        assert_eq!(cancelled, Some((panel, PanelImeEvent::Cancel)));
        assert_eq!(router.ime().preedit(), "");

        // 指针捕获：即使指针移出矩形外（hit = Some(before) 或 None），事件仍直送 panel。
        router.capture_pointer(panel);
        assert_eq!(
            router.route_pointer(Some(before)),
            PointerRouteTarget::Captured(panel)
        );
        assert_eq!(
            router.route_pointer(None),
            PointerRouteTarget::Captured(panel)
        );
        router.release_pointer_capture();
        assert_eq!(
            router.route_pointer(Some(before)),
            PointerRouteTarget::Hit(before)
        );
    }
}
