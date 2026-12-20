use std::cell::Cell;
use std::rc::Rc;
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use apex::platform::{DesktopApp, DesktopError, DispatchError, MultiWindowControl, run_window};
use apex::scene::{PaintItem, PaintScratch, Scene};

use apex::platform::accesskit::TreeUpdate;

use crate::runtime::benchmark_sample::{
    BenchmarkFrameSample, FrameSampleScope, ScheduledRedrawSample,
};
use crate::runtime::presenter::{Draw, Presenter};
use crate::runtime::{
    Backend, Clock, Color, Dispatcher, Event, FrameStats, RealClock, RenderError, Window,
    WindowOptions,
};

/// Window notifications delivered to the application's UI-thread callback.
#[derive(Debug)]
#[non_exhaustive]
pub enum AppEvent {
    /// The window and presenter are ready, before the first draw.
    Ready,
    /// A native input or window event.
    Window(Event),
    /// A requested or scheduled frame is about to draw. A due deadline was consumed.
    Frame(Instant),
    /// A frame has been presented with the indicated backend, cumulative counters, and the
    /// effective presentation time. Paced frames that finish before their vblank boundary report
    /// that boundary (the frame becomes visible at it); frames whose work overruns the boundary
    /// report their actual completion time so late intervals reflect genuine dropped frames.
    Presented(Backend, FrameStats, Instant),
    /// 应用事件循环即将退出（来自 `DesktopApp::will_terminate`）。
    WillTerminate,
    /// 窗口即将关闭或几何状态更新时的持久化快照通知（来自 `DesktopApp::window_state_changed`）。
    WindowStateChanged(apex::platform::WindowStateSnapshot),
    /// 应用从任务栏/Dock 重新激活通知（来自 `DesktopApp::reopened`）。
    Reopened(bool),
}

struct FrameRequestState {
    window: Window,
    pending: AtomicBool,
}

/// Requests UI-thread frame synchronization from any thread without keeping a window alive.
#[derive(Clone)]
pub struct FrameRequester(Weak<FrameRequestState>);

impl FrameRequester {
    /// Coalesces pending requests and wakes the native event loop.
    /// Returns `false` after the application owning this window has been dropped.
    #[must_use]
    pub fn request_frame(&self) -> bool {
        let Some(state) = self.0.upgrade() else {
            return false;
        };
        if !state.pending.swap(true, Ordering::AcqRel) {
            state.window.request_redraw();
        }
        true
    }
}

/// Lead used to start the next paced frame right after the previous presentation boundary.
///
/// It exceeds every supported refresh interval (240 Hz is ~4.17 ms), so `retry_redraw_at`
/// returns an already-due instant and the frame starts without waiting on an OS timer whose
/// wake jitter would otherwise eat into the frame's work budget. Pacing precision is enforced
/// by [`wait_until_present`] before the frame reports `AppEvent::Presented`.
const PACING_LEAD: Duration = Duration::from_millis(12);

/// Blocks until `deadline` with sub-millisecond precision: sleeps while comfortably ahead and
/// spin-waits the final margin so presentation boundaries stay aligned without burning a core.
fn wait_until_present(deadline: Instant) {
    const SLEEP_MARGIN: Duration = Duration::from_millis(2);
    loop {
        let now = Instant::now();
        if now >= deadline {
            return;
        }
        let remaining = deadline.saturating_duration_since(now);
        if remaining > SLEEP_MARGIN {
            std::thread::sleep(remaining - SLEEP_MARGIN);
        } else {
            std::hint::spin_loop();
        }
    }
}

/// Application access to the current desktop window and its state.
pub struct WindowContext<'a> {
    window: &'a Window,
    dispatcher: &'a Dispatcher,
    background: &'a mut Color,
    scene: &'a mut Scene,
    scene_dirty: &'a mut bool,
    animation_at: &'a mut Option<Instant>,
    present_at: &'a mut Option<Instant>,
    accessibility: &'a mut Option<TreeUpdate>,
    pending_atlas_dirty: &'a mut Vec<(apex::scene::Bitmap, apex::text::AtlasDirtyRect)>,
    frame_requests: &'a Arc<FrameRequestState>,
    inside_frame: bool,
    window_scope: Option<(u64, &'a MultiWindowControl)>,
}

impl WindowContext<'_> {
    /// Native window hosting this application.
    #[must_use]
    pub const fn window(&self) -> &Window {
        self.window
    }

    /// Clone this handle to post work from other threads.
    #[must_use]
    pub const fn dispatcher(&self) -> &Dispatcher {
        self.dispatcher
    }

    /// 排队本帧新光栅化的字形图集脏子矩形，在提交 GPU 绘制前增量上传（`EGUI-12`）。
    pub fn enqueue_atlas_dirty_rects(
        &mut self,
        regions: Vec<(apex::scene::Bitmap, apex::text::AtlasDirtyRect)>,
    ) {
        if !regions.is_empty() {
            self.pending_atlas_dirty.extend(regions);
        }
    }

    /// Requests closure of this window. In a multi-window loop, other windows remain open.
    /// The dispatcher's existing global-close operation retains its original semantics.
    ///
    /// # Errors
    /// Returns an error when the event loop queue is full or closed.
    pub fn request_close(&self) -> Result<(), DispatchError> {
        if let Some((id, control)) = self.window_scope {
            control.close(id)
        } else {
            self.dispatcher.request_close()
        }
    }

    /// A weak handle for synchronizing a view after external state changes.
    #[must_use]
    pub fn frame_requester(&self) -> FrameRequester {
        FrameRequester(Arc::downgrade(self.frame_requests))
    }

    /// Edits the retained scene, scheduling a draw only if an edit changes it.
    pub fn update_scene<T>(&mut self, apply: impl FnOnce(&mut Scene) -> T) -> T {
        let revision = self.scene.revision();
        let result = apply(self.scene);
        if self.scene.revision() != revision {
            *self.scene_dirty = true;
            self.request_draw();
        }
        result
    }

    /// Reads the retained scene without invalidating the frame.
    #[must_use]
    pub const fn scene(&self) -> &Scene {
        self.scene
    }

    /// Borrows the retained scene to edit it and requests a redraw.
    pub fn scene_mut(&mut self) -> &mut Scene {
        *self.scene_dirty = true;
        self.request_draw();
        self.scene
    }

    /// Changes the window background and invalidates the frame only when the color changes.
    pub fn set_background(&mut self, color: Color) {
        if *self.background != color {
            *self.background = color;
            self.request_draw();
        }
    }

    /// Schedules one [`AppEvent::Frame`] at or after a monotonic deadline. Replaces any
    /// pending deadline; `None` cancels it. Only schedule another tick while work remains.
    pub fn schedule_frame_at(&mut self, at: Option<Instant>) {
        *self.animation_at = at;
        *self.present_at = None;
    }

    /// Schedules one [`AppEvent::Frame`] at `at` and marks `at` as the frame's presentation
    /// boundary. The runtime wakes up early enough to finish the frame work, then delays the
    /// `Presented` notification until `at`, keeping presented cadence aligned to the pacer grid.
    pub fn schedule_present_at(&mut self, at: Option<Instant>) {
        *self.animation_at = at;
        *self.present_at = at;
    }

    /// Publishes a semantic tree update without requesting a visual frame.
    /// Custom hosts must enable the bridge in [`WindowOptions`] and send a full tree on
    /// `InitialTreeRequested`. A second publish in the same callback replaces the first.
    pub fn publish_accessibility(&mut self, update: TreeUpdate) {
        *self.accessibility = Some(update);
    }

    fn request_draw(&self) {
        if !self.inside_frame {
            self.window.request_redraw();
        }
    }
}

/// Runs a single desktop window on the main thread and returns its presentation counters on exit.
/// # Errors
/// Returns an error if the event loop, native window or renderer fails.
pub fn run(
    options: WindowOptions,
    backend: Backend,
    background: Color,
    mut callback: impl FnMut(&mut WindowContext<'_>, AppEvent),
) -> Result<FrameStats, DesktopError<RenderError>> {
    run_with(options, backend, background, move |context, event| {
        callback(context, event);
        Ok(())
    })
}

/// Runs a desktop window with fallible callbacks. The first error closes the window
/// and is returned instead of presentation counters.
/// # Errors
/// Returns platform, rendering, or callback errors.
pub fn run_with(
    options: WindowOptions,
    backend: Backend,
    background: Color,
    callback: impl FnMut(&mut WindowContext<'_>, AppEvent) -> Result<(), RenderError>,
) -> Result<FrameStats, DesktopError<RenderError>> {
    let mut app = App::new(backend, options.vsync(), background, callback);
    run_window(options, &mut app)?;
    Ok(app.stats)
}

pub(crate) struct App<F> {
    backend: Backend,
    vsync: bool,
    background: Color,
    callback: F,
    graphics: Option<(Dispatcher, Presenter)>,
    frame_requests: Option<Arc<FrameRequestState>>,
    scene: Scene,
    items: Vec<PaintItem>,
    paint_scratch: PaintScratch,
    scene_dirty: bool,
    occluded: bool,
    retry_at: Option<Instant>,
    animation_at: Option<Instant>,
    present_at: Option<Instant>,
    accessibility: Option<TreeUpdate>,
    pending_atlas_dirty: Vec<(apex::scene::Bitmap, apex::text::AtlasDirtyRect)>,
    drawable: bool,
    stats: FrameStats,
    window_scope: Option<(u64, MultiWindowControl)>,
    stats_sink: Option<Rc<Cell<FrameStats>>>,
    sample_stages: bool,
    sampled_wait_started: Option<Instant>,
    sampled_wake: Option<Instant>,
    sampled_request: Option<ScheduledRedrawSample>,
    close_guard: Option<Box<dyn FnMut() -> bool>>,
}

impl<F> App<F> {
    pub(crate) fn new(backend: Backend, vsync: bool, background: Color, callback: F) -> Self {
        Self {
            backend,
            vsync,
            background,
            callback,
            graphics: None,
            frame_requests: None,
            scene: Scene::default(),
            items: Vec::new(),
            paint_scratch: PaintScratch::with_capacity(128),
            scene_dirty: false,
            occluded: false,
            retry_at: None,
            animation_at: None,
            present_at: None,
            accessibility: None,
            pending_atlas_dirty: Vec::new(),
            drawable: false,
            stats: FrameStats::default(),
            window_scope: None,
            stats_sink: None,
            sample_stages: std::env::var_os("APEX_BENCHMARK_FRAMES_CSV").is_some(),
            sampled_wait_started: None,
            sampled_wake: None,
            sampled_request: None,
            close_guard: None,
        }
    }

    /// 注入可否决关闭请求的守卫回调（透传至 `DesktopApp::should_close`）。
    #[allow(dead_code)]
    pub(crate) fn with_close_guard(mut self, guard: impl FnMut() -> bool + 'static) -> Self {
        self.close_guard = Some(Box::new(guard));
        self
    }

    pub(crate) fn with_window_scope(
        mut self,
        id: u64,
        control: MultiWindowControl,
        stats_sink: Rc<Cell<FrameStats>>,
    ) -> Self {
        self.window_scope = Some((id, control));
        self.stats_sink = Some(stats_sink);
        self
    }
}

impl<F> Drop for App<F> {
    fn drop(&mut self) {
        if let Some(sink) = &self.stats_sink {
            let mut stats = self.stats;
            stats.set_view_sync(sink.get().view_sync());
            sink.set(stats);
        }
        // Invalidate weak wake handles before the view/observer callback's captures are dropped.
        self.frame_requests = None;
    }
}

impl<F: FnMut(&mut WindowContext<'_>, AppEvent) -> Result<(), RenderError>> DesktopApp for App<F> {
    type Error = RenderError;

    fn benchmark_frame_sampling(&self) -> bool {
        self.sample_stages
    }

    fn benchmark_wake_observed(&mut self, wait_started: Option<Instant>, wake: Option<Instant>) {
        self.sampled_wait_started = wait_started;
        self.sampled_wake = wake;
    }

    fn benchmark_redraw_requested(&mut self, deadline: Instant, requested: Instant) {
        self.sampled_request = Some(ScheduledRedrawSample {
            deadline,
            requested,
            wait_started: self.sampled_wait_started,
            wake: self.sampled_wake,
        });
    }

    fn ready(&mut self, window: &Window, dispatcher: &Dispatcher) -> Result<(), Self::Error> {
        let presenter = Presenter::new(window, self.backend, self.vsync, self.sample_stages)?;
        let requests = self.frame_requests.insert(Arc::new(FrameRequestState {
            window: window.clone(),
            pending: AtomicBool::new(false),
        }));
        let mut context = WindowContext {
            window,
            dispatcher,
            background: &mut self.background,
            scene: &mut self.scene,
            scene_dirty: &mut self.scene_dirty,
            animation_at: &mut self.animation_at,
            present_at: &mut self.present_at,
            accessibility: &mut self.accessibility,
            pending_atlas_dirty: &mut self.pending_atlas_dirty,
            frame_requests: requests,
            inside_frame: false,
            window_scope: self
                .window_scope
                .as_ref()
                .map(|(id, control)| (*id, control)),
        };
        (self.callback)(&mut context, AppEvent::Ready)?;
        self.drawable = window.physical_size().is_drawable();
        self.graphics = Some((dispatcher.clone(), presenter));
        Ok(())
    }

    fn take_accessibility_update(&mut self) -> Option<TreeUpdate> {
        self.accessibility.take()
    }

    fn should_close(&mut self) -> bool {
        self.close_guard.as_mut().is_none_or(|guard| guard())
    }

    fn will_terminate(&mut self) {
        if let (Some((dispatcher, _)), Some(requests)) = (&self.graphics, &self.frame_requests) {
            let window = requests.window.clone();
            let mut context = WindowContext {
                window: &window,
                dispatcher,
                background: &mut self.background,
                scene: &mut self.scene,
                scene_dirty: &mut self.scene_dirty,
                animation_at: &mut self.animation_at,
                present_at: &mut self.present_at,
                accessibility: &mut self.accessibility,
                pending_atlas_dirty: &mut self.pending_atlas_dirty,
                frame_requests: requests,
                inside_frame: false,
                window_scope: self
                    .window_scope
                    .as_ref()
                    .map(|(id, control)| (*id, control)),
            };
            let _ = (self.callback)(&mut context, AppEvent::WillTerminate);
        }
    }

    fn window_state_changed(&mut self, state: &apex::platform::WindowStateSnapshot) {
        if let (Some((dispatcher, _)), Some(requests)) = (&self.graphics, &self.frame_requests) {
            let window = requests.window.clone();
            let mut context = WindowContext {
                window: &window,
                dispatcher,
                background: &mut self.background,
                scene: &mut self.scene,
                scene_dirty: &mut self.scene_dirty,
                animation_at: &mut self.animation_at,
                present_at: &mut self.present_at,
                accessibility: &mut self.accessibility,
                pending_atlas_dirty: &mut self.pending_atlas_dirty,
                frame_requests: requests,
                inside_frame: false,
                window_scope: self
                    .window_scope
                    .as_ref()
                    .map(|(id, control)| (*id, control)),
            };
            let _ = (self.callback)(&mut context, AppEvent::WindowStateChanged(*state));
        }
    }

    fn reopened(&mut self, has_visible_windows: bool) {
        if let (Some((dispatcher, _)), Some(requests)) = (&self.graphics, &self.frame_requests) {
            let window = requests.window.clone();
            let mut context = WindowContext {
                window: &window,
                dispatcher,
                background: &mut self.background,
                scene: &mut self.scene,
                scene_dirty: &mut self.scene_dirty,
                animation_at: &mut self.animation_at,
                present_at: &mut self.present_at,
                accessibility: &mut self.accessibility,
                pending_atlas_dirty: &mut self.pending_atlas_dirty,
                frame_requests: requests,
                inside_frame: false,
                window_scope: self
                    .window_scope
                    .as_ref()
                    .map(|(id, control)| (*id, control)),
            };
            let _ = (self.callback)(&mut context, AppEvent::Reopened(has_visible_windows));
        }
    }

    fn retry_redraw_at(&self) -> Option<Instant> {
        if self.drawable && !self.occluded {
            if self.retry_at.is_some() {
                return self.retry_at;
            }
            self.animation_at.map(|at| {
                if self.present_at == Some(at) {
                    at.checked_sub(PACING_LEAD).unwrap_or(at)
                } else {
                    at
                }
            })
        } else {
            None
        }
    }

    /// 窗口不可绘制或被遮挡时的逻辑唤醒截止时间。
    ///
    /// 与 [`Self::retry_redraw_at`] 互斥：可绘制时由渲染节拍驱动，不可绘制时才启用本路径，
    /// 保证隐藏窗口仍能按请求运行业务逻辑而不产生任何 GPU/绘制提交。
    fn hidden_logic_at(&self) -> Option<Instant> {
        if self.drawable && !self.occluded {
            None
        } else {
            self.animation_at
        }
    }

    fn event(&mut self, window: &Window, event: Event) -> Result<(), Self::Error> {
        let Some((dispatcher, presenter)) = &mut self.graphics else {
            return Ok(());
        };
        let Some(requests) = &self.frame_requests else {
            return Ok(());
        };
        let mut context = WindowContext {
            window,
            dispatcher,
            background: &mut self.background,
            scene: &mut self.scene,
            scene_dirty: &mut self.scene_dirty,
            animation_at: &mut self.animation_at,
            present_at: &mut self.present_at,
            accessibility: &mut self.accessibility,
            pending_atlas_dirty: &mut self.pending_atlas_dirty,
            frame_requests: requests,
            inside_frame: false,
            window_scope: self
                .window_scope
                .as_ref()
                .map(|(id, control)| (*id, control)),
        };
        self.drawable = window.physical_size().is_drawable();
        match event {
            Event::Redraw => {
                let sampled_request = if self.sample_stages {
                    self.sampled_request.take()
                } else {
                    None
                };
                let now = RealClock.now();
                if !self.drawable || self.occluded || self.retry_at.is_some_and(|at| now < at) {
                    // 不可绘制或被遮挡：仍按计划运行业务逻辑回调，但绝不进入绘制与提交。
                    // 这样隐藏窗口的计时器、后台任务与状态更新不会因遮挡而停摆，
                    // 同时保持「隐藏时零 GPU 提交」。
                    let hidden_due = context.animation_at.is_some_and(|at| now >= at);
                    if hidden_due {
                        *context.animation_at = None;
                        // 用 `inside_frame` 抑制回调期间的绘制请求；本分支随后直接返回，
                        // 因此不会发生任何 GPU/软件提交。复位后立即离开作用域，
                        // 用 `let _ =` 明确表达「该写入只为退出清理，不参与后续计算」。
                        context.inside_frame = true;
                        let result = (self.callback)(&mut context, AppEvent::Frame(now));
                        context.inside_frame = false;
                        let _ = context.inside_frame;
                        result?;
                    }
                    return Ok(());
                }
                self.retry_at = None;
                // Paced frames start immediately after the previous presentation boundary,
                // perform all work, and report their presentation at the scheduled boundary
                // instead of at wake time.
                let paced_target = context.present_at.filter(|&at| now + PACING_LEAD >= at);
                let (scheduled, frame_now) = if let Some(at) = paced_target {
                    *context.present_at = None;
                    (true, at)
                } else {
                    (context.animation_at.is_some_and(|at| now >= at), now)
                };
                let requested = requests.pending.swap(false, Ordering::AcqRel);
                if scheduled {
                    *context.animation_at = None;
                }
                if scheduled || requested {
                    context.inside_frame = true;
                    (self.callback)(&mut context, AppEvent::Frame(frame_now))?;
                    context.inside_frame = false;
                }
                let started = Instant::now();
                let started_paint_list = *context.scene_dirty;
                if started_paint_list {
                    context.scene.take_changes();
                    *context.scene_dirty = false;
                    // 复用遍历栈与绘制项缓冲，消除稳态帧每次重扫场景树的堆分配。
                    context
                        .scene
                        .collect_paint_items_with_scratch(&mut self.items, &mut self.paint_scratch);
                }
                let paint_list = if started_paint_list {
                    started.elapsed()
                } else {
                    Duration::ZERO
                };
                if !context.pending_atlas_dirty.is_empty() {
                    let dirty_regions = std::mem::take(context.pending_atlas_dirty);
                    let _uploaded = presenter.upload_atlas_dirty_rects(&dirty_regions);
                }
                match presenter.draw(
                    window,
                    *context.background,
                    &self.items,
                    context.scene.damage(),
                )? {
                    Draw::Presented(backend, gpu, prepare, present) => {
                        context.scene.clear_damage();
                        let finished = Instant::now();
                        self.stats.record(gpu, finished - now, finished - started);
                        self.stats.set_render_stages(paint_list, prepare, present);
                        if let Some(target) = paced_target {
                            wait_until_present(target);
                        }
                        // A frame whose work finished before its boundary is displayed at that
                        // boundary even if the waiting thread was descheduled briefly; only a
                        // genuine overrun (`finished > target`) is reported as a late present.
                        let presented_at = paced_target
                            .filter(|&target| finished <= target)
                            .unwrap_or(finished);
                        let _sample_scope = self.sample_stages.then(|| {
                            FrameSampleScope::new(
                                self.stats,
                                BenchmarkFrameSample::new(
                                    presenter.sampled_prepare(),
                                    sampled_request,
                                    now,
                                ),
                            )
                        });
                        (self.callback)(
                            &mut context,
                            AppEvent::Presented(backend, self.stats, presented_at),
                        )?;
                    }
                    #[cfg(feature = "gpu")]
                    Draw::Retry => self.retry_at = Some(Instant::now() + Duration::from_millis(8)),
                    Draw::Idle => {}
                }
            }
            event => {
                if let Event::Occluded(occluded) = event {
                    self.occluded = occluded;
                    self.retry_at = None;
                }
                if matches!(
                    event,
                    Event::Resized(_) | Event::ScaleFactorChanged(_) | Event::Occluded(false)
                ) {
                    window.request_redraw();
                }
                (self.callback)(&mut context, AppEvent::Window(event))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "desktop_tests.rs"]
mod tests;
