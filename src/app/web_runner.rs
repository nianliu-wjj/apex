//! egui `eframe/src/web/web_runner.rs` 对标：浏览器宿主运行器的平台无关契约。
//!
//! 上游 WebRunner 的真实职责不止「每帧调用一次 app」：
//!
//! - `web_runner.rs:20` 在 `HTMLCanvasElement` 上创建 app，并接入 **text agent**（隐藏
//!   `<input>`/`<textarea>` 承担 IME 与键盘输入）；
//! - `ResizeObserver` 驱动画布尺寸，`devicePixelRatio` 变化需要重建像素缓冲；
//! - 浏览器事件（pointer/wheel/key）按 canvas 坐标系归一化后交给 app；
//! - `requestAnimationFrame` 驱动 tick，页面隐藏时必须停止；
//! - Canvas 上下文可能丢失（`webglcontextlost`）并要求重建全部 GPU 资源；
//! - 构建 DOM 无障碍镜像（a11y tree）供屏幕阅读器使用。
//!
//! 这些语义**全部可以先在平台无关层验证**。本模块把它们建模成一个可在无浏览器环境断言
//! 的状态机，由具体的 wasm/JS 适配器驱动；`host_driver` 继续负责实际的像素产出。

use apex::core::PhysicalSize;

/// 画布尺寸变化来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeSource {
    /// `ResizeObserver` 报告 CSS 像素尺寸变化。
    Observer,
    /// `devicePixelRatio` 变化（缩放、跨屏拖窗）。
    DevicePixelRatio,
    /// 宿主显式设置尺寸。
    Explicit,
}

/// 浏览器宿主的生命周期状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerState {
    /// 尚未启动（脚本未执行或已被销毁）。
    Idle,
    /// 正常驱动动画帧。
    Running,
    /// 页面不可见（`document.hidden`），应停止 rAF。
    Hidden,
    /// Canvas 上下文丢失，必须重建 GPU 资源后才能继续。
    ContextLost,
    /// 已销毁。
    Destroyed,
}

/// text agent 的焦点归属，决定 IME 组合事件送往哪里。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAgentFocus {
    /// 焦点在 canvas 上，键盘事件直接进 app。
    Canvas,
    /// 焦点在隐藏的 textarea 上，IME 组合与文本输入经它中转。
    TextArea,
    /// 焦点在其它 DOM 元素上，app 不接收键盘输入。
    External,
}

/// 一次画布尺寸解析的结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasMetrics {
    css_size: [f32; 2],
    dpr: f32,
    physical: PhysicalSize,
}

impl CanvasMetrics {
    /// 由 CSS 像素尺寸与 `devicePixelRatio` 解析出物理像素尺寸。
    ///
    /// 尺寸或 DPR 非法（非有限、非正）时返回 `None`，宿主应保持上一帧尺寸而不是产生
    /// 0 尺寸缓冲。
    #[must_use]
    pub fn resolve(css_size: [f32; 2], dpr: f32) -> Option<Self> {
        let [width, height] = css_size;
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return None;
        }
        if !dpr.is_finite() || dpr <= 0.0 {
            return None;
        }
        // 与浏览器行为一致：四舍五入到整数物理像素，且至少 1。
        let physical = PhysicalSize::new(
            ((width * dpr).round() as u32).max(1),
            ((height * dpr).round() as u32).max(1),
        );
        Some(Self {
            css_size,
            dpr,
            physical,
        })
    }

    /// CSS 像素尺寸。
    #[must_use]
    pub const fn css_size(self) -> [f32; 2] {
        self.css_size
    }

    /// 设备像素比。
    #[must_use]
    pub const fn dpr(self) -> f32 {
        self.dpr
    }

    /// 物理像素尺寸。
    #[must_use]
    pub const fn physical(self) -> PhysicalSize {
        self.physical
    }
}

/// a11y 镜像中的一条节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yMirrorNode {
    role: String,
    name: String,
}

impl A11yMirrorNode {
    /// 创建一条镜像节点。
    #[must_use]
    pub fn new(role: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            name: name.into(),
        }
    }

    /// ARIA 角色。
    #[must_use]
    pub fn role(&self) -> &str {
        &self.role
    }

    /// 可访问名称。
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// 浏览器宿主运行器状态机。
///
/// 不持有任何 DOM/Canvas 句柄；所有与浏览器的交互都通过宿主返回值告知适配器。
#[derive(Debug, Clone)]
pub struct WebRunner {
    state: RunnerState,
    metrics: Option<CanvasMetrics>,
    text_focus: TextAgentFocus,
    /// 是否需要在下一次 tick 前重建 GPU/Canvas 资源。
    needs_rebuild: bool,
    /// 是否需要重建 a11y 镜像。
    a11y_dirty: bool,
    a11y: Vec<A11yMirrorNode>,
    ticks: u64,
}

impl Default for WebRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl WebRunner {
    /// 创建未启动的运行器。
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: RunnerState::Idle,
            metrics: None,
            text_focus: TextAgentFocus::Canvas,
            needs_rebuild: false,
            a11y_dirty: true,
            a11y: Vec::new(),
            ticks: 0,
        }
    }

    /// 当前生命周期状态。
    #[must_use]
    pub const fn state(&self) -> RunnerState {
        self.state
    }

    /// 当前画布度量。
    #[must_use]
    pub const fn metrics(&self) -> Option<CanvasMetrics> {
        self.metrics
    }

    /// text agent 的焦点归属。
    #[must_use]
    pub const fn text_focus(&self) -> TextAgentFocus {
        self.text_focus
    }

    /// 是否需要在下次 tick 前重建资源。
    #[must_use]
    pub const fn needs_rebuild(&self) -> bool {
        self.needs_rebuild
    }

    /// 累计 tick 次数。
    #[must_use]
    pub const fn ticks(&self) -> u64 {
        self.ticks
    }

    /// 启动运行器。只有在 `Idle` 状态下有效。
    pub fn start(&mut self) -> bool {
        if self.state != RunnerState::Idle {
            return false;
        }
        self.state = RunnerState::Running;
        self.needs_rebuild = true;
        true
    }

    /// 报告一次画布尺寸变化。
    ///
    /// 返回物理尺寸是否真的改变。DPR 变化或尺寸变化都要求重建像素缓冲，因此会置位
    /// [`Self::needs_rebuild`]。
    pub fn resize(&mut self, source: ResizeSource, css_size: [f32; 2], dpr: f32) -> bool {
        let Some(next) = CanvasMetrics::resolve(css_size, dpr) else {
            // 非法度量被忽略，保持上一帧尺寸。
            return false;
        };
        let changed = self.metrics != Some(next);
        if changed {
            self.metrics = Some(next);
            // 任何尺寸或 DPR 变化都必须重建像素缓冲与 Canvas 后端资源。
            self.needs_rebuild = true;
            let _ = source;
        }
        changed
    }

    /// 页面可见性变化。隐藏时必须停止动画帧。
    pub fn set_visible(&mut self, visible: bool) -> bool {
        match (self.state, visible) {
            (RunnerState::Running, false) => {
                self.state = RunnerState::Hidden;
                true
            }
            (RunnerState::Hidden, true) => {
                self.state = RunnerState::Running;
                // 恢复后必须重建资源：隐藏期间浏览器可能已回收上下文。
                self.needs_rebuild = true;
                true
            }
            _ => false,
        }
    }

    /// Canvas 上下文丢失（`webglcontextlost`）。
    ///
    /// 运行器进入 [`RunnerState::ContextLost`]，所有 GPU 资源失效，必须等待
    /// [`Self::restore_context`] 才能继续 tick。
    pub fn lose_context(&mut self) -> bool {
        if self.state != RunnerState::Running && self.state != RunnerState::Hidden {
            return false;
        }
        self.state = RunnerState::ContextLost;
        self.needs_rebuild = true;
        true
    }

    /// Canvas 上下文恢复（`webglcontextrestored`），回到可运行状态。
    pub fn restore_context(&mut self) -> bool {
        if self.state != RunnerState::ContextLost {
            return false;
        }
        self.state = RunnerState::Running;
        self.needs_rebuild = true;
        true
    }

    /// 销毁运行器。
    pub fn destroy(&mut self) {
        self.state = RunnerState::Destroyed;
        self.needs_rebuild = false;
        self.a11y.clear();
        self.a11y_dirty = true;
    }

    /// 尝试消费一次动画帧 tick。
    ///
    /// 返回是否应当真正渲染。隐藏、上下文丢失或已销毁时返回 `false`，宿主不应占用 rAF。
    pub fn tick(&mut self) -> bool {
        if self.state != RunnerState::Running {
            return false;
        }
        self.ticks = self.ticks.wrapping_add(1);
        // 首帧或重建后的一次 tick 负责重建资源。
        self.needs_rebuild = false;
        true
    }

    /// 更新 text agent 焦点。只有 `TextArea` 处于焦点时才应启用 IME。
    pub fn set_text_focus(&mut self, focus: TextAgentFocus) -> bool {
        if self.text_focus == focus {
            return false;
        }
        self.text_focus = focus;
        true
    }

    /// 当前是否应当启用 IME 组合。
    #[must_use]
    pub const fn ime_enabled(&self) -> bool {
        matches!(self.text_focus, TextAgentFocus::TextArea)
    }

    /// 替换 a11y 镜像并标记为需要同步到 DOM。
    pub fn set_a11y(&mut self, nodes: Vec<A11yMirrorNode>) {
        self.a11y = nodes;
        self.a11y_dirty = true;
    }

    /// 取出待同步的 a11y 镜像；没有变化时返回 `None`。
    pub fn take_a11y(&mut self) -> Option<&[A11yMirrorNode]> {
        if !self.a11y_dirty {
            return None;
        }
        self.a11y_dirty = false;
        Some(&self.a11y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_metrics_round_to_physical_pixels_and_reject_invalid_input() {
        let metrics = CanvasMetrics::resolve([800.0, 600.0], 1.5).unwrap_or_else(|| unreachable!());
        assert_eq!(*metrics.physical().width(), 1200);
        assert_eq!(*metrics.physical().height(), 900);

        // 非整数结果四舍五入，且至少 1 像素。
        let tiny = CanvasMetrics::resolve([0.2, 0.2], 1.0).unwrap_or_else(|| unreachable!());
        assert_eq!(*tiny.physical().width(), 1);
        assert_eq!(*tiny.physical().height(), 1);

        // 非法输入被拒绝，避免 0 尺寸缓冲。
        assert!(CanvasMetrics::resolve([0.0, 100.0], 1.0).is_none());
        assert!(CanvasMetrics::resolve([100.0, 100.0], 0.0).is_none());
        assert!(CanvasMetrics::resolve([f32::NAN, 100.0], 1.0).is_none());
        assert!(CanvasMetrics::resolve([100.0, 100.0], f32::INFINITY).is_none());
    }

    #[test]
    fn resize_requires_rebuild_only_when_metrics_really_change() {
        let mut runner = WebRunner::new();
        assert!(runner.start());
        assert!(runner.needs_rebuild());
        assert!(runner.tick());
        assert!(!runner.needs_rebuild());

        // 首次 resize 建立度量：与「无度量」相比必然算变化。
        assert!(runner.resize(ResizeSource::Observer, [800.0, 600.0], 1.0));
        assert!(runner.needs_rebuild());
        assert!(runner.tick());

        // 相同度量不触发重建。
        assert!(!runner.resize(ResizeSource::Observer, [800.0, 600.0], 1.0));
        assert!(!runner.needs_rebuild());
        // 尺寸变化触发重建。
        assert!(runner.resize(ResizeSource::Observer, [1024.0, 768.0], 1.0));
        assert!(runner.needs_rebuild());
        assert!(runner.tick());
        // 仅 DPR 变化同样触发重建（物理像素变了）。
        assert!(runner.resize(ResizeSource::DevicePixelRatio, [1024.0, 768.0], 2.0));
        assert!(runner.needs_rebuild());
        // 非法度量被忽略，保持上一帧。
        assert!(!runner.resize(ResizeSource::Explicit, [0.0, 0.0], 1.0));
        assert_eq!(
            runner.metrics().map(CanvasMetrics::dpr),
            Some(2.0),
            "invalid resize must not clobber metrics"
        );
    }

    #[test]
    fn hidden_page_stops_ticks_and_resume_requires_rebuild() {
        let mut runner = WebRunner::new();
        assert!(runner.start());
        assert!(runner.tick());

        assert!(runner.set_visible(false));
        assert_eq!(runner.state(), RunnerState::Hidden);
        // 隐藏时不占用 rAF。
        assert!(!runner.tick());
        assert_eq!(runner.ticks(), 1);

        assert!(runner.set_visible(true));
        assert_eq!(runner.state(), RunnerState::Running);
        assert!(runner.needs_rebuild());
        assert!(runner.tick());
        // 重复设置同一可见性不产生变化。
        assert!(!runner.set_visible(true));
    }

    #[test]
    fn context_loss_blocks_ticks_until_restore_rebuilds_resources() {
        let mut runner = WebRunner::new();
        assert!(runner.start());
        assert!(runner.tick());

        assert!(runner.lose_context());
        assert_eq!(runner.state(), RunnerState::ContextLost);
        assert!(!runner.tick(), "lost context must not render");
        assert!(runner.needs_rebuild());

        assert!(runner.restore_context());
        assert_eq!(runner.state(), RunnerState::Running);
        assert!(runner.needs_rebuild());
        assert!(runner.tick());
        assert!(!runner.needs_rebuild());

        // 已恢复时再次恢复无效。
        assert!(!runner.restore_context());
        // 销毁后一切停止。
        runner.destroy();
        assert_eq!(runner.state(), RunnerState::Destroyed);
        assert!(!runner.tick());
        assert!(!runner.lose_context());
    }

    #[test]
    fn text_agent_focus_gates_ime_and_reports_changes() {
        let mut runner = WebRunner::new();
        assert_eq!(runner.text_focus(), TextAgentFocus::Canvas);
        assert!(!runner.ime_enabled());

        // 只有 textarea 焦点时启用 IME。
        assert!(runner.set_text_focus(TextAgentFocus::TextArea));
        assert!(runner.ime_enabled());
        // 重复设置不报告变化。
        assert!(!runner.set_text_focus(TextAgentFocus::TextArea));
        // 外部焦点关闭 IME。
        assert!(runner.set_text_focus(TextAgentFocus::External));
        assert!(!runner.ime_enabled());
    }

    #[test]
    fn a11y_mirror_is_published_once_per_change() {
        let mut runner = WebRunner::new();
        // 初始即标脏，首次取出得到空列表。
        assert_eq!(runner.take_a11y().map(<[_]>::len), Some(0));
        // 没有变化时再次取出为 None。
        assert!(runner.take_a11y().is_none());

        runner.set_a11y(vec![
            A11yMirrorNode::new("button", "保存"),
            A11yMirrorNode::new("textbox", "搜索"),
        ]);
        let nodes = runner.take_a11y().unwrap_or_else(|| unreachable!());
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].role(), "button");
        assert_eq!(nodes[0].name(), "保存");
        assert!(runner.take_a11y().is_none());

        // 销毁会清空镜像并重新标脏。
        runner.destroy();
        assert_eq!(runner.take_a11y().map(<[_]>::len), Some(0));
    }
}
