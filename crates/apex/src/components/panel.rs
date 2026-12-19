//! 立即式面板嵌入契约（见 `docs/apex-optimization-requirements.md` §2.3.4.4 & §2.3.4.5）。
//!
//! 严格遵循四项协议：
//! - **粒度 = 面板**：立即子树作为宿主节点挂在保留树中，复用父级约束、文本、焦点与无障碍；
//! - **三个全局状态住 core**：焦点、IME 组合态、指针捕获；面板只拿 [`PanelCtx`] 与 [`FocusScope`]；
//! - **反方向嵌入**：[`PanelUi::embed`] 允许立即面板内部保留子控件实例，未引用槽位延迟 1 帧销毁；
//! - **v2 三阶段**：`measure`（纯函数 + 投机双测一致性校验）→ `arrange` → `frame`。

use std::any::Any;
use std::collections::HashMap;
use std::hash::Hash;

use apex::core::{CursorStyle, Rect};
use apex::text::TextSystem;

use crate::components::Theme;
use crate::components::measure::{
    ClippedDrawList, Constraints, MeasureCtx, MeasureSize, PanelInputSnapshot, PassMeasureCache,
    PurityCounters,
};
use crate::components::node::{RetainedNodeId, StableKey};

/// 跨边界 Tab 焦点移动方向（见 §2.3.4.4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusMove {
    /// 移向下一个可聚焦项。
    Next,
    /// 移向上一个可聚焦项。
    Prev,
    /// 从面板入口聚焦第一项。
    First,
    /// 从面板末尾反向聚焦最后一项。
    Last,
}

/// 面板对焦点移动的响应。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusOutcome {
    /// 面板内部成功完成焦点转移。
    Moved,
    /// 面板内部已到尽头，交还 core 移向下一个停靠点。
    Exhausted,
}

/// 面板重绘策略（见 §2.3.3 / §2.3.4.4）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RepaintPolicy {
    /// 默认：仅在宿主矩形内收到输入或显式请求时重绘（空闲 0 帧）。
    #[default]
    OnInput,
    /// 每帧重绘（视频、动画、3D 视口）。
    Continuous,
    /// 仅在显式调用 `request_repaint` 时重绘。
    Manual,
}

/// 面板可接收的统一输入事件。
#[derive(Debug, Clone, PartialEq)]
pub enum PanelEvent {
    /// 指针移动（窗口逻辑坐标）。
    PointerMove([f32; 2]),
    /// 指针按下。
    PointerDown([f32; 2]),
    /// 指针抬起。
    PointerUp([f32; 2]),
    /// 指针取消（丢失捕获）。
    PointerCancel,
    /// 失去焦点通知（面板卸载或焦点离开时由 core 派发）。
    FocusLost,
    /// 文本输入或键盘符号。
    Text(String),
}

/// 中央 IME 组合态下发给聚焦面板的事件（组合串本身住在 core，面板每帧重建绝不丢字）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelImeEvent {
    /// 预编辑组合串更新。
    Preedit {
        /// 当前组合文本。
        text: String,
        /// 组合内光标字节偏移。
        cursor: usize,
    },
    /// 最终确认上屏文本。
    Commit(String),
    /// 焦点离开或面板卸载触发的强制取消。
    Cancel,
}

/// 面板事件响应（见 §2.3.4.4）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PanelResponse {
    pub(crate) handled: bool,
    pub(crate) request_focus: bool,
    pub(crate) request_repaint: bool,
    pub(crate) cursor: Option<CursorStyle>,
}

impl PanelResponse {
    /// 构造面板事件响应。
    #[must_use]
    pub const fn new(
        handled: bool,
        request_focus: bool,
        request_repaint: bool,
        cursor: Option<CursorStyle>,
    ) -> Self {
        Self {
            handled,
            request_focus,
            request_repaint,
            cursor,
        }
    }

    /// 标记是否消费事件。
    #[must_use]
    pub const fn with_handled(mut self, handled: bool) -> Self {
        self.handled = handled;
        self
    }

    /// 标记是否请求焦点。
    #[must_use]
    pub const fn with_request_focus(mut self, request_focus: bool) -> Self {
        self.request_focus = request_focus;
        self
    }

    /// 标记是否请求下帧重绘。
    #[must_use]
    pub const fn with_request_repaint(mut self, request_repaint: bool) -> Self {
        self.request_repaint = request_repaint;
        self
    }

    /// 设置光标样式覆盖。
    #[must_use]
    pub const fn with_cursor(mut self, cursor: Option<CursorStyle>) -> Self {
        self.cursor = cursor;
        self
    }

    /// 是否消费该事件。
    #[must_use]
    pub const fn handled(&self) -> bool {
        self.handled
    }

    /// 是否请求窗口级焦点。
    #[must_use]
    pub const fn request_focus(&self) -> bool {
        self.request_focus
    }

    /// 是否请求下帧重绘。
    #[must_use]
    pub const fn request_repaint(&self) -> bool {
        self.request_repaint
    }

    /// 光标样式覆盖。
    #[must_use]
    pub const fn cursor(&self) -> Option<CursorStyle> {
        self.cursor
    }
}

/// 面板控制面（故意不暴露保留树，防止破坏单一写入路径，见 §2.3.4.4）。
#[derive(Debug)]
pub struct PanelCtx {
    scale: f32,
    layout_requested: bool,
    repaint_requested: bool,
    pointer_captured: bool,
}

impl PanelCtx {
    /// 构造一帧控制面句柄。
    #[must_use]
    pub const fn new(scale: f32) -> Self {
        Self {
            scale,
            layout_requested: false,
            repaint_requested: false,
            pointer_captured: false,
        }
    }

    /// 请求下帧重新布局（禁止同帧重排，见 §2.3.4.5）。
    pub fn request_layout(&mut self) {
        self.layout_requested = true;
    }

    /// 请求重绘面板。
    pub fn request_repaint(&mut self) {
        self.repaint_requested = true;
    }

    /// 申请跨边界指针捕获（直到 pointer up / cancel 前所有指针事件直送本面板）。
    pub fn capture_pointer(&mut self) {
        self.pointer_captured = true;
    }

    /// 当前 DPI 缩放倍率。
    #[must_use]
    pub const fn scale_factor(&self) -> f32 {
        self.scale
    }

    /// 是否请求了重新布局。
    #[must_use]
    pub const fn layout_requested(&self) -> bool {
        self.layout_requested
    }

    /// 是否请求了重绘。
    #[must_use]
    pub const fn repaint_requested(&self) -> bool {
        self.repaint_requested
    }

    /// 是否请求了指针捕获。
    #[must_use]
    pub const fn pointer_captured(&self) -> bool {
        self.pointer_captured
    }
}

/// 面板内部索引式焦点作用域（见 §2.3.4.4）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FocusScope {
    item_count: usize,
    active_index: Option<usize>,
}

impl FocusScope {
    /// 声明当前面板内的可聚焦项数量。
    pub fn set_item_count(&mut self, count: usize) {
        self.item_count = count;
        if let Some(idx) = self.active_index
            && idx >= count
        {
            self.active_index = None;
        }
    }

    /// 当前面板内部聚焦项下标。
    #[must_use]
    pub const fn active(&self) -> Option<usize> {
        self.active_index
    }

    /// 清除面板内部焦点（跨边界离开时调用）。
    pub fn clear(&mut self) {
        self.active_index = None;
    }

    /// 处理 core 下发的跨边界焦点移动请求。
    pub fn apply_move(&mut self, movement: FocusMove) -> FocusOutcome {
        if self.item_count == 0 {
            self.active_index = None;
            return FocusOutcome::Exhausted;
        }
        match movement {
            FocusMove::First => {
                self.active_index = Some(0);
                FocusOutcome::Moved
            }
            FocusMove::Last => {
                self.active_index = Some(self.item_count - 1);
                FocusOutcome::Moved
            }
            FocusMove::Next => match self.active_index {
                None => {
                    self.active_index = Some(0);
                    FocusOutcome::Moved
                }
                Some(idx) if idx + 1 < self.item_count => {
                    self.active_index = Some(idx + 1);
                    FocusOutcome::Moved
                }
                Some(_) => {
                    self.active_index = None;
                    FocusOutcome::Exhausted
                }
            },
            FocusMove::Prev => match self.active_index {
                None => {
                    self.active_index = Some(self.item_count - 1);
                    FocusOutcome::Moved
                }
                Some(idx) if idx > 0 => {
                    self.active_index = Some(idx - 1);
                    FocusOutcome::Moved
                }
                Some(_) => {
                    self.active_index = None;
                    FocusOutcome::Exhausted
                }
            },
        }
    }
}

/// 面板无障碍增量导出记录。
#[derive(Debug, Clone, PartialEq)]
pub struct PanelA11yNode {
    key: StableKey,
    name: String,
    bounds: Rect,
}

impl PanelA11yNode {
    /// 局部稳定 ID。
    #[must_use]
    pub const fn key(&self) -> StableKey {
        self.key
    }

    /// 可访问名称。
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 逻辑矩形边界。
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }
}

/// 面板无障碍增量构造器（仅在 `Dirty::A11Y` 时调用）。
#[derive(Debug, Default)]
pub struct A11yBuilder {
    nodes: Vec<PanelA11yNode>,
}

impl A11yBuilder {
    /// 追加一个无障碍子节点。
    pub fn push(&mut self, key: StableKey, name: impl Into<String>, bounds: Rect) {
        self.nodes.push(PanelA11yNode {
            key,
            name: name.into(),
            bounds,
        });
    }

    /// 只读访问导出的无障碍节点列表。
    #[must_use]
    pub fn nodes(&self) -> &[PanelA11yNode] {
        &self.nodes
    }
}

/// 立即面板反方向嵌入的保留控件实例表（含两帧延迟销毁宽限，见 §2.3.4.4）。
#[derive(Debug, Default)]
pub struct EmbeddedSlotStore {
    frame: u64,
    slots: HashMap<StableKey, EmbeddedSlot>,
}

#[derive(Debug)]
struct EmbeddedSlot {
    instance: Box<dyn Any>,
    last_referenced_frame: u64,
    had_focus: bool,
}

impl EmbeddedSlotStore {
    /// 推进帧号。
    pub fn begin_frame(&mut self) {
        self.frame = self.frame.saturating_add(1);
    }

    /// 按面板内部稳定 ID 获取或初始化嵌入的保留控件状态。
    pub fn embed<T: 'static>(&mut self, id: impl Hash, init: impl FnOnce() -> T) -> &mut T {
        use std::collections::hash_map::Entry;
        let key = StableKey::new(id);
        let frame = self.frame;
        let slot = match self.slots.entry(key) {
            Entry::Occupied(mut occupied) => {
                if !occupied.get().instance.is::<T>() {
                    occupied.insert(EmbeddedSlot {
                        instance: Box::new(init()),
                        last_referenced_frame: frame,
                        had_focus: false,
                    });
                }
                occupied.into_mut()
            }
            Entry::Vacant(vacant) => vacant.insert(EmbeddedSlot {
                instance: Box::new(init()),
                last_referenced_frame: frame,
                had_focus: false,
            }),
        };
        slot.last_referenced_frame = frame;
        slot.instance
            .downcast_mut::<T>()
            .unwrap_or_else(|| unreachable!("embedded slot type verified above"))
    }

    /// 标记某个嵌入槽是否持有焦点（销毁前需触发 blur）。
    pub fn set_slot_focus(&mut self, id: impl Hash, focused: bool) {
        if let Some(slot) = self.slots.get_mut(&StableKey::new(id)) {
            slot.had_focus = focused;
        }
    }

    /// 帧末回收超过 1 帧未被本帧引用的槽位（延迟 1 帧容忍条件渲染抖动，返回 `(销毁数, 曾持焦点被 blur 数)`）。
    pub fn end_frame_gc(&mut self) -> (usize, usize) {
        let current = self.frame;
        let mut destroyed = 0usize;
        let mut blurred = 0usize;
        self.slots.retain(|_, slot| {
            // 当前帧引用过（diff == 0）或仅缺席 1 帧（diff == 1）均保留；
            // 连续 2 帧未引用（diff >= 2）才销毁。
            let keep = current.saturating_sub(slot.last_referenced_frame) <= 1;
            if !keep {
                destroyed += 1;
                if slot.had_focus {
                    blurred += 1;
                }
            }
            keep
        });
        (destroyed, blurred)
    }

    /// 当前存活的嵌入槽数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// 是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

/// 面板绘制阶段数据面（见 §2.3.4.4）：只读输入 + 共享 `TextSystem` + 裁剪绘制出口 + 焦点/IME/embed。
pub struct PanelUi<'a> {
    rect: Rect,
    input: &'a PanelInputSnapshot,
    theme: &'a Theme,
    text: &'a mut TextSystem,
    draw: &'a mut ClippedDrawList,
    focus: &'a mut FocusScope,
    /// 反方向嵌入保留控件的实例表。
    embedded: &'a mut EmbeddedSlotStore,
    /// 本帧上报给中央 IME 的光标矩形。
    ime_rect: Option<Rect>,
}

impl<'a> PanelUi<'a> {
    /// 宿主分配给本面板的最终逻辑矩形。
    #[must_use]
    pub const fn rect(&self) -> Rect {
        self.rect
    }

    /// 本帧输入快照。
    #[must_use]
    pub const fn input(&self) -> &PanelInputSnapshot {
        self.input
    }

    /// 当前主题。
    pub const fn theme(&self) -> &Theme {
        self.theme
    }

    /// 全局共享文本系统可变引用。
    pub fn text_mut(&mut self) -> &mut TextSystem {
        self.text
    }

    /// 带自动裁剪检测的绘制列表可变引用。
    pub fn draw_mut(&mut self) -> &mut ClippedDrawList {
        self.draw
    }

    /// 面板内部焦点作用域可变引用。
    pub fn focus_mut(&mut self) -> &mut FocusScope {
        self.focus
    }

    /// 同时借用文本、绘制列表与输入快照（避免字段拆借冲突）。
    pub fn io_parts(&mut self) -> (&mut TextSystem, &mut ClippedDrawList, &PanelInputSnapshot) {
        (self.text, self.draw, self.input)
    }

    /// 构造一帧 `PanelUi`。
    #[must_use]
    pub fn new(
        rect: Rect,
        input: &'a PanelInputSnapshot,
        theme: &'a Theme,
        text: &'a mut TextSystem,
        draw: &'a mut ClippedDrawList,
        focus: &'a mut FocusScope,
        embedded: &'a mut EmbeddedSlotStore,
    ) -> Self {
        Self {
            rect,
            input,
            theme,
            text,
            draw,
            focus,
            embedded,
            ime_rect: None,
        }
    }

    /// 向中央 `ImeSession` 报告当前文本光标候选框矩形（组合态住 core，见 §2.3.4.4）。
    pub fn set_ime_rect(&mut self, rect: Rect) {
        self.ime_rect = Some(rect);
    }

    /// 获取本帧上报的 IME 矩形。
    #[must_use]
    pub const fn ime_rect(&self) -> Option<Rect> {
        self.ime_rect
    }

    /// 反方向嵌入保留控件实例（按稳定 ID 跨帧持久化，缺席两帧自动销毁）。
    pub fn embed<T: 'static>(&mut self, id: impl Hash, init: impl FnOnce() -> T) -> &mut T {
        self.embedded.embed(id, init)
    }

    /// 访问面板局部私有状态（对齐 CPUI `ui.local::<T>`，与 `embed` 同生命周期）。
    pub fn local<T: 'static>(&mut self, key: impl Hash, init: impl FnOnce() -> T) -> &mut T {
        self.embedded.embed(key, init)
    }
}

/// 立即式面板 trait（完整涵盖 v1 固定矩形与 v2 `measure`/`arrange`/`frame` 三阶段，见 §2.3.4.5）。
pub trait ImmediatePanel {
    /// 随宿主 `RetainedNodeId` 持久化的面板状态，卸载即 Drop。
    type State: Default + 'static;

    /// 重绘策略（默认 `OnInput`，空闲 0 帧）。
    fn repaint_policy(&self) -> RepaintPolicy {
        RepaintPolicy::OnInput
    }

    /// v2 纯函数测量阶段：相同 `(state, constraints)` 必须返回相同尺寸，禁止副作用。
    /// 返回 `None` 表示采用 v1 固定矩形模式（填满宿主分配的矩形）。
    fn measure(
        &self,
        _state: &Self::State,
        _cx: &mut MeasureCtx<'_>,
        _constraints: Constraints,
    ) -> Option<MeasureSize> {
        None
    }

    /// v2 排布阶段：接收父级最终确定的矩形，不在此执行重型布局计算。
    fn arrange(&mut self, _state: &mut Self::State, _cx: &mut PanelCtx, _rect: Rect) {}

    /// 输入事件处理（已过捕获阶段）。
    fn event(
        &mut self,
        state: &mut Self::State,
        cx: &mut PanelCtx,
        ev: &PanelEvent,
    ) -> PanelResponse;

    /// 绘制阶段：唯一允许产出绘制命令的阶段，禁止超出 `ui.rect`。
    fn frame(&mut self, state: &mut Self::State, ui: &mut PanelUi<'_>);

    /// 跨边界 Tab 焦点导航（默认不可聚焦，直接返回 `Exhausted`）。
    fn focus_move(&mut self, _state: &mut Self::State, _movement: FocusMove) -> FocusOutcome {
        FocusOutcome::Exhausted
    }

    /// 中央 IME 组合/上屏/取消事件下发（仅当该面板持有焦点时调用）。
    fn ime(&mut self, _state: &mut Self::State, _ev: &PanelImeEvent) -> bool {
        false
    }

    /// 无障碍增量导出。
    fn accessibility(&self, _state: &Self::State, _out: &mut A11yBuilder) {}
}

/// 面板宿主：将任意 [`ImmediatePanel`] 绑定到单一保留树中的一个稳定节点。
pub struct PanelHost<P: ImmediatePanel> {
    key: StableKey,
    node: RetainedNodeId,
    /// 面板实例。
    panel: P,
    /// 持久化面板状态。
    state: P::State,
    /// 最近排布的最终矩形。
    rect: Option<Rect>,
    /// 面板内部焦点作用域。
    focus: FocusScope,
    /// 反方向嵌入槽存储。
    embedded: EmbeddedSlotStore,
    /// 单次布局 pass 测量缓存。
    measure_cache: PassMeasureCache,
    /// 脏重绘标记。
    dirty: bool,
}

impl<P: ImmediatePanel> PanelHost<P> {
    /// 稳定身份键。
    #[must_use]
    pub const fn key(&self) -> StableKey {
        self.key
    }

    /// 对应的保留树宿主节点 ID。
    #[must_use]
    pub const fn node(&self) -> RetainedNodeId {
        self.node
    }

    /// 将面板挂载到保留树宿主节点。
    #[must_use]
    pub fn new(node: RetainedNodeId, key: StableKey, panel: P) -> Self {
        Self {
            key,
            node,
            panel,
            state: P::State::default(),
            rect: None,
            focus: FocusScope::default(),
            embedded: EmbeddedSlotStore::default(),
            measure_cache: PassMeasureCache::default(),
            dirty: true,
        }
    }

    /// 只读访问面板持久化状态。
    #[must_use]
    pub const fn state(&self) -> &P::State {
        &self.state
    }

    /// 可变访问面板持久化状态。
    pub fn state_mut(&mut self) -> &mut P::State {
        &mut self.state
    }

    /// 面板当前分配到的最终矩形。
    #[must_use]
    pub const fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// 清空本轮布局 pass 测量缓存（每次新帧布局开始调用）。
    pub fn begin_layout_pass(&mut self) {
        self.measure_cache.clear();
    }

    /// 当前测量缓存命中统计（验证同约束试探不重跑）。
    #[must_use]
    pub const fn measure_cache_hits(&self) -> u64 {
        self.measure_cache.hits()
    }

    /// 执行 v2 测量，同时强制验证投机纯度（两次相同约束调用尺寸严格相等、且负面清单计数器零变化）。
    ///
    /// 返回 `Ok(None)` 表示 v1 固定矩形面板；返回 `Err` 表示违反纯度或约束非法。
    ///
    /// # Errors
    /// 约束非法、非有限结果、两次投机调用尺寸不一致或负面清单计数器发生变化时返回描述错误。
    pub fn measure_checked(
        &mut self,
        constraints: Constraints,
        theme: &Theme,
        text: &mut TextSystem,
        scale: f32,
        read_counters: impl Fn() -> PurityCounters,
    ) -> Result<Option<MeasureSize>, &'static str> {
        if !constraints.is_valid() {
            return Err("invalid constraints: min > max or NaN");
        }
        let before = read_counters();
        let mut cx1 = MeasureCtx::new(theme, text, scale);
        let first = self.panel.measure(&self.state, &mut cx1, constraints);
        let Some(first_size) = first else {
            return Ok(None);
        };
        if !first_size.is_finite_non_negative() {
            return Err("panel measure returned non-finite or negative size");
        }
        // 投机纯度断言：同 (state, constraints) 再测一次必须严格一致且无焦点/滚动/IME 副作用。
        let mut cx2 = MeasureCtx::new(theme, text, scale);
        let second_size = self
            .panel
            .measure(&self.state, &mut cx2, constraints)
            .ok_or("panel measure switched from Some to None on speculative call")?;
        let after = read_counters();
        if first_size != second_size {
            return Err(
                "speculative measure impurity: size differs for identical (state, constraints)",
            );
        }
        if before != after {
            return Err("speculative measure impurity: mutated focus/scroll/IME counters");
        }
        let clamped = self
            .measure_cache
            .get_or_measure(constraints, |_| first_size);
        Ok(Some(clamped))
    }

    /// 带 pass 缓存的常规测量入口（父级 flex/grid 反复试探同约束直接命中缓存）。
    pub fn measure_cached(
        &mut self,
        constraints: Constraints,
        theme: &Theme,
        text: &mut TextSystem,
        scale: f32,
    ) -> Option<MeasureSize> {
        let mut is_v2 = true;
        let measured = self.measure_cache.get_or_measure(constraints, |c| {
            let mut cx = MeasureCtx::new(theme, text, scale);
            match self.panel.measure(&self.state, &mut cx, c) {
                Some(sz) => sz,
                None => {
                    is_v2 = false;
                    MeasureSize::ZERO
                }
            }
        });
        is_v2.then_some(measured)
    }

    /// 排布阶段：记录最终矩形并通知面板。
    pub fn arrange(&mut self, rect: Rect, scale: f32) -> PanelCtx {
        if self.rect != Some(rect) {
            self.dirty = true;
        }
        self.rect = Some(rect);
        let mut cx = PanelCtx::new(scale);
        self.panel.arrange(&mut self.state, &mut cx, rect);
        if cx.repaint_requested() {
            self.dirty = true;
        }
        cx
    }

    /// 分发输入事件。
    pub fn dispatch_event(&mut self, ev: &PanelEvent, scale: f32) -> (PanelResponse, PanelCtx) {
        let mut cx = PanelCtx::new(scale);
        let resp = self.panel.event(&mut self.state, &mut cx, ev);
        if resp.request_repaint
            || cx.repaint_requested()
            || matches!(self.panel.repaint_policy(), RepaintPolicy::OnInput)
        {
            self.dirty = true;
        }
        (resp, cx)
    }

    /// 跨边界 Tab 焦点转发。
    pub fn dispatch_focus_move(&mut self, movement: FocusMove) -> FocusOutcome {
        let outcome = self.panel.focus_move(&mut self.state, movement);
        if outcome == FocusOutcome::Moved {
            self.dirty = true;
        }
        outcome
    }

    /// 中央 IME 事件转发。
    pub fn dispatch_ime(&mut self, ev: &PanelImeEvent) -> bool {
        let handled = self.panel.ime(&mut self.state, ev);
        if handled {
            self.dirty = true;
        }
        handled
    }

    /// 判断本帧是否需要调用 `frame()`（`OnInput`/`Manual` 空闲时返回 `false`，保证 0 帧）。
    #[must_use]
    pub fn needs_frame(&self) -> bool {
        match self.panel.repaint_policy() {
            RepaintPolicy::Continuous => true,
            RepaintPolicy::OnInput | RepaintPolicy::Manual => self.dirty,
        }
    }

    /// 执行绘制阶段，返回裁剪后的绘制列表、上报的 IME 光标矩形及本帧回收的嵌入槽计数。
    pub fn run_frame(
        &mut self,
        input: &PanelInputSnapshot,
        theme: &Theme,
        text: &mut TextSystem,
    ) -> Option<(ClippedDrawList, Option<Rect>, (usize, usize))> {
        let rect = self.rect?;
        self.embedded.begin_frame();
        let mut draw = ClippedDrawList::with_clip(rect);
        let ime_rect = {
            let mut ui = PanelUi::new(
                rect,
                input,
                theme,
                text,
                &mut draw,
                &mut self.focus,
                &mut self.embedded,
            );
            self.panel.frame(&mut self.state, &mut ui);
            ui.ime_rect()
        };
        let gc = self.embedded.end_frame_gc();
        self.dirty = false;
        Some((draw, ime_rect, gc))
    }

    /// 导出无障碍增量节点。
    #[must_use]
    pub fn export_a11y(&self) -> A11yBuilder {
        let mut out = A11yBuilder::default();
        self.panel.accessibility(&self.state, &mut out);
        out
    }
}
