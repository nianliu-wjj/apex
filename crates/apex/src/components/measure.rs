//! 立即面板 v2 自适应 measure 协议（见 `docs/apex-optimization-requirements.md` §2.3.4.5，决策 A8）。
//!
//! 三阶段清晰分离：
//! 1. `measure(&state, &mut MeasureCtx, Constraints) -> Option<MeasureSize>`：纯函数，可被父级 flex/grid
//!    投机调用多次；`MeasureCtx` 类型级隔离，不暴露 input/focus/scroll/draw/repaint；
//! 2. `arrange(&mut state, &mut PanelCtx, Rect)`：仅接收最终矩形，不做布局计算；
//! 3. `frame(&mut state, &mut PanelUi)`：唯一允许产生绘制副作用的阶段，超界强制裁剪。

use std::collections::HashMap;

use apex::core::{Rect, Rgba};
use apex::scene::{Fill, Primitive, Quad};
use apex::text::{TextStyle, TextSystem};

use crate::components::Theme;

/// 逻辑尺寸（独立于 Taffy 内部类型，便于纯函数约束钳制与哈希缓存）。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct MeasureSize {
    pub(crate) width: f32,
    pub(crate) height: f32,
}

impl MeasureSize {
    /// 零尺寸。
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// 构造逻辑尺寸。
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// 逻辑宽度。
    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    /// 逻辑高度。
    #[must_use]
    pub const fn height(self) -> f32 {
        self.height
    }

    /// 是否为有限非负尺寸。
    #[must_use]
    pub fn is_finite_non_negative(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width >= 0.0 && self.height >= 0.0
    }
}

/// 父级下发的布局约束（语义与 Flutter / Taffy 一致，见 §2.3.4.5）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constraints {
    pub(crate) min: MeasureSize,
    pub(crate) max: MeasureSize,
}

impl Constraints {
    /// 构造布局约束。
    #[must_use]
    pub const fn new(min: MeasureSize, max: MeasureSize) -> Self {
        Self { min, max }
    }

    /// 最小允许尺寸。
    #[must_use]
    pub const fn min(self) -> MeasureSize {
        self.min
    }

    /// 最大允许尺寸。
    #[must_use]
    pub const fn max(self) -> MeasureSize {
        self.max
    }
    /// 严格固定约束（`min == max`）。
    #[must_use]
    pub const fn tight(size: MeasureSize) -> Self {
        Self {
            min: size,
            max: size,
        }
    }

    /// 宽松上界约束（`min == 0`）。
    #[must_use]
    pub const fn loose(max: MeasureSize) -> Self {
        Self {
            min: MeasureSize::ZERO,
            max,
        }
    }

    /// 无界约束（面板必须返回有限首选尺寸）。
    #[must_use]
    pub const fn unbounded() -> Self {
        Self {
            min: MeasureSize::ZERO,
            max: MeasureSize::new(f32::INFINITY, f32::INFINITY),
        }
    }

    /// 校验约束合法性（`min <= max` 且非 NaN）。
    #[must_use]
    pub fn is_valid(self) -> bool {
        !self.min.width.is_nan()
            && !self.min.height.is_nan()
            && !self.max.width.is_nan()
            && !self.max.height.is_nan()
            && self.min.width >= 0.0
            && self.min.height >= 0.0
            && self.min.width <= self.max.width
            && self.min.height <= self.max.height
    }

    /// 将任意测量结果安全钳制到当前约束区间内；非有限值按 `min` 兜底。
    #[must_use]
    pub fn constrain(self, size: MeasureSize) -> MeasureSize {
        let w = if size.width.is_finite() {
            size.width.clamp(self.min.width, self.max.width)
        } else {
            self.min.width
        };
        let h = if size.height.is_finite() {
            size.height.clamp(self.min.height, self.max.height)
        } else {
            self.min.height
        };
        MeasureSize::new(w, h)
    }

    /// 转换为可用于单帧布局过程缓存的位精确键。
    #[must_use]
    pub fn cache_key(self) -> [u32; 4] {
        [
            self.min.width.to_bits(),
            self.min.height.to_bits(),
            self.max.width.to_bits(),
            self.max.height.to_bits(),
        ]
    }
}

/// 纯测量上下文（类型系统强制纯度：故意不提供 input / focus / scroll / draw / repaint）。
pub struct MeasureCtx<'a> {
    theme: &'a Theme,
    text: &'a mut TextSystem,
    scale: f32,
}

impl<'a> MeasureCtx<'a> {
    /// 创建只读测量上下文。
    #[must_use]
    pub fn new(theme: &'a Theme, text: &'a mut TextSystem, scale: f32) -> Self {
        Self {
            theme,
            text,
            scale: if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            },
        }
    }

    /// 访问当前主题（只读）。
    pub const fn theme(&self) -> &Theme {
        self.theme
    }

    /// 当前监视器缩放倍率。
    #[must_use]
    pub const fn scale_factor(&self) -> f32 {
        self.scale
    }

    /// 访问共享的 `TextSystem` 进行文本测量（自动命中 `TextSystem` 缓存）。
    pub fn text_mut(&mut self) -> &mut TextSystem {
        self.text
    }

    /// 在给定最大宽度下测量一段文本的逻辑尺寸。
    pub fn measure_text(
        &mut self,
        content: &str,
        style: TextStyle<'_>,
        max_width: f32,
    ) -> MeasureSize {
        let wrap = (max_width.is_finite() && max_width > 0.0).then_some(max_width);
        match self.text.shape(content, style, wrap) {
            Ok(shaped) => {
                let [w, h] = shaped.size();
                MeasureSize::new(w, h)
            }
            Err(_) => MeasureSize::ZERO,
        }
    }
}

/// 面板绘制接收器抽象：让双模布局函数 `layout_content` 在 measure 阶段零绘制、frame 阶段真绘制。
pub trait DrawSink {
    /// 填充一个圆角矩形。
    fn fill_rect(&mut self, rect: Rect, color: Rgba, radius: f32);
    /// 提交一条任意场景图元。
    fn push_primitive(&mut self, primitive: Primitive);
}

/// measure 阶段使用的空接收器：丢弃所有绘制指令，无任何副作用与分配。
#[derive(Debug, Default, Clone, Copy)]
pub struct NullDrawSink;

impl DrawSink for NullDrawSink {
    fn fill_rect(&mut self, _rect: Rect, _color: Rgba, _radius: f32) {}
    fn push_primitive(&mut self, _primitive: Primitive) {}
}

/// frame 阶段使用的真实绘制列表，并在超界时自动按宿主矩形裁剪（§2.3.4.5）。
#[derive(Debug, Default, Clone)]
pub struct ClippedDrawList {
    clip: Option<Rect>,
    primitives: Vec<Primitive>,
    overflow_detected: bool,
}

impl ClippedDrawList {
    /// 以宿主边界创建带自动裁剪检测的绘制列表。
    #[must_use]
    pub const fn with_clip(clip: Rect) -> Self {
        Self {
            clip: Some(clip),
            primitives: Vec::new(),
            overflow_detected: false,
        }
    }

    /// 已录制的图元列表。
    #[must_use]
    pub fn primitives(&self) -> &[Primitive] {
        &self.primitives
    }

    /// 本帧是否检测到面板越界绘制（debug 告警 + release 强制裁剪）。
    #[must_use]
    pub const fn overflow_detected(&self) -> bool {
        self.overflow_detected
    }

    /// 宿主裁剪矩形。
    #[must_use]
    pub const fn clip_rect(&self) -> Option<Rect> {
        self.clip
    }
}

impl DrawSink for ClippedDrawList {
    fn fill_rect(&mut self, rect: Rect, color: Rgba, radius: f32) {
        let effective = match self.clip {
            Some(clip) => {
                let [rl, rt, rr, rb] = rect.edges();
                let [cl, ct, cr, cb] = clip.edges();
                if rl < cl - 0.01 || rt < ct - 0.01 || rr > cr + 0.01 || rb > cb + 0.01 {
                    self.overflow_detected = true;
                }
                match rect.intersect(clip) {
                    Some(clipped) => clipped,
                    None => return,
                }
            }
            None => rect,
        };
        self.primitives.push(
            Quad::new(effective, Fill::Solid(color))
                .rounded(radius)
                .into(),
        );
    }

    fn push_primitive(&mut self, primitive: Primitive) {
        self.primitives.push(primitive);
    }
}

/// 面板帧输入只读快照（measure 阶段恒为 `None`，从根源杜绝布局依赖悬停）。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PanelInputSnapshot {
    pub(crate) pointer_pos: Option<[f32; 2]>,
    pub(crate) primary_down: bool,
}

impl PanelInputSnapshot {
    /// 构造帧输入快照。
    #[must_use]
    pub const fn new(pointer_pos: Option<[f32; 2]>, primary_down: bool) -> Self {
        Self {
            pointer_pos,
            primary_down,
        }
    }

    /// 当前指针逻辑坐标。
    #[must_use]
    pub const fn pointer_pos(&self) -> Option<[f32; 2]> {
        self.pointer_pos
    }

    /// 主键是否按下。
    #[must_use]
    pub const fn primary_down(&self) -> bool {
        self.primary_down
    }
}

/// 双模布局 I/O trait（见 §2.3.4.5 共享布局代码）：面板作者只需写一份 `layout_content`。
pub trait LayoutIo {
    /// 共享文本系统。
    fn text(&mut self) -> &mut TextSystem;
    /// 绘制出口（measure 阶段返回 [`NullDrawSink`]）。
    fn draw(&mut self) -> &mut dyn DrawSink;
    /// 本帧输入快照（measure 阶段恒返回 `None`）。
    fn input(&self) -> Option<&PanelInputSnapshot>;
}

/// Measure 模式下的 [`LayoutIo`] 实现。
pub struct MeasureLayoutIo<'a> {
    text: &'a mut TextSystem,
    sink: NullDrawSink,
}

impl<'a> MeasureLayoutIo<'a> {
    /// 构造 measure 模式 I/O。
    #[must_use]
    pub fn new(text: &'a mut TextSystem) -> Self {
        Self {
            text,
            sink: NullDrawSink,
        }
    }
}

impl LayoutIo for MeasureLayoutIo<'_> {
    fn text(&mut self) -> &mut TextSystem {
        self.text
    }
    fn draw(&mut self) -> &mut dyn DrawSink {
        &mut self.sink
    }
    fn input(&self) -> Option<&PanelInputSnapshot> {
        None
    }
}

/// Frame 模式下的 [`LayoutIo`] 实现。
pub struct FrameLayoutIo<'a> {
    text: &'a mut TextSystem,
    sink: &'a mut ClippedDrawList,
    input: &'a PanelInputSnapshot,
}

impl<'a> FrameLayoutIo<'a> {
    /// 构造 frame 模式 I/O。
    #[must_use]
    pub fn new(
        text: &'a mut TextSystem,
        sink: &'a mut ClippedDrawList,
        input: &'a PanelInputSnapshot,
    ) -> Self {
        Self { text, sink, input }
    }
}

impl LayoutIo for FrameLayoutIo<'_> {
    fn text(&mut self) -> &mut TextSystem {
        self.text
    }
    fn draw(&mut self) -> &mut dyn DrawSink {
        self.sink
    }
    fn input(&self) -> Option<&PanelInputSnapshot> {
        Some(self.input)
    }
}

/// 投机测量负面清单计数器（用于验证 measure 期间焦点/滚动/IME 计数器绝对无变化，见 §2.3.4.5）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PurityCounters {
    pub(crate) focus_changes: u64,
    pub(crate) scroll_changes: u64,
    pub(crate) ime_changes: u64,
}

impl PurityCounters {
    /// 构造计数器快照。
    #[must_use]
    pub const fn new(focus_changes: u64, scroll_changes: u64, ime_changes: u64) -> Self {
        Self {
            focus_changes,
            scroll_changes,
            ime_changes,
        }
    }

    /// 焦点变更次数。
    #[must_use]
    pub const fn focus_changes(&self) -> u64 {
        self.focus_changes
    }

    /// 滚动变更次数。
    #[must_use]
    pub const fn scroll_changes(&self) -> u64 {
        self.scroll_changes
    }

    /// IME 组合变更次数。
    #[must_use]
    pub const fn ime_changes(&self) -> u64 {
        self.ime_changes
    }
}

/// 单次布局过程内临时测量缓存（同约束父级反复试探不重跑；跨帧清空，零失效风险，见 §2.3.4.5）。
#[derive(Debug, Default)]
pub struct PassMeasureCache {
    entries: HashMap<[u32; 4], MeasureSize>,
    hits: u64,
    misses: u64,
}

impl PassMeasureCache {
    /// 查询或执行测量并缓存结果（仅限同一次布局 pass 有效）。
    pub fn get_or_measure(
        &mut self,
        constraints: Constraints,
        f: impl FnOnce(Constraints) -> MeasureSize,
    ) -> MeasureSize {
        let key = constraints.cache_key();
        if let Some(&cached) = self.entries.get(&key) {
            self.hits = self.hits.saturating_add(1);
            return cached;
        }
        self.misses = self.misses.saturating_add(1);
        let measured = constraints.constrain(f(constraints));
        self.entries.insert(key, measured);
        measured
    }

    /// 每次新布局 pass 开始前清空缓存。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 命中次数。
    #[must_use]
    pub const fn hits(&self) -> u64 {
        self.hits
    }

    /// 未命中次数。
    #[must_use]
    pub const fn misses(&self) -> u64 {
        self.misses
    }
}
