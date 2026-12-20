//! 基于消息签名的组件通信模型（见 `docs/apex-optimization-requirements.md` §2.3.4.3）。
//!
//! 控件属性只传递轻量可克隆的 `Option<M>` 消息值，而不在回调闭包中捕获 `&mut self`，
//! 从而在 Rust 中彻底绕开借用冲突，同时保持纯数据属性包的 `PartialEq` 判等能力。

use std::collections::VecDeque;
use std::fmt::Debug;
use std::sync::Arc;

/// 消息派发上下文（供 [`MessageComponent::update`] 发出后续内部消息或请求重绘/布局）。
#[derive(Debug)]
pub struct MessageCx<'a, M> {
    queue: &'a mut VecDeque<M>,
    repaint_requested: bool,
    layout_requested: bool,
}

impl<'a, M> MessageCx<'a, M> {
    /// 创建绑定到指定消息队列的上下文。
    #[must_use]
    pub fn new(queue: &'a mut VecDeque<M>) -> Self {
        Self {
            queue,
            repaint_requested: false,
            layout_requested: false,
        }
    }

    /// 排入一条后续消息（在同一事务的后续迭代中处理）。
    pub fn emit(&mut self, msg: M) {
        self.queue.push_back(msg);
    }

    /// 请求重绘当前组件所在子树。
    pub fn request_repaint(&mut self) {
        self.repaint_requested = true;
    }

    /// 请求重新布局当前组件所在子树（下帧生效，禁止同帧重排）。
    pub fn request_layout(&mut self) {
        self.layout_requested = true;
    }

    /// 是否已请求重绘。
    #[must_use]
    pub const fn repaint_requested(&self) -> bool {
        self.repaint_requested
    }

    /// 是否已请求重新布局。
    #[must_use]
    pub const fn layout_requested(&self) -> bool {
        self.layout_requested
    }
}

/// 消息驱动组件契约（见 §2.3.4.3）。
pub trait MessageComponent {
    /// 应用自定义消息枚举（必须可克隆，避免借用冲突）。
    type Msg: Clone + Debug;
    /// 不可变属性类型。
    type Props: Clone + PartialEq;

    /// 处理一条事件消息并更新组件状态。
    fn update(&mut self, msg: Self::Msg, cx: &mut MessageCx<'_, Self::Msg>);
}

/// 遵循消息签名的按钮属性示例（可直接作为 `Arc<MsgButtonProps<M>>` 做 `PartialEq` diff）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgButtonProps<M: Clone + PartialEq> {
    label: Arc<str>,
    on_click: Option<M>,
}

impl<M: Clone + PartialEq> MsgButtonProps<M> {
    /// 构造按钮消息属性。
    #[must_use]
    pub fn new(label: impl Into<Arc<str>>, on_click: Option<M>) -> Self {
        Self {
            label: label.into(),
            on_click,
        }
    }

    /// 按钮显示文本。
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// 点击时发出的值消息。
    #[must_use]
    pub const fn on_click(&self) -> Option<&M> {
        self.on_click.as_ref()
    }
}

/// 有界消息循环驱动器（防止消息自激导致死循环）。
#[derive(Debug)]
pub struct MessageBus<M> {
    queue: VecDeque<M>,
    max_per_tick: usize,
}

impl<M> Default for MessageBus<M> {
    fn default() -> Self {
        Self::new(1024)
    }
}

impl<M> MessageBus<M> {
    /// 用每帧最大消息处理上限创建消息总线。
    #[must_use]
    pub fn new(max_per_tick: usize) -> Self {
        Self {
            queue: VecDeque::new(),
            max_per_tick: max_per_tick.max(1),
        }
    }

    /// 推送一条外部或控件消息。
    pub fn push(&mut self, msg: M) {
        self.queue.push_back(msg);
    }

    /// 待处理消息数。
    #[must_use]
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// 将队列中消息批量驱动给目标 [`MessageComponent`]，返回 `(已处理条数, 需要重绘, 需要重排)`。
    pub fn drain<C>(&mut self, component: &mut C) -> (usize, bool, bool)
    where
        C: MessageComponent<Msg = M>,
        M: Clone + Debug,
    {
        let mut processed = 0usize;
        let mut repaint = false;
        let mut layout = false;
        while processed < self.max_per_tick {
            let Some(msg) = self.queue.pop_front() else {
                break;
            };
            let mut cx = MessageCx::new(&mut self.queue);
            component.update(msg, &mut cx);
            repaint |= cx.repaint_requested();
            layout |= cx.layout_requested();
            processed += 1;
        }
        (processed, repaint, layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum CounterMsg {
        Increment,
        Decrement,
        Double,
    }

    #[derive(Default)]
    struct Counter {
        value: i32,
    }

    impl MessageComponent for Counter {
        type Msg = CounterMsg;
        type Props = MsgButtonProps<CounterMsg>;

        fn update(&mut self, msg: Self::Msg, cx: &mut MessageCx<'_, Self::Msg>) {
            match msg {
                CounterMsg::Increment => {
                    self.value += 1;
                    cx.request_repaint();
                }
                CounterMsg::Decrement => {
                    self.value -= 1;
                    cx.request_repaint();
                }
                CounterMsg::Double => {
                    cx.emit(CounterMsg::Increment);
                    cx.emit(CounterMsg::Increment);
                }
            }
        }
    }

    #[test]
    fn message_bus_drains_chained_messages_without_closure_borrow_conflicts() {
        let mut bus = MessageBus::default();
        let mut counter = Counter::default();
        let props = MsgButtonProps {
            label: Arc::from("+2"),
            on_click: Some(CounterMsg::Double),
        };
        if let Some(msg) = props.on_click.clone() {
            bus.push(msg);
        }
        bus.push(CounterMsg::Decrement);
        let (count, repaint, layout) = bus.drain(&mut counter);
        assert_eq!(count, 4);
        assert_eq!(counter.value, 1);
        assert!(repaint);
        assert!(!layout);
    }
}
