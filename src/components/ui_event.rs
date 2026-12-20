//! 统一声明式 UI 事件订阅管线（`SUPPLEMENT_AND_OPTIMIZATION.md` §3.4 / #79）。
//!
//! 提供完整 [`UiEvent`]、三阶段传播（`Capture` → `Target` → `Bubble`）、[`EventCtx`]
//! 控制（`stop_propagation` / `prevent_default`）以及单回调 `catch_unwind` Panic 隔离，
//! 确保业务事件处理器异常不会中断其他监听器或拖垮 UI 线程。

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;

use apex::core::{NodeId, Point};

/// 事件传播阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventPhase {
    /// 捕获阶段（自根节点向目标节点向下传播）。
    Capture,
    /// 目标阶段（命中目标节点自身）。
    Target,
    /// 冒泡阶段（自目标节点向根节点向上传播）。
    Bubble,
}

/// 统一 UI 交互事件枚举（覆盖指针、右键、双击、悬停、拖拽、键盘、滚动、焦点与多指手势）。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum UiEvent {
    /// 主指针按下。
    Press {
        /// 窗口逻辑坐标。
        position: Point,
    },
    /// 主指针抬起。
    Release {
        /// 窗口逻辑坐标。
        position: Point,
    },
    /// 单击激活。
    Click {
        /// 窗口逻辑坐标。
        position: Point,
        /// 连续点击计数（1=单击，2=双击，3=三击）。
        count: u8,
    },
    /// 右键上下文点击。
    RightClick {
        /// 窗口逻辑坐标。
        position: Point,
    },
    /// 双击 / 智能双击手势。
    DoubleTap {
        /// 窗口逻辑坐标。
        position: Point,
    },
    /// 指针进入节点。
    HoverEnter,
    /// 指针离开节点。
    HoverLeave,
    /// 开始拖拽。
    DragStart {
        /// 起始逻辑坐标。
        position: Point,
    },
    /// 拖拽移动。
    DragMove {
        /// 当前逻辑坐标。
        position: Point,
    },
    /// 拖拽结束。
    DragEnd {
        /// 结束逻辑坐标。
        position: Point,
    },
    /// 外部文件拖入投放。
    Drop {
        /// 投放的文件路径列表。
        paths: Vec<PathBuf>,
    },
    /// 键盘按键按下。
    KeyDown {
        /// 键名表示。
        key: String,
    },
    /// 滚轮/触控板滚动。
    Scroll {
        /// 横向/纵向逻辑滚动增量。
        delta: Point,
    },
    /// 获得键盘焦点。
    FocusGained,
    /// 失去键盘焦点。
    FocusLost,
    /// 双指捏合缩放手势。
    Pinch {
        /// 缩放增量。
        delta: f64,
    },
    /// 双指旋转手势。
    Rotate {
        /// 旋转增量（度）。
        degrees: f32,
    },
    /// 平移手势。
    Pan {
        /// 逻辑平移增量。
        delta: Point,
    },
    /// 压感笔/触摸归一化压力（`0.0..=1.0`）。
    PointerPressure {
        /// 接触点 ID。
        id: u64,
        /// 归一化压力值。
        pressure: f32,
    },
}

/// 传给事件订阅回调的可变上下文，支持停止传播与阻止默认行为。
#[derive(Debug, Clone, Copy)]
pub struct EventCtx {
    target: NodeId,
    current_target: NodeId,
    phase: EventPhase,
    stopped: bool,
    default_prevented: bool,
}

impl EventCtx {
    /// 原始命中目标节点 ID。
    #[must_use]
    pub const fn target(&self) -> NodeId {
        self.target
    }

    /// 当前正在执行回调的节点 ID。
    #[must_use]
    pub const fn current_target(&self) -> NodeId {
        self.current_target
    }

    /// 当前传播阶段（`Capture` / `Target` / `Bubble`）。
    #[must_use]
    pub const fn phase(&self) -> EventPhase {
        self.phase
    }

    /// 阻止事件继续向后续节点传播。
    pub const fn stop_propagation(&mut self) {
        self.stopped = true;
    }

    /// 标记已阻止默认控件行为。
    pub const fn prevent_default(&mut self) {
        self.default_prevented = true;
    }

    /// 是否已停止传播。
    #[must_use]
    pub const fn is_propagation_stopped(&self) -> bool {
        self.stopped
    }

    /// 是否已阻止默认行为。
    #[must_use]
    pub const fn is_default_prevented(&self) -> bool {
        self.default_prevented
    }
}

/// 事件派发统计结果。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DispatchReport {
    invoked: usize,
    panics_isolated: usize,
    default_prevented: bool,
}

impl DispatchReport {
    /// 本次派发实际调用的回调数。
    #[must_use]
    pub const fn invoked(self) -> usize {
        self.invoked
    }

    /// 本次派发捕获并隔离的回调 panic 次数。
    #[must_use]
    pub const fn panics_isolated(self) -> usize {
        self.panics_isolated
    }

    /// 是否有任意回调调用了 `prevent_default()`。
    #[must_use]
    pub const fn is_default_prevented(self) -> bool {
        self.default_prevented
    }
}

type UiEventListener = Rc<dyn Fn(&mut EventCtx, &UiEvent)>;

struct SubscriptionEntry {
    capture: bool,
    handler: UiEventListener,
}

/// 支持节点多槽订阅、Capture→Target→Bubble 三阶段传播与单回调 Panic 隔离的事件总线。
#[derive(Default)]
pub struct EventSubscriptionBus {
    listeners: HashMap<NodeId, Vec<SubscriptionEntry>>,
}

impl EventSubscriptionBus {
    /// 创建空事件订阅总线。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 为节点 `node` 注册事件监听器；`capture == true` 在捕获阶段触发，否则在目标/冒泡阶段触发。
    pub fn subscribe(
        &mut self,
        node: NodeId,
        capture: bool,
        handler: impl Fn(&mut EventCtx, &UiEvent) + 'static,
    ) {
        self.listeners
            .entry(node)
            .or_default()
            .push(SubscriptionEntry {
                capture,
                handler: Rc::new(handler),
            });
    }

    /// 注销指定节点的全部事件监听器（用于节点卸载清理）。
    pub fn unsubscribe_all(&mut self, node: NodeId) {
        self.listeners.remove(&node);
    }

    /// 沿 `path_from_root`（从根节点到目标节点，末元素为目标）执行完整三阶段事件派发。
    ///
    /// 每个回调都在 `catch_unwind` 中独立执行，单个回调发生 panic 时被记录隔离而不影响后续回调。
    #[must_use]
    pub fn dispatch(&self, path_from_root: &[NodeId], event: &UiEvent) -> DispatchReport {
        let Some(&target) = path_from_root.last() else {
            return DispatchReport::default();
        };
        let mut ctx = EventCtx {
            target,
            current_target: target,
            phase: EventPhase::Capture,
            stopped: false,
            default_prevented: false,
        };
        let mut report = DispatchReport::default();

        // 1. Capture 阶段（不含目标自身）
        for &node in &path_from_root[..path_from_root.len().saturating_sub(1)] {
            if ctx.stopped {
                break;
            }
            ctx.current_target = node;
            ctx.phase = EventPhase::Capture;
            self.run_node_listeners(node, true, &mut ctx, event, &mut report);
        }

        // 2. Target 阶段（先捕获监听、再普通监听）
        if !ctx.stopped {
            ctx.current_target = target;
            ctx.phase = EventPhase::Target;
            self.run_node_listeners(target, true, &mut ctx, event, &mut report);
            if !ctx.stopped {
                self.run_node_listeners(target, false, &mut ctx, event, &mut report);
            }
        }

        // 3. Bubble 阶段（从目标父节点一路回溯至根节点）
        if !ctx.stopped && path_from_root.len() > 1 {
            for &node in path_from_root[..path_from_root.len() - 1].iter().rev() {
                if ctx.stopped {
                    break;
                }
                ctx.current_target = node;
                ctx.phase = EventPhase::Bubble;
                self.run_node_listeners(node, false, &mut ctx, event, &mut report);
            }
        }

        report.default_prevented = ctx.default_prevented;
        report
    }

    fn run_node_listeners(
        &self,
        node: NodeId,
        capture: bool,
        ctx: &mut EventCtx,
        event: &UiEvent,
        report: &mut DispatchReport,
    ) {
        let Some(entries) = self.listeners.get(&node) else {
            return;
        };
        for entry in entries {
            if entry.capture != capture {
                continue;
            }
            report.invoked += 1;
            let handler = Rc::clone(&entry.handler);
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                handler(ctx, event);
            }));
            if outcome.is_err() {
                report.panics_isolated += 1;
                #[cfg(feature = "logging")]
                apex::log::error!(
                    target: "apex.components.ui_event",
                    phase = ?ctx.phase,
                    "isolated panic inside UiEvent subscriber callback"
                );
            }
            if ctx.stopped {
                break;
            }
        }
    }
}
