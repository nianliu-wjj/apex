use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use apex::platform::{DesktopError, MultiWindowControl, run_multi_dynamic_with_options};
use apex::text::TextSystem;

use crate::runtime::desktop::{App, run_with};
use crate::runtime::ext_event::ExternalEvents;

/// 单次外部泵最多处理的回调数。
const EXTERNAL_DRAIN_BATCH: usize = 64;
/// 单次外部泵的时间预算，避免后台洪峰阻塞帧。
const EXTERNAL_DRAIN_BUDGET: std::time::Duration = std::time::Duration::from_millis(2);
use crate::runtime::input::NativeInput;
use crate::runtime::{
    Accessibility, AccessibilityEvent, AppEvent, Backend, Color, Element, Event, FrameRequester,
    FrameStats, Keymap, PhysicalSize, Reactive, RenderError, Scene, Ui, UiError, ViewSyncTiming,
    Window, WindowContext, WindowOptions,
};

const EFFECT_BUDGET: usize = 4096;
/// 每帧响应式续跑时间片上限（4ms），避免长耗时 Effect 阻塞交互帧（见 docs/APEX.md FR-L-05）。
const FRAME_REACTIVE_BUDGET: Duration = Duration::from_millis(4);

/// Drives a reactive view against a retained scene on the application's UI thread.
/// The build function tracks its reads in `reactive`. Render the same scene each turn.
pub struct ViewHost {
    graph: Reactive,
    owner: apex::reactive::Owner,
    pending: Rc<RefCell<Option<Element>>>,
    mounted: Option<Ui>,
    keymap: Keymap,
    last_sync: ViewSyncTiming,
    pending_sync: ViewSyncTiming,
    external: ExternalEvents,
    /// 窗口级统一输入/焦点/模态/IME 路由器（#89 `input_router` 主链路接线）。
    input_router: crate::runtime::input_router::InputRouter,
    /// 单击修饰键手势追踪器（#89 `modifier_tap` 主链路接线）。
    modifier_taps: crate::runtime::modifier_tap::ModifierTapTracker,
    /// 多窗口调度与可见性公平编排器（#89 `orchestrator` 主链路接线）。
    orchestrator: crate::runtime::orchestrator::MultiWindowOrchestrator,
    /// 视图存在性/退场生命周期追踪器（#89 `presence` 主链路接线）。
    presence: crate::runtime::presence::PresenceList,
    /// 原生嵌入视图遮挡与输入归属规划器（#89 `embedded_view` 主链路接线）。
    embedded_plan: Option<crate::runtime::embedded_view::EmbeddedViewPlan>,
    /// 窗口原生子视图布局记录（#89 `native_view` 主链路接线）。
    native_placements: Vec<crate::runtime::native_view::NativePlacement>,
    /// 导航共享元素视图转场状态（#89 `view_transition` 主链路接线）。
    view_transition: Option<crate::runtime::view_transition::ViewTransition>,
    /// 滚动进度观察器（#89 `scroll_observer` 主链路接线）。
    scroll_observer: crate::runtime::scroll_observer::ScrollObserver,
    /// 可选 WebView 生命周期状态机（#89 `web_lifecycle` 主链路接线）。
    web_lifecycle: Option<crate::runtime::web_lifecycle::WebViewLifecycle>,
    /// 视图宿主托管的定时器集合（自动驱动到期并并入帧调度截止时间，`gpui.core.timer`）。
    timers: crate::runtime::timer::TimerSet,
    /// 最近一帧触发的定时器 ID 列表。
    last_fired_timers: Vec<crate::runtime::timer::TimerId>,
    /// 最近一次识别到的单修饰键轻点（`gpui.events.modifier_tap`）。
    last_modifier_tap: Option<crate::runtime::modifier_tap::ModifierTap>,
}

impl ViewHost {
    /// Schedules a first view build. Subsequent builds run only when a tracked read changes.
    pub fn new(graph: Reactive, build: impl Fn() -> Element + 'static) -> Self {
        let owner = apex::reactive::Owner::default();
        let pending = Rc::new(RefCell::new(None));
        graph.effect(&owner, {
            let pending = Rc::clone(&pending);
            move || {
                let element = build();
                let previous = pending.replace(Some(element));
                drop(previous);
            }
        });
        Self {
            graph,
            owner,
            pending,
            mounted: None,
            keymap: Keymap::default(),
            last_sync: ViewSyncTiming::default(),
            pending_sync: ViewSyncTiming::default(),
            external: ExternalEvents::default(),
            input_router: crate::runtime::input_router::InputRouter::default(),
            modifier_taps: crate::runtime::modifier_tap::ModifierTapTracker::default(),
            orchestrator: crate::runtime::orchestrator::MultiWindowOrchestrator::default(),
            presence: crate::runtime::presence::PresenceList::new(Duration::from_millis(160)),
            embedded_plan: None,
            native_placements: Vec::new(),
            view_transition: None,
            scroll_observer: crate::runtime::scroll_observer::ScrollObserver::default(),
            web_lifecycle: None,
            timers: crate::runtime::timer::TimerSet::default(),
            last_fired_timers: Vec::new(),
            last_modifier_tap: None,
        }
    }

    /// 访问窗口级统一 [`crate::runtime::input_router::InputRouter`]。
    #[must_use]
    pub const fn input_router(&self) -> &crate::runtime::input_router::InputRouter {
        &self.input_router
    }

    /// 可变访问窗口级统一 [`crate::runtime::input_router::InputRouter`]。
    pub fn input_router_mut(&mut self) -> &mut crate::runtime::input_router::InputRouter {
        &mut self.input_router
    }

    /// 可变访问单击修饰键追踪器 [`crate::runtime::modifier_tap::ModifierTapTracker`]。
    pub fn modifier_taps_mut(&mut self) -> &mut crate::runtime::modifier_tap::ModifierTapTracker {
        &mut self.modifier_taps
    }

    /// 可变访问多窗口编排器 [`crate::runtime::orchestrator::MultiWindowOrchestrator`]。
    pub fn orchestrator_mut(
        &mut self,
    ) -> &mut crate::runtime::orchestrator::MultiWindowOrchestrator {
        &mut self.orchestrator
    }

    /// 可变访问视图存在性退场列表 [`crate::runtime::presence::PresenceList`]。
    pub fn presence_mut(&mut self) -> &mut crate::runtime::presence::PresenceList {
        &mut self.presence
    }

    /// 设置或清除嵌入视图遮挡/输入规划 [`crate::runtime::embedded_view::EmbeddedViewPlan`]。
    pub fn set_embedded_plan(
        &mut self,
        plan: Option<crate::runtime::embedded_view::EmbeddedViewPlan>,
    ) {
        self.embedded_plan = plan;
    }

    /// 读取当前嵌入视图遮挡/输入规划。
    #[must_use]
    pub const fn embedded_plan(&self) -> Option<&crate::runtime::embedded_view::EmbeddedViewPlan> {
        self.embedded_plan.as_ref()
    }

    /// 记录或查询原生子视图放置列表（`native_view`）。
    pub fn native_placements_mut(
        &mut self,
    ) -> &mut Vec<crate::runtime::native_view::NativePlacement> {
        &mut self.native_placements
    }

    /// 启动或替换视图转场动画（`view_transition`）。
    pub fn set_view_transition(
        &mut self,
        transition: Option<crate::runtime::view_transition::ViewTransition>,
    ) {
        self.view_transition = transition;
    }

    /// 读取当前活跃的视图转场状态。
    #[must_use]
    pub const fn view_transition(
        &self,
    ) -> Option<&crate::runtime::view_transition::ViewTransition> {
        self.view_transition.as_ref()
    }

    /// 可变访问滚动进度观察器 [`crate::runtime::scroll_observer::ScrollObserver`]。
    pub fn scroll_observer_mut(&mut self) -> &mut crate::runtime::scroll_observer::ScrollObserver {
        &mut self.scroll_observer
    }

    /// 绑定或卸载 WebView 生命周期状态机（`web_lifecycle`）。
    pub fn set_web_lifecycle(
        &mut self,
        lifecycle: Option<crate::runtime::web_lifecycle::WebViewLifecycle>,
    ) {
        self.web_lifecycle = lifecycle;
    }

    /// 读取绑定的 WebView 生命周期状态机。
    #[must_use]
    pub const fn web_lifecycle(&self) -> Option<&crate::runtime::web_lifecycle::WebViewLifecycle> {
        self.web_lifecycle.as_ref()
    }

    /// 访问宿主托管的定时器集合 [`crate::runtime::timer::TimerSet`]。
    #[must_use]
    pub const fn timers(&self) -> &crate::runtime::timer::TimerSet {
        &self.timers
    }

    /// 可变访问宿主托管的定时器集合（到期时间自动并入主帧循环调度）。
    pub fn timers_mut(&mut self) -> &mut crate::runtime::timer::TimerSet {
        &mut self.timers
    }

    /// 读取最近一帧内已触发的定时器 ID 切片。
    #[must_use]
    pub fn last_fired_timers(&self) -> &[crate::runtime::timer::TimerId] {
        &self.last_fired_timers
    }

    /// 读取最近一次识别到的单修饰键轻点事件。
    #[must_use]
    pub const fn last_modifier_tap(&self) -> Option<crate::runtime::modifier_tap::ModifierTap> {
        self.last_modifier_tap
    }

    /// 返回所有宿主托管子系统的最早下一帧截止时间（定时器 + 存在性退场动画）。
    #[must_use]
    pub fn subsystems_deadline(&self, now: Instant) -> Option<Instant> {
        let timer_dl = self.timers.next_deadline();
        let presence_dl = if self.presence.is_running() {
            now.checked_add(Duration::from_millis(16))
        } else {
            None
        };
        combine_deadlines(timer_dl, presence_dl)
    }

    /// 推进宿主托管的定时器和退场动画子系统，返回是否有任何子系统产生了状态变化。
    pub fn tick_subsystems(&mut self, now: Instant) -> bool {
        let fired = self.timers.poll(now);
        let timer_fired = !fired.is_empty();
        self.last_fired_timers = fired;

        let presence_was_running = self.presence.is_running();
        if presence_was_running {
            self.presence.tick(now);
        }
        timer_fired || presence_was_running
    }

    /// 判断给定逻辑坐标的指针事件是否归属 Apex（若存在 `embedded_plan` 且点落在原生子视图可见区内则返回 `false`）。
    #[must_use]
    pub fn owns_pointer_at(&self, position: crate::runtime::Point) -> bool {
        self.embedded_plan
            .as_ref()
            .is_none_or(|plan| !plan.owns_input(position))
    }

    /// Creates a one-shot worker sender bound to this view and a child of `owner`.
    /// The callback remains on the UI thread and may capture non-Send signals.
    /// `Ok(())` acknowledges enqueueing; disposal can still cancel pending delivery.
    pub fn create_ext_action<T, F>(
        &mut self,
        owner: &crate::runtime::Owner,
        action: F,
    ) -> impl FnOnce(T) -> Result<(), std::sync::mpsc::SendError<T>> + Send + 'static + use<T, F>
    where
        T: Send + 'static,
        F: FnOnce(T) + 'static,
    {
        self.external.create_ext_action(owner, action)
    }

    /// Creates an initially empty owner-bound signal fed in FIFO order by `receiver`.
    /// Source disconnect disposes this created signal; no final None write is fabricated.
    /// # Errors
    /// Returns an OS error if the cancellable receiver thread cannot be started.
    pub fn create_signal_from_channel<T: Send + 'static>(
        &mut self,
        owner: &crate::runtime::Owner,
        receiver: std::sync::mpsc::Receiver<T>,
    ) -> std::io::Result<crate::runtime::Signal<Option<T>>> {
        self.external
            .create_signal_from_channel(&self.graph, owner, receiver)
    }

    /// Feeds an existing live signal owned by this host's reactive graph.
    /// Disconnect closes delivery without disposing that signal.
    /// # Errors
    /// Returns `InvalidInput` for a foreign or disposed writer, or an OS error if the
    /// cancellable receiver thread cannot be started.
    pub fn update_signal_from_channel<T: Send + 'static>(
        &mut self,
        owner: &crate::runtime::Owner,
        writer: crate::runtime::Signal<Option<T>>,
        receiver: std::sync::mpsc::Receiver<T>,
    ) -> std::io::Result<()> {
        if !self.graph.owns_signal(&writer) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "channel writer must be a live signal in this host's reactive graph",
            ));
        }
        self.external
            .update_signal_from_channel(owner, writer, receiver)
    }

    /// Registers the application's window commands and bindings for [`run_view`].
    #[must_use]
    pub fn with_keymap(mut self, keymap: Keymap) -> Self {
        self.keymap = keymap;
        self
    }

    /// Flushes dependent callbacks, reconciles the newest view and updates scene geometry.
    /// # Errors
    /// Returns an error if callbacks exceed the turn budget or the view cannot be laid out or painted.
    pub fn sync(
        &mut self,
        scene: &mut Scene,
        size: PhysicalSize,
        scale: f64,
    ) -> Result<(), UiError> {
        self.sync_at(scene, size, scale, Instant::now())
    }

    /// Like [`Self::sync`], with an explicit monotonic timestamp for animations.
    /// # Errors
    /// Returns an error if callbacks exceed the turn budget or the view cannot be laid out or painted.
    pub fn sync_at(
        &mut self,
        scene: &mut Scene,
        size: PhysicalSize,
        scale: f64,
        now: Instant,
    ) -> Result<(), UiError> {
        let has_more =
            self.sync_budgeted_at(scene, size, scale, EFFECT_BUDGET, Duration::MAX, now)?;
        if has_more {
            #[cfg(feature = "logging")]
            apex::log::warn!(target: "apex.frame", "reactive effect turn budget exhausted");
            return Err(UiError::EffectBudget);
        }
        Ok(())
    }

    /// Flushes dependent callbacks within both `max_callbacks` and `time_budget`, reconciles any
    /// produced views, updates scene geometry, and returns whether deferred work remains for a
    /// subsequent continuation frame.
    ///
    /// # Errors
    /// Returns an error if reconciling, laying out, or painting the view fails.
    pub fn sync_budgeted(
        &mut self,
        scene: &mut Scene,
        size: PhysicalSize,
        scale: f64,
        max_callbacks: usize,
        time_budget: Duration,
    ) -> Result<bool, UiError> {
        self.sync_budgeted_at(
            scene,
            size,
            scale,
            max_callbacks,
            time_budget,
            Instant::now(),
        )
    }

    fn sync_budgeted_at(
        &mut self,
        scene: &mut Scene,
        size: PhysicalSize,
        scale: f64,
        max_callbacks: usize,
        time_budget: Duration,
        now: Instant,
    ) -> Result<bool, UiError> {
        #[cfg(feature = "logging")]
        let _frame_span = apex::log::span!(
            apex::log::Level::Debug,
            "apex.frame",
            width = *size.width(),
            height = *size.height(),
        )
        .enter();
        let started = Instant::now();
        self.last_sync = ViewSyncTiming::default();
        let external_started = Instant::now();
        let external_callbacks =
            self.external
                .drain(&self.graph, max_callbacks, started, time_budget);
        self.last_sync.build += external_started.elapsed();
        let mut remaining_callbacks = max_callbacks.saturating_sub(external_callbacks);
        let mut deferred = self.external.has_pending();
        loop {
            let build = Instant::now();
            let remaining_time = time_budget.saturating_sub(build - started);
            let flush = self
                .graph
                .flush_with_budget(remaining_callbacks, remaining_time);
            self.last_sync.build += build.elapsed();
            remaining_callbacks = remaining_callbacks.saturating_sub(*flush.ran());
            if flush.is_pending() {
                // 达到回调或时间片预算：先提交本帧已生成的视图变化，再将剩余回调留到下一帧续跑。
                deferred = true;
                #[cfg(feature = "logging")]
                apex::log::debug!(
                    target: "apex.frame",
                    ran = *flush.ran(),
                    "reactive frame budget reached; deferring remaining effects to next frame"
                );
            }
            let reconcile = Instant::now();
            let view = self.pending.take();
            if view.is_some() && self.mounted.is_none() {
                self.mounted = Some(Ui::with_reactive(
                    scene,
                    TextSystem::new(),
                    self.graph.clone(),
                )?);
            }
            let Some(ui) = &mut self.mounted else { break };
            let changed = view.is_some();
            if let Some(view) = view {
                #[cfg(feature = "logging")]
                let _reconcile =
                    apex::log::span!(apex::log::Level::Debug, "apex.reconcile").enter();
                ui.set_view(scene, view)?;
            }
            let components_applied = ui.apply_component_updates(scene)?;
            self.last_sync.reconcile += reconcile.elapsed();
            if deferred || (!components_applied && !changed) {
                {
                    #[cfg(feature = "logging")]
                    let _layout = apex::log::span!(apex::log::Level::Debug, "apex.layout").enter();
                    ui.sync_at(scene, size, scale, now)?;
                    self.last_sync.layout += *ui.stats().last_layout_time();
                    self.last_sync.paint += *ui.stats().last_paint_time();
                }
                // 虚拟视口在布局后可能挂载新行并排入新 Effect；若还有预算则继续在本帧收敛。
                if deferred || !self.graph.has_pending() {
                    break;
                }
            }
        }
        self.pending_sync.build += self.last_sync.build;
        self.pending_sync.reconcile += self.last_sync.reconcile;
        self.pending_sync.layout += self.last_sync.layout;
        self.pending_sync.paint += self.last_sync.paint;
        Ok(self.has_pending_work())
    }

    /// CPU stage timings of the latest synchronization.
    #[must_use]
    pub const fn last_sync_timing(&self) -> ViewSyncTiming {
        self.last_sync
    }

    /// Returns whether deferred reactive effects or unmounted view updates await the next frame.
    #[must_use]
    pub fn has_pending_work(&self) -> bool {
        self.graph.has_pending() || self.pending.borrow().is_some() || self.external.has_pending()
    }

    /// Retained UI after the first successful mount.
    #[must_use]
    pub const fn ui(&self) -> Option<&Ui> {
        self.mounted.as_ref()
    }

    /// Mutable input state for embedders and synthetic events.
    /// 把外部通道（后台线程、异步资源）送达的值应用到响应图并刷新观察者。
    ///
    /// 无头测试与不跑窗口循环的宿主需要显式调用它；桌面循环里由 `sync_at` 自行驱动。
    /// 返回本次处理的回调数。
    ///
    /// # Errors
    /// 通道接收线程失败或回调执行出错时返回 I/O 错误。
    pub fn pump_external(&mut self) -> std::io::Result<usize> {
        Ok(self.external.drain(
            &self.graph,
            EXTERNAL_DRAIN_BATCH,
            std::time::Instant::now(),
            EXTERNAL_DRAIN_BUDGET,
        ))
    }

    /// 创建一个异步资源，并在后台线程运行 `load`，结果通过本宿主的通道回到 UI 线程。
    ///
    /// 加载函数在独立线程执行，因此 `load` 必须 `Send + 'static`；结果 `T` 也需
    /// `Send`。返回的 [`apex::reactive::Resource`] 立即可用（状态为 Loading），
    /// 每次通道送达都会 `settle`。重新调用 [`apex::reactive::Resource::reload`] 会
    /// 让旧结果失效。
    ///
    /// # Errors
    /// 通道接线失败（无法启动接收线程）时返回 I/O 错误。
    pub fn resource<T, F>(
        &mut self,
        owner: &crate::runtime::Owner,
        load: F,
    ) -> std::io::Result<apex::reactive::Resource<T>>
    where
        T: Send + Clone + PartialEq + 'static,
        F: FnOnce() -> Result<T, String> + Send + 'static,
    {
        use std::sync::mpsc;
        let resource = apex::reactive::Resource::new(&self.graph, owner);
        let generation = resource.generation();
        let (sender, receiver) = mpsc::sync_channel::<Result<T, String>>(1);
        // 后台线程：把结果送回；接收端由本宿主的通道泵驱动。
        std::thread::spawn(move || {
            let outcome = load();
            let _ = sender.send(outcome);
        });
        let sink = resource.clone();
        self.install_resource_pump(owner, receiver, sink, generation)?;
        Ok(resource)
    }

    /// 把资源状态接到外部通道：每收到一个结果就按代际号结算。
    fn install_resource_pump<T>(
        &mut self,
        owner: &crate::runtime::Owner,
        receiver: std::sync::mpsc::Receiver<Result<T, String>>,
        resource: apex::reactive::Resource<T>,
        generation: u64,
    ) -> std::io::Result<()>
    where
        T: Send + Clone + PartialEq + 'static,
    {
        // 复用既有通道基建：把结果装进 `Option` 信号，再由 effect 结算到资源上。
        let feeds = self.create_signal_from_channel(owner, receiver)?;
        // 注意：effect 必须挂在**调用方持有的 owner** 上。若挂在本函数内创建的
        // `owner.child()`，那个 child 在函数返回时被 drop，effect 会立刻销毁，
        // 表现为「通道有数据但资源永远停在 Loading」。
        let graph = self.graph.clone();
        graph.effect(owner, move || {
            // 每次通道送达都会让 `feeds` 变化。
            if let Some(Ok(value)) = feeds.get() {
                let _ = resource.settle(generation, value);
            } else if let Some(Err(message)) = feeds.get() {
                let _ = resource.fail(generation, message);
            }
        });
        Ok(())
    }

    /// 取走字形图集脏区（附带所属页位图），供 GPU 宿主增量上传。
    ///
    /// 未挂载视图时返回空。每一项对应 `GpuSurface::upload_atlas_dirty_rects` 的一次调用。
    #[must_use]
    pub fn take_atlas_dirty_regions(
        &mut self,
    ) -> Vec<(apex::scene::Bitmap, apex::text::AtlasDirtyRect)> {
        self.ui_mut()
            .map(Ui::take_atlas_dirty_regions)
            .unwrap_or_default()
    }

    /// Mutable access to the mounted [`Ui`], or `None` before the first sync.
    pub fn ui_mut(&mut self) -> Option<&mut Ui> {
        self.mounted.as_mut()
    }

    /// Cancels the tracked view build and removes its mounted scene nodes, if any.
    /// # Errors
    /// Returns an error if the managed scene nodes have already been removed externally.
    pub fn unmount(self, scene: &mut Scene) -> Result<(), UiError> {
        self.owner.dispose();
        if let Some(ui) = self.mounted {
            ui.unmount(scene)?;
        }
        Ok(())
    }
}

/// Receives desktop lifecycle, scheduled frame, and presentation telemetry callbacks from
/// [`run_view_with_observer`].
///
/// Implementations run on the UI thread alongside [`ViewHost`]. Avoid mutating reactive signals
/// directly inside [`Self::on_presented`] to prevent self-sustaining redraw loops; prefer
/// publishing throttled snapshots inside [`Self::on_frame`].
pub trait ViewObserver {
    /// Receives a weak wake handle once, before [`Self::on_ready`].
    fn on_frame_requester(&mut self, _requester: FrameRequester) {}

    /// Called once when the native window is ready, before the first frame is synchronized.
    fn on_ready(&mut self, _window: &Window) {}

    /// Synchronizes external surfaces after the retained view is laid out, before presentation.
    /// If this callback changes a reactive signal, the view rebuilds on the next turn.
    fn on_view_layout(&mut self, _window: &Window, _ui: &Ui) {}

    /// Called when the window moves, resizes, or changes scale.
    /// Return `true` to synchronize the view even if its size did not change.
    fn on_window_metrics_changed(&mut self, _window: &Window, _now: Instant) -> bool {
        false
    }

    /// Called for a requested or scheduled frame, before reactive view synchronization.
    /// Return `true` when the view should synchronize even if no native input occurred.
    fn on_frame(&mut self, _now: Instant) -> bool {
        false
    }

    /// Updates mounted properties after a scheduled [`Self::on_frame`] requests synchronization.
    /// Use paint-only setters to avoid rebuilding layout for animation.
    ///
    /// # Errors
    /// Can return a property update error and abort the window loop.
    fn animate_view(&mut self, _ui: &mut Ui) -> Result<(), UiError> {
        Ok(())
    }

    /// Called immediately after a frame is presented to the native surface.
    fn on_presented(&mut self, _backend: Backend, _stats: FrameStats, _now: Instant) {}

    /// Inspects the retained view after presentation. Like `on_presented`, this must not
    /// write reactive signals or request a redraw.
    fn inspect_presented_view(
        &mut self,
        _ui: &Ui,
        _scene: &Scene,
        _stats: FrameStats,
        _now: Instant,
    ) {
    }

    /// Whether interactive input may modify this view; window lifecycle events still run.
    fn accepts_input(&self) -> bool {
        true
    }

    /// Requests closure of this window after presentation or a requested/scheduled frame.
    /// The frame check also closes an unchanged view when its renderer returns idle.
    fn should_close(&self) -> bool {
        false
    }

    /// Returns the observer's next desired frame deadline, if any. Called once after
    /// each successful presentation, including the initial draw.
    /// Combined with input/reactive deadlines via earliest-deadline selection; returning `None`
    /// allows the event loop to return to zero-idle wait.
    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        None
    }

    /// Whether deadlines returned by [`Self::next_frame_deadline`] are presentation boundaries
    /// that should be paced. When `true`, the runtime wakes the frame early, completes its
    /// rendering work, and reports [`ViewObserver::on_presented`] at the scheduled deadline.
    fn paces_presented_frames(&self) -> bool {
        false
    }

    /// 当托管的 [`crate::runtime::timer::TimerSet`] 在本帧有定时器到期时回调。
    fn on_timers_fired(&mut self, _fired: &[crate::runtime::timer::TimerId], _now: Instant) {}

    /// 当单修饰键轻点追踪器识别到一次轻点时回调。
    fn on_modifier_tap(&mut self, _tap: crate::runtime::modifier_tap::ModifierTap) {}

    /// 应用即将退出时的生命周期回调（透传自 `DesktopApp::will_terminate`）。
    fn on_will_terminate(&mut self) {}

    /// 窗口几何或状态变化持久化通知（透传自 `DesktopApp::window_state_changed`）。
    fn on_window_state_changed(&mut self, _snapshot: &apex::platform::WindowStateSnapshot) {}

    /// 应用从 Dock / 任务栏重新激活通知（透传自 `DesktopApp::reopened`）。
    fn on_reopened(&mut self, _has_visible_windows: bool) {}
}

struct NoopObserver;

impl ViewObserver for NoopObserver {}

/// Merges two optional monotonic frame deadlines, selecting whichever fires earlier.
pub(crate) fn combine_deadlines(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    match (a, b) {
        (Some(lhs), Some(rhs)) => Some(lhs.min(rhs)),
        (Some(lhs), None) => Some(lhs),
        (None, Some(rhs)) => Some(rhs),
        (None, None) => None,
    }
}

/// Opens a native window for a reactive view. Pointer activation, resize and DPI changes
/// drive updates; a quiet view does not request frames.
/// # Errors
/// Returns an error if the native window, renderer or view update fails.
pub fn run_view(
    options: WindowOptions,
    backend: Backend,
    background: Color,
    host: ViewHost,
) -> Result<FrameStats, DesktopError<RenderError>> {
    run_view_with_observer(options, backend, background, host, NoopObserver)
}

/// Opens a native window for a reactive view while forwarding lifecycle, scheduled frame,
/// and post-presentation metrics to `observer`.
/// # Errors
/// Returns an error if the native window, renderer or view update fails.
pub fn run_view_with_observer<O: ViewObserver + 'static>(
    options: WindowOptions,
    backend: Backend,
    background: Color,
    host: ViewHost,
    observer: O,
) -> Result<FrameStats, DesktopError<RenderError>> {
    let captured = Rc::new(Cell::new(FrameStats::default()));
    let callback = view_callback(
        options.title().to_owned(),
        host,
        observer,
        Rc::clone(&captured),
    );
    let mut final_stats = run_with(options.with_accessibility(), backend, background, callback)?;
    final_stats.set_view_sync(captured.get().view_sync());
    Ok(final_stats)
}

/// Runs independent reactive views on a shared native desktop event loop. The factory receives each
/// logical ID and a control handle for opening or closing windows while that loop is running.
/// Dynamically opened views inherit the accessibility bridge through the provided control.
/// Each view owns its input, observer, reactive graph, scene and weak frame requester.
///
/// Returns full presentation counters and the last view synchronization timing for every created
/// window in factory order, including windows closed before the loop exits. Reusing a closed
/// logical ID appends a separate entry. An empty initial list returns an empty list immediately.
///
/// # Errors
/// Returns the first native, rendering, view or close-dispatch failure. All windows are dropped
/// before an error returns; successful per-window observer samples are still delivered beforehand.
pub fn run_views_with_observer<O: ViewObserver + 'static>(
    initial: Vec<(u64, WindowOptions)>,
    backend: Backend,
    background: Color,
    mut factory: impl FnMut(u64, MultiWindowControl) -> (ViewHost, O),
) -> Result<Vec<(u64, FrameStats)>, DesktopError<RenderError>> {
    let mut captures = Vec::new();
    run_multi_dynamic_with_options(
        initial
            .into_iter()
            .map(|(id, options)| (id, options.with_accessibility()))
            .collect(),
        |id, options, control| {
            let control = control.with_accessibility();
            let (host, observer) = factory(id, control.clone());
            let captured = Rc::new(Cell::new(FrameStats::default()));
            let callback = view_callback(
                options.title().to_owned(),
                host,
                observer,
                Rc::clone(&captured),
            );
            captures.push((id, Rc::clone(&captured)));
            App::new(backend, options.vsync(), background, callback)
                .with_window_scope(id, control, captured)
        },
    )?;
    Ok(captures
        .into_iter()
        .map(|(id, stats)| (id, stats.get()))
        .collect())
}

fn view_callback<O: ViewObserver + 'static>(
    title: String,
    mut host: ViewHost,
    mut observer: O,
    reported: Rc<Cell<FrameStats>>,
) -> impl FnMut(&mut WindowContext<'_>, AppEvent) -> Result<(), RenderError> + 'static {
    let mut input = NativeInput::new(std::mem::take(&mut host.keymap));
    let mut projection = Accessibility::default();
    let mut accessible = false;
    let mut observer_deadline = None;
    move |window: &mut WindowContext<'_>, event: AppEvent| {
        let now = Instant::now();
        let requested_frame = matches!(&event, AppEvent::Frame(_));
        let sync = match event {
            AppEvent::Ready => {
                let requester = window.frame_requester();
                host.external.bind(requester.clone());
                observer.on_frame_requester(requester);
                // 通知观测器窗口已就绪，可用于读取显示器刷新率与缩放比。
                observer.on_ready(window.window());
                true
            }
            AppEvent::Window(Event::Resized(_) | Event::ScaleFactorChanged(_)) => {
                observer.on_window_metrics_changed(window.window(), now);
                true
            }
            AppEvent::Window(Event::Moved) => {
                observer.on_window_metrics_changed(window.window(), now)
            }
            AppEvent::Frame(frame_now) => {
                if observer_deadline.is_some_and(|at| at <= frame_now) {
                    observer_deadline = None;
                }
                let subsystems_dirty = host.tick_subsystems(frame_now);
                if !host.last_fired_timers().is_empty() {
                    let fired = host.last_fired_timers().to_vec();
                    observer.on_timers_fired(&fired, frame_now);
                }
                let pointer_flushed = if let Some(ui) = host.ui_mut() {
                    input.flush_coalesced(ui)?
                } else {
                    false
                };
                let timed_out = host.ui_mut().is_some_and(|ui| input.timeout(ui, frame_now));
                let observer_dirty = observer.on_frame(frame_now);
                if observer_dirty && let Some(ui) = host.ui_mut() {
                    let started = Instant::now();
                    observer.animate_view(ui)?;
                    host.pending_sync.reconcile += started.elapsed();
                }
                let animation_due = host
                    .ui()
                    .and_then(Ui::animation_deadline)
                    .is_some_and(|at| at <= frame_now);
                subsystems_dirty
                    || pointer_flushed
                    || timed_out
                    || observer_dirty
                    || animation_due
                    || host.has_pending_work()
            }
            AppEvent::Presented(presented_backend, mut stats, presented_at) => {
                let now = presented_at;
                stats.set_view_sync(std::mem::take(&mut host.pending_sync));
                reported.set(stats);
                // 呈现完成后先记录采样，再清理本帧点击/滚动响应快照并重算下一次帧截止时间。
                observer.on_presented(presented_backend, stats, now);
                if let Some(ui) = host.ui() {
                    observer.inspect_presented_view(ui, window.scene(), stats, now);
                }
                if let Some(ui) = host.ui_mut() {
                    ui.clear_frame_responses();
                }
                if observer.should_close() {
                    window.request_close()?;
                    return Ok(());
                }
                let reactive_deadline = if host.has_pending_work() || input.has_pending_pointer() {
                    Some(now)
                } else {
                    let ui_dl = host.ui().and_then(|ui| {
                        combine_deadlines(input.deadline(ui), ui.animation_deadline())
                    });
                    combine_deadlines(ui_dl, host.subsystems_deadline(now))
                };
                observer_deadline = observer.next_frame_deadline(now);
                let combined = combine_deadlines(reactive_deadline, observer_deadline);
                if observer.paces_presented_frames()
                    && observer_deadline.is_some()
                    && observer_deadline == combined
                {
                    window.schedule_present_at(combined);
                } else {
                    window.schedule_frame_at(combined);
                }
                return Ok(());
            }
            AppEvent::WillTerminate => {
                observer.on_will_terminate();
                return Ok(());
            }
            AppEvent::WindowStateChanged(snapshot) => {
                observer.on_window_state_changed(&snapshot);
                return Ok(());
            }
            AppEvent::Reopened(has_visible_windows) => {
                observer.on_reopened(has_visible_windows);
                return Ok(());
            }
            AppEvent::Window(Event::Accessibility(event)) => match event {
                AccessibilityEvent::InitialTreeRequested => {
                    projection.reset();
                    accessible = true;
                    true
                }
                AccessibilityEvent::AccessibilityDeactivated => {
                    projection.reset();
                    accessible = false;
                    false
                }
                AccessibilityEvent::ActionRequested(request) => {
                    observer.accepts_input()
                        && host
                            .ui_mut()
                            .is_some_and(|ui| projection.perform(ui, request))
                }
            },
            AppEvent::Window(_) if !observer.accepts_input() => false,
            AppEvent::Window(Event::PointerMoved(position)) => {
                if !host.owns_pointer_at(position) {
                    return Ok(());
                }
                // 高刷指针移动按帧合并：1000Hz 事件只保留最新坐标并在下一帧同步一次。
                input.queue_pointer_moved(position);
                false
            }
            AppEvent::Window(Event::Scroll(delta)) => {
                // 高频滚轮按帧合并，降低单帧内多次布局/滚动重排开销。
                input.queue_scroll(delta);
                false
            }
            AppEvent::Window(Event::Modifiers(state)) => {
                if let Some(tap) = host.modifier_taps.on_modifiers(state, now) {
                    host.last_modifier_tap = Some(tap);
                    observer.on_modifier_tap(tap);
                }
                if let Some(ui) = host.ui_mut() {
                    input.handle(ui, Event::Modifiers(state))?
                } else {
                    false
                }
            }
            AppEvent::Window(Event::Keyboard(key_event)) => {
                host.modifier_taps.cancel();
                let Some(ui) = host.ui_mut() else {
                    return Ok(());
                };
                input.handle(ui, Event::Keyboard(key_event))?
            }
            AppEvent::Window(event) => {
                if matches!(event, Event::Focused(false)) {
                    host.modifier_taps.cancel();
                }
                let Some(ui) = host.ui_mut() else {
                    return Ok(());
                };
                input.handle(ui, event)?
            }
        };
        let scale = window.window().scale_factor();
        if sync {
            let size = window.window().physical_size();
            window.update_scene(|scene| {
                host.sync_budgeted(scene, size, scale, EFFECT_BUDGET, FRAME_REACTIVE_BUDGET)
                    .map(|_| ())
            })?;
            window.enqueue_atlas_dirty_rects(host.take_atlas_dirty_regions());
        }
        if requested_frame && observer.should_close() {
            window.request_close()?;
            return Ok(());
        }
        if let Some(ui) = host.ui() {
            if sync {
                observer.on_view_layout(window.window(), ui);
            }
            // 若时间片耗尽仍有剩余 Effect，或有待刷新的合并指针事件，立即预约下一帧。
            let input_deadline = if input.has_pending_pointer() {
                Some(now)
            } else {
                input.deadline(ui)
            };
            let host_deadline = if host.has_pending_work() {
                Some(Instant::now())
            } else {
                let base = combine_deadlines(input_deadline, ui.animation_deadline());
                combine_deadlines(base, host.subsystems_deadline(now))
            };
            window.schedule_frame_at(combine_deadlines(host_deadline, observer_deadline));
            input.refresh_cursor(ui, window.window());
            if !sync {
                return Ok(());
            }
            input.refresh_ime(ui, window.window());
            // Cocoa exposes points; UIA and the Unix adapter use physical coordinates.
            let units = if cfg!(target_os = "macos") {
                1.0
            } else {
                scale
            };
            if accessible && let Some(update) = projection.update(ui, &title, units) {
                window.publish_accessibility(update);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{NoopObserver, ViewHost, ViewObserver, combine_deadlines, run_views_with_observer};
    use crate::runtime::{Backend, Color, Element, Reactive, WindowOptions};

    #[test]
    fn combine_deadlines_picks_earliest_present_instant() {
        let base = Instant::now();
        let earlier = base + Duration::from_millis(5);
        let later = base + Duration::from_millis(20);

        assert_eq!(combine_deadlines(None, None), None);
        assert_eq!(combine_deadlines(Some(earlier), None), Some(earlier));
        assert_eq!(combine_deadlines(None, Some(later)), Some(later));
        assert_eq!(combine_deadlines(Some(later), Some(earlier)), Some(earlier));
        assert_eq!(combine_deadlines(Some(earlier), Some(later)), Some(earlier));
    }

    #[test]
    fn empty_multi_view_does_not_create_an_event_loop_or_call_the_factory() {
        let mut calls = 0;
        let result = run_views_with_observer(
            Vec::<(u64, WindowOptions)>::new(),
            Backend::Software,
            Color::default(),
            |_, _| {
                calls += 1;
                (
                    ViewHost::new(Reactive::default(), || Element::text("unused")),
                    NoopObserver,
                )
            },
        );
        assert!(result.is_ok_and(|stats| stats.is_empty()));
        assert_eq!(calls, 0);
    }

    #[test]
    fn noop_observer_stays_idle() {
        let mut observer = NoopObserver;
        let now = Instant::now();
        assert!(!observer.on_frame(now));
        assert_eq!(observer.next_frame_deadline(now), None);
    }
}
