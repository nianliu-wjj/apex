use std::error::Error as StdError;
use std::sync::Arc;
use std::time::Instant;

use accesskit::TreeUpdate;
use accesskit_winit::Adapter;
use thiserror::Error;
use winit::application::ApplicationHandler;
use winit::error::{EventLoopError, OsError};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::platform::dispatcher::Message;
use crate::platform::event::normalize;
use crate::platform::{Dispatcher, Event, Window, WindowOptions};

/// Callbacks executed on the desktop UI thread.
pub trait DesktopApp {
    /// Application callback error returned to the caller of [`run_window`].
    type Error: StdError + 'static;

    /// Initializes state for the native window before its first draw.
    /// # Errors
    /// Return an error to close the event loop and report failure to the caller.
    fn ready(&mut self, window: &Window, dispatcher: &Dispatcher) -> Result<(), Self::Error>;

    /// Handles a normalized input or window event.
    /// # Errors
    /// Return an error to close the event loop and report failure to the caller.
    fn event(&mut self, window: &Window, event: Event) -> Result<(), Self::Error>;

    /// Supplies a pending semantic update after a native event, if any.
    fn take_accessibility_update(&mut self) -> Option<TreeUpdate> {
        None
    }

    /// Earliest pending frame deadline, including a retry of an unavailable draw.
    fn retry_redraw_at(&self) -> Option<Instant> {
        None
    }

    /// 窗口不可绘制或被遮挡时的逻辑唤醒截止时间。
    ///
    /// 与 [`Self::retry_redraw_at`] 互斥：可绘制时由渲染节拍驱动，不可绘制时才启用本路径，
    /// 使隐藏窗口仍能按请求运行业务逻辑而不产生任何绘制提交。
    fn hidden_logic_at(&self) -> Option<Instant> {
        None
    }

    /// 应用即将终止时的全局通知。
    ///
    /// 对应 native `Event::LoopExiting`，在事件循环真正退出前调用一次。此时全部窗口即将销毁，
    /// 但回调仍可安全访问应用状态（例如冲刷未保存数据、释放全局资源）。
    ///
    /// 与 `CloseRequested` 的区别：后者是单个窗口的关闭请求且可被拒绝，本回调只在事件循环
    /// 确定退出时触发，且不提供拒绝能力。
    fn will_terminate(&mut self) {}

    /// 收到窗口关闭请求时的可否决钩子（§12.2）：返回 `false` 阻止本次关闭（例如弹出未保存确认框）。
    fn should_close(&mut self) -> bool {
        true
    }

    /// 窗口即将关闭或状态变更时的持久化通知回调（§12.2）。
    fn window_state_changed(&mut self, _state: &crate::platform::window::WindowStateSnapshot) {}

    /// 原生应用被重新激活时的通知，携带是否仍有可见窗口。
    ///
    /// 上游 Floem 0.2.0 只声明了该事件而未派发；Apex 在此提供真实入口，因此这属于超出上游
    /// 现有实现的开发支持，不能据此宣称与上游原生行为等价。
    fn reopened(&mut self, _has_visible_windows: bool) {}

    /// 应用挂起 / 退至后台通知（`SUPPLEMENT_AND_OPTIMIZATION.md` §3.1 / #61）。
    fn suspended(&mut self) {}

    /// 应用恢复前台运行通知（#61）。
    fn resumed(&mut self) {}

    /// 系统内存压力告警回调（用于释放缓存、收缩图集或卸载非活动标签页，#61）。
    fn low_memory(&mut self) {}

    /// OS 文件关联或命令行单实例交接传入的待打开文件路径列表（#61）。
    fn opened_files(&mut self, _paths: &[std::path::PathBuf]) {}

    /// 自定义 URL Scheme（如 `apex://...`）传入的待处理深链列表（#61）。
    fn opened_urls(&mut self, _urls: &[String]) {}

    /// 应用整体前台激活态变更通知（#61）。
    fn activation_changed(&mut self, _active: bool) {}

    /// 系统外观/减少动效/对比度等系统偏好变更通知（#61）。
    fn system_preferences_changed(&mut self) {}

    /// 显示器拓扑或 DPI 缩放变更通知（热插拔/混合 DPI，#61）。
    fn displays_changed(&mut self) {}

    /// 会话即将结束（用户注销/关机/系统退出循环前）通知（#61）。
    fn session_end(&mut self) {}

    /// 跨平台统一生命周期状态迁移驱动回调（对接 [`crate::platform::PlatformLifecycle`]，#61）。
    fn lifecycle_changed(&mut self, _state: crate::platform::PlatformLifecycle) {}

    /// Enables the narrow opt-in native benchmark observations below.
    #[must_use]
    fn benchmark_frame_sampling(&self) -> bool {
        false
    }

    /// Observes winit entering a turn after a timer or cancelled wait. Poll/initial turns are absent.
    fn benchmark_wake_observed(&mut self, _wait_started: Option<Instant>, _wake: Option<Instant>) {}

    /// Observes a due single-window timer request, using the existing pre-request monotonic time.
    fn benchmark_redraw_requested(&mut self, _deadline: Instant, _requested: Instant) {}
}

/// Why the desktop event loop was unable to run.
#[derive(Debug, Error)]
pub enum DesktopError<E: StdError + 'static> {
    /// The desktop loop could not be initialized or run.
    #[error("Could not run the desktop event loop.")]
    EventLoop(#[from] EventLoopError),
    /// The window manager declined to create a window.
    #[error("Could not create the desktop window.")]
    Window(#[from] OsError),
    /// An application callback requested exit by returning an error.
    #[error("The desktop application callback failed.")]
    Callback(#[source] E),
}

/// Creates a window and waits for native events. Call once on the process main thread.
/// # Errors
/// Returns platform errors or the first callback error.
pub fn run_window<A: DesktopApp>(
    options: WindowOptions,
    app: &mut A,
) -> Result<(), DesktopError<A::Error>> {
    let event_loop = EventLoop::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut handler = Handler {
        app,
        options,
        dispatcher: Dispatcher::new(event_loop.create_proxy()),
        accessibility: None,
        window: None,
        retry_requested: false,
        error: None,
        termination_notified: false,
    };
    let result = event_loop.run_app(&mut handler);
    if let Some(error) = handler.error {
        return Err(error);
    }
    result.map_err(DesktopError::EventLoop)
}

struct Handler<'a, A: DesktopApp> {
    app: &'a mut A,
    options: WindowOptions,
    dispatcher: Dispatcher,
    accessibility: Option<Adapter>,
    window: Option<Window>,
    retry_requested: bool,
    error: Option<DesktopError<A::Error>>,
    /// 保证 `will_terminate` 在一次运行中最多触发一次。
    termination_notified: bool,
}

impl<A: DesktopApp> Handler<'_, A> {
    fn dispatch(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        if event_loop.exiting() {
            return;
        }
        let Some(window) = &self.window else { return };
        let closing = matches!(event, Event::CloseRequested);
        #[cfg(feature = "logging")]
        let _input_span = apex_base::log::span!(apex_base::log::Level::Debug, "apex.input").enter();
        if let Err(error) = self.app.event(window, event) {
            #[cfg(feature = "logging")]
            apex_base::log::error!(target: "apex.platform", error = ?error, "desktop callback failed");
            self.error = Some(DesktopError::Callback(error));
            event_loop.exit();
        } else if closing {
            if self.app.should_close() {
                if let Some(window) = &self.window {
                    self.app.window_state_changed(&window.state_snapshot());
                }
                #[cfg(feature = "logging")]
                apex_base::log::info!(target: "apex.platform", "window close accepted");
                event_loop.exit();
            } else {
                #[cfg(feature = "logging")]
                apex_base::log::info!(target: "apex.platform", "window close vetoed by application");
            }
        } else if let Some(adapter) = &mut self.accessibility
            && let Some(update) = self.app.take_accessibility_update()
        {
            adapter.update_if_active(|| update);
        }
    }

    fn request_due_redraw(&mut self, now: Instant) -> ControlFlow {
        let mut control = ControlFlow::Wait;
        if !self.retry_requested
            && let Some(window) = &self.window
            && let Some(at) = self.app.retry_redraw_at()
        {
            if at <= now {
                self.retry_requested = true;
                if self.app.benchmark_frame_sampling() {
                    self.app.benchmark_redraw_requested(at, now);
                }
                window.request_redraw();
            } else {
                control = ControlFlow::WaitUntil(at);
            }
        } else if let Some(window) = &self.window
            && let Some(at) = self.app.hidden_logic_at()
        {
            // 不可绘制/被遮挡：仍然安排逻辑唤醒，request_redraw 会进入上面的逻辑分支，
            // 只运行回调与状态推进，不进行任何绘制提交。
            // 不设置 `retry_requested`：该标志只用于「一次到期重绘」去重，而逻辑唤醒需要
            // 能被后续每次到期重新触发，否则隐藏窗口在第一次之后就会永久停摆。
            if at <= now {
                window.request_redraw();
            } else {
                control = ControlFlow::WaitUntil(at);
            }
        }
        control
    }
}

impl<A: DesktopApp> ApplicationHandler<Message> for Handler<'_, A> {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if !event_loop.exiting() {
            let now = Instant::now();
            if self.app.benchmark_frame_sampling() {
                let (wait_started, wake) = match cause {
                    StartCause::ResumeTimeReached { start, .. }
                    | StartCause::WaitCancelled { start, .. } => (Some(start), Some(now)),
                    _ => (None, None),
                };
                self.app.benchmark_wake_observed(wait_started, wake);
            }
            self.request_due_redraw(now);
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.app.resumed();
        self.app
            .lifecycle_changed(crate::platform::PlatformLifecycle::Foreground);
        if self.window.is_some() || event_loop.exiting() {
            return;
        }
        match event_loop.create_window(self.options.attributes()) {
            Ok(native) => {
                if self.options.accessibility {
                    // The platform adapter must subscribe before the window is first shown.
                    self.accessibility = Some(Adapter::with_event_loop_proxy(
                        event_loop,
                        &native,
                        self.dispatcher.proxy(),
                    ));
                    native.set_visible(true);
                }
                let window = Window(Arc::new(native));
                match self.app.ready(&window, &self.dispatcher) {
                    Ok(()) => {
                        window.request_redraw();
                        self.window = Some(window);
                    }
                    Err(error) => {
                        self.error = Some(DesktopError::Callback(error));
                        event_loop.exit();
                    }
                }
            }
            Err(error) => {
                self.error = Some(DesktopError::Window(error));
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Message) {
        if event_loop.exiting() {
            return;
        }
        match event {
            Message::Task(task, _permit) => task(),
            Message::Close(_permit) => self.dispatch(event_loop, Event::CloseRequested),
            Message::Window(_, _permit) => {}
            Message::Accessibility(event) => {
                if self
                    .window
                    .as_ref()
                    .is_some_and(|window| window.0.id() == event.window_id)
                {
                    self.dispatch(event_loop, Event::Accessibility(event.window_event));
                }
            }
            Message::Reopen(_permit) => {
                let has_visible_windows = self.window.is_some();
                self.app.reopened(has_visible_windows);
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.app.suspended();
        self.app
            .lifecycle_changed(crate::platform::PlatformLifecycle::Background);
    }

    fn memory_warning(&mut self, _event_loop: &ActiveEventLoop) {
        self.app.low_memory();
        self.app
            .lifecycle_changed(crate::platform::PlatformLifecycle::LowMemory);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.as_ref().filter(|window| window.0.id() == id) else {
            return;
        };
        if let Some(adapter) = &mut self.accessibility {
            adapter.process_event(&window.0, &event);
        }
        if let Some(event) = normalize(event, window.scale_factor()) {
            match &event {
                Event::Redraw => self.retry_requested = false,
                Event::Focused(active) => self.app.activation_changed(*active),
                Event::ThemeChanged(_) => self.app.system_preferences_changed(),
                Event::ScaleFactorChanged(_) => self.app.displays_changed(),
                _ => {}
            }
            self.dispatch(event_loop, event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if event_loop.exiting() {
            return;
        }
        let control = self.request_due_redraw(Instant::now());
        event_loop.set_control_flow(control);
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // native `LoopExiting`：在事件循环确定退出前把全局终止通知交给应用。
        // 此时窗口仍存活，应用可以安全读取自身状态完成最后一次冲刷。
        if !self.termination_notified {
            self.termination_notified = true;
            self.app.will_terminate();
        }
    }
}

#[cfg(all(test, target_os = "windows"))]
#[path = "desktop_tests.rs"]
mod tests;
