//! Application CLI configuration, desktop [`WorkbenchObserver`], and headless smoke orchestration.

mod benchmark_frames;

use benchmark_frames::{BenchmarkFrames, Metadata};

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use apex::core::{Color, PhysicalSize};
use apex::inspector::{FrameProfiler, Inspector};
use apex::reactive::Reactive;
use apex::runtime::{
    Backend, FrameStats, HeadlessWindow, Scene, Ui, UiError, ViewHost, ViewObserver, Window,
    WindowOptions, run_view_with_observer,
};

use crate::state::{WorkbenchState, WorkbenchTab};
use crate::telemetry::{
    FpsTracker, FrameScheduleState, SamplingMode, ScheduleAction, TargetRefreshRate,
    TelemetrySnapshot,
};
use crate::ui::render_workbench;

/// Default desktop window logical width in pixels.
pub const WINDOW_WIDTH: u32 = 1080;

/// Default desktop window logical height in pixels.
pub const WINDOW_HEIGHT: u32 = 740;

/// Minimum interval between consecutive over-budget warning log entries to prevent log flooding.
const OVER_BUDGET_LOG_INTERVAL: Duration = Duration::from_secs(2);

/// Maximum animation time step clamped per frame so window moves never jump wave phase abruptly.
const MAX_ANIMATION_DT_SECS: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BenchmarkScenario {
    Stress,
    Table,
}

/// Parsed command-line launch options for the Apex Workbench application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppConfig {
    backend: Backend,
    vsync: bool,
    headless: bool,
    benchmark: Option<BenchmarkScenario>,
    target_rate: TargetRefreshRate,
    initial_mode: SamplingMode,
    show_help: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            backend: Backend::Auto,
            vsync: true,
            headless: false,
            benchmark: None,
            target_rate: TargetRefreshRate::Hz120,
            initial_mode: SamplingMode::Continuous,
            show_help: false,
        }
    }
}

impl AppConfig {
    /// Selected graphics presenter backend (`Auto`, `Gpu`, or `Software`).
    #[must_use]
    pub const fn backend(self) -> Backend {
        self.backend
    }

    /// Whether vertical sync capping is enabled.
    #[must_use]
    pub const fn vsync(self) -> bool {
        self.vsync
    }

    /// Whether to run non-interactive offscreen headless verification and exit.
    #[must_use]
    pub const fn headless(self) -> bool {
        self.headless
    }

    /// Initial target refresh-rate tier.
    #[must_use]
    pub const fn target_rate(self) -> TargetRefreshRate {
        self.target_rate
    }

    /// Initial frame sampling mode.
    #[must_use]
    pub const fn initial_mode(self) -> SamplingMode {
        self.initial_mode
    }

    /// Whether the caller requested CLI usage help.
    #[must_use]
    pub const fn show_help(self) -> bool {
        self.show_help
    }
}

/// Returns concise CLI usage instructions logged when `--help` / `-h` is supplied.
#[must_use]
pub const fn usage_text() -> &'static str {
    "Usage: apex-workbench [--headless | --benchmark | --benchmark-table] [--software | --gpu] [--no-vsync] [--idle] [--target-fps <60|120|144|165|180|240>] [--help]\nSoftware rendering is the default; pass --gpu to enable GPU rendering."
}

/// Parses CLI arguments (excluding `argv[0]`) into an [`AppConfig`].
///
/// # Errors
/// Returns an error if an unrecognized flag is passed or `--target-fps` is missing/unsupported.
pub fn parse_args<I, S>(args: I) -> anyhow::Result<AppConfig>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut config = AppConfig::default();
    let mut target_rate = None;
    let mut iter = args.into_iter();
    while let Some(raw) = iter.next() {
        let arg = raw.as_ref();
        match arg {
            "--headless" => config.headless = true,
            "--benchmark" | "--benchmark-table" => {
                anyhow::ensure!(config.benchmark.is_none(), "Choose one benchmark scenario");
                config.benchmark = Some(if arg == "--benchmark-table" {
                    BenchmarkScenario::Table
                } else {
                    BenchmarkScenario::Stress
                });
            }
            "--software" => config.backend = Backend::Software,
            "--gpu" => config.backend = Backend::Gpu,
            "--no-vsync" => config.vsync = false,
            "--idle" => config.initial_mode = SamplingMode::OnDemandIdle,
            "--help" | "-h" => config.show_help = true,
            "--target-fps" => {
                let value = iter.next().context(
                    "Missing value after --target-fps (expected 60, 120, 144, 165, 180, or 240)",
                )?;
                let hz: u32 = value.as_ref().parse().with_context(|| {
                    format!("Invalid integer for --target-fps: {}", value.as_ref())
                })?;
                target_rate = Some(TargetRefreshRate::from_hz(hz).with_context(|| {
                    format!(
                        "Unsupported --target-fps {hz}; supported tiers: 60, 120, 144, 165, 180, 240"
                    )
                })?);
            }
            other => bail!("Unknown CLI argument: {other}. {}", usage_text()),
        }
    }
    anyhow::ensure!(
        config.benchmark.is_none()
            || (!config.headless && config.initial_mode == SamplingMode::Continuous),
        "Benchmarks require a native window and continuous sampling"
    );
    if let Some(rate) = target_rate {
        config.target_rate = rate;
    } else if config.benchmark == Some(BenchmarkScenario::Table) {
        config.target_rate = TargetRefreshRate::Hz60;
    }
    Ok(config)
}

/// Builds the reactive [`ViewHost`] mounting [`render_workbench`] onto `graph`.
#[must_use]
pub fn build_view_host(graph: Reactive, state: WorkbenchState) -> ViewHost {
    ViewHost::new(graph, move || render_workbench(&state))
}

/// Sixty seconds of presentation metrics, excluding startup and shader warmup.
struct DesktopBenchmark {
    scenario: BenchmarkScenario,
    last_scroll_at: Option<Instant>,
    scrolled: bool,
    scrolled_frames: usize,
    warmup_started: Option<Instant>,
    last_frame: Option<Instant>,
    consecutive_late_intervals: usize,
    max_consecutive_late_intervals: usize,
    frame_cadence: FrameProfiler,
    frame_export: Option<BenchmarkFrames>,
    sync: FrameProfiler,
    render: FrameProfiler,
    stages: [FrameProfiler; 6],
    frames: usize,
    gpu_frames: usize,
    max_draws: u32,
    max_instances: usize,
    instance_upload_bytes: u64,
    texture_upload_bytes: u64,
    finished: Rc<Cell<Option<bool>>>,
}

impl DesktopBenchmark {
    fn new(scenario: BenchmarkScenario, finished: Rc<Cell<Option<bool>>>) -> Self {
        const CAPACITY: usize = 24_000;
        Self {
            scenario,
            last_scroll_at: None,
            scrolled: false,
            scrolled_frames: 0,
            warmup_started: None,
            last_frame: None,
            consecutive_late_intervals: 0,
            max_consecutive_late_intervals: 0,
            frame_cadence: FrameProfiler::new(CAPACITY, 1000.0 / 180.0),
            frame_export: BenchmarkFrames::from_env(),
            sync: FrameProfiler::new(CAPACITY, 1.5),
            render: FrameProfiler::new(CAPACITY, 4.0),
            stages: std::array::from_fn(|_| FrameProfiler::new(CAPACITY, 4.0)),
            frames: 0,
            gpu_frames: 0,
            max_draws: 0,
            max_instances: 0,
            instance_upload_bytes: 0,
            texture_upload_bytes: 0,
            finished,
        }
    }

    fn scroll_table(&mut self, ui: &mut Ui, now: Instant) {
        let dt = self.last_scroll_at.replace(now).map_or(1.0 / 60.0, |last| {
            now.saturating_duration_since(last).as_secs_f64()
        });
        if let Some(table) = ui.find_by_key("vtable-data")
            && let Some(&body) = ui.children(table).and_then(|children| children.get(1))
            && let Some((offset, _)) = ui.scroll_position(body)
        {
            // Move one row per 60 Hz frame at normal cadence, independent of pacing.
            self.scrolled |= ui.scroll_to(body, offset + dt * 1560.0);
        }
    }

    fn record(
        &mut self,
        backend: Backend,
        stats: FrameStats,
        now: Instant,
        diagnostics: &FpsTracker,
    ) {
        let scrolled = std::mem::take(&mut self.scrolled);
        if self.finished.get().is_some() {
            return;
        }
        let start = *self.warmup_started.get_or_insert(now) + Duration::from_secs(2);
        if now < start {
            return;
        }
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        let interval = self
            .last_frame
            .replace(now)
            .map(|last| now.saturating_duration_since(last));
        if let Some(interval) = interval {
            let interval = ms(interval);
            self.frame_cadence.record(interval);
            self.consecutive_late_intervals =
                if interval > 1000.0 / f64::from(diagnostics.effective_target_hz()) {
                    self.consecutive_late_intervals + 1
                } else {
                    0
                };
            self.max_consecutive_late_intervals = self
                .max_consecutive_late_intervals
                .max(self.consecutive_late_intervals);
        }
        self.frames += 1;
        self.scrolled_frames += usize::from(scrolled);
        let sync = stats.view_sync();
        self.sync.record(ms(sync.total()));
        let stages = [
            *sync.build(),
            *sync.reconcile(),
            *sync.layout(),
            *sync.paint(),
            stats.prepare(),
            stats.present(),
        ];
        for (profiler, elapsed) in self.stages.iter_mut().zip(stages) {
            profiler.record(ms(elapsed));
        }
        self.render.record(ms(stats.last_render_time()));
        #[cfg(feature = "gpu")]
        if let Some(gpu) = stats.last_gpu_frame() {
            self.gpu_frames += 1;
            self.max_draws = self.max_draws.max(*gpu.draw_calls());
            self.max_instances = self.max_instances.max(*gpu.instances());
            self.instance_upload_bytes += gpu.instance_upload_bytes();
            self.texture_upload_bytes += gpu.texture_upload_bytes();
        }
        let elapsed = now - start;
        if let Some(export) = &mut self.frame_export {
            export.record(self.frames, stats, elapsed, interval);
        }
        if elapsed >= Duration::from_secs(60) {
            let fps = self.frames as f64 / elapsed.as_secs_f64();
            let rate = diagnostics.effective_target_hz();
            let passed = self.budget_met(fps, rate, backend);
            let [build, reconcile, layout, paint, prepare, present] = &self.stages;
            apex::log::info!(
                target: "apex.workbench.benchmark",
                scenario = ?self.scenario,
                backend = ?backend,
                debug = cfg!(debug_assertions),
                effective_hz = rate,
                seconds = elapsed.as_secs_f64(),
                fps = fps,
                gpu_frames = self.gpu_frames,
                scrolled_frames = self.scrolled_frames,
                passed = passed,
                cadence_p95_ms = self.frame_cadence.p95_ms(),
                max_consecutive_late_intervals = self.max_consecutive_late_intervals,
                sync_p95_ms = self.sync.p95_ms(),
                render_avg_ms = self.render.mean_ms(),
                render_p95_ms = self.render.p95_ms(),
                render_under_4ms_pct = 100.0 * self.render_budget_ratio(),
                build_p95_ms = build.p95_ms(),
                reconcile_p95_ms = reconcile.p95_ms(),
                layout_p95_ms = layout.p95_ms(),
                paint_p95_ms = paint.p95_ms(),
                prepare_p95_ms = prepare.p95_ms(),
                present_p95_ms = present.p95_ms(),
                max_draws = self.max_draws,
                max_instances = self.max_instances,
                instance_upload_bytes = self.instance_upload_bytes,
                texture_upload_bytes = self.texture_upload_bytes,
                "Completed 60s native benchmark"
            );
            self.finished.set(Some(passed));
            // The sample window and every existing budget have already been finalized. No disk IO
            // or per-frame printing occurs while recording, and export never changes these budgets.
            if let Some(export) = self.frame_export.take() {
                let metadata = Metadata {
                    scenario: match self.scenario {
                        BenchmarkScenario::Table => "Table",
                        BenchmarkScenario::Stress => "Stress",
                    },
                    backend: match backend {
                        Backend::Gpu => "Gpu",
                        Backend::GpuPreferred => "GpuPreferred",
                        Backend::Software => "Software",
                        Backend::Auto => "Auto",
                        Backend::Policy { .. } => "Policy",
                    },
                    effective_hz: rate,
                    elapsed,
                    observed_frames: self.frames,
                };
                match export.export(metadata) {
                    Ok(()) => {
                        apex::log::info!(target: "apex.workbench.benchmark", "Completed opt-in aligned frame export; coverage metadata is in the CSV")
                    }
                    Err(error) => {
                        apex::log::error!(target: "apex.workbench.benchmark", error = ?error, "Failed opt-in frame export; diagnostic dataset is unavailable")
                    }
                }
            }
        }
    }

    fn render_budget_ratio(&self) -> f64 {
        1.0 - self.render.over_budget_count() as f64 / self.frames.max(1) as f64
    }

    fn budget_met(&self, fps: f64, rate: u32, backend: Backend) -> bool {
        let minimum_fps = match rate {
            100.. => 0.9 * f64::from(rate),
            // Display modes reported as 60 Hz can actually run at 59.94 Hz.
            _ => 0.99 * f64::from(rate),
        };
        rate > 0
            && fps.is_finite()
            && self.frames > 1
            && self.frame_cadence.sample_count() > 0
            && self.sync.sample_count() > 0
            && self.render.sample_count() > 0
            && self.frame_cadence.p95_ms() <= 1000.0 / f64::from(rate)
            && self.max_consecutive_late_intervals < 2
            && match backend {
                Backend::Gpu | Backend::GpuPreferred => {
                    self.gpu_frames == self.frames && self.max_draws < 20
                }
                Backend::Software => self.gpu_frames == 0,
                Backend::Auto | Backend::Policy { .. } => false,
            }
            && (self.scenario != BenchmarkScenario::Table
                || self.scrolled_frames * 100 >= self.frames * 95)
            && self.sync.p95_ms() < 1.5
            && self.render.mean_ms() < 3.0
            && self.render.p95_ms() < 4.0
            && self.render_budget_ratio() >= 0.95
            && fps >= minimum_fps
    }
}

/// UI-thread [`ViewObserver`] bridging `apex-runtime` presentation events with [`FpsTracker`]
/// and [`FrameScheduleState`].
pub struct WorkbenchObserver {
    state: WorkbenchState,
    tracker: FpsTracker,
    scheduler: FrameScheduleState,
    vsync: bool,
    monitor_hz: Option<u32>,
    seen_config_rev: u64,
    seen_reset_nonce: u64,
    pending_force_hud: bool,
    last_frame_at: Option<Instant>,
    last_over_budget_log: Option<Instant>,
    last_inspection: Option<Instant>,
    animation_changed: bool,
    refresh_animation_labels: bool,
    last_animation_label: Option<Instant>,
    benchmark: Option<DesktopBenchmark>,
    first_presented_logged: bool,
}

impl WorkbenchObserver {
    /// Creates an observer synced to the initial configuration of `state`.
    #[must_use]
    pub fn new(state: WorkbenchState, vsync: bool) -> Self {
        let mode = state.sampling_mode();
        let rate = state.target_rate();
        let seen_config_rev = state.config_revision();
        let seen_reset_nonce = state.reset_nonce();
        Self {
            state,
            tracker: FpsTracker::new(mode, rate, vsync),
            scheduler: FrameScheduleState::new(mode, rate, vsync),
            vsync,
            monitor_hz: None,
            seen_config_rev,
            seen_reset_nonce,
            pending_force_hud: true,
            last_frame_at: None,
            last_over_budget_log: None,
            last_inspection: None,
            animation_changed: false,
            refresh_animation_labels: false,
            last_animation_label: None,
            benchmark: None,
            first_presented_logged: false,
        }
    }

    /// Returns the latest aggregated telemetry snapshot from the observer's tracker.
    #[must_use]
    pub fn snapshot(&self) -> TelemetrySnapshot {
        self.tracker.snapshot()
    }

    fn update_monitor_hz(&mut self, monitor_hz: Option<u32>, now: Instant) -> bool {
        if self.monitor_hz == monitor_hz {
            return false;
        }
        self.monitor_hz = monitor_hz;
        self.tracker.set_monitor_hz(monitor_hz);
        self.scheduler.reconfigure(
            self.state.sampling_mode(),
            self.state.target_rate(),
            self.vsync,
            monitor_hz,
            now,
        );
        self.state.set_telemetry(self.tracker.snapshot());
        true
    }

    /// Synchronizes any pending UI configuration or reset changes into the tracker and scheduler.
    fn sync_config_from_state(&mut self, now: Instant) -> bool {
        let rev = self.state.config_revision();
        let reset_nonce = self.state.reset_nonce();
        if rev == self.seen_config_rev && reset_nonce == self.seen_reset_nonce {
            return false;
        }
        self.seen_config_rev = rev;

        if reset_nonce != self.seen_reset_nonce {
            self.seen_reset_nonce = reset_nonce;
            self.tracker.reset();
        }

        let mode = self.state.sampling_mode();
        let rate = self.state.target_rate();
        self.tracker.set_mode(mode);
        self.tracker.set_target_rate(rate);
        self.scheduler
            .reconfigure(mode, rate, self.vsync, self.monitor_hz, now);
        self.pending_force_hud = true;
        true
    }
}

impl ViewObserver for WorkbenchObserver {
    fn on_ready(&mut self, window: &Window) {
        let size = window.physical_size();
        let scale = window.scale_factor();
        let monitor_hz = window.refresh_rate_hz();
        if !self.update_monitor_hz(monitor_hz, Instant::now()) {
            self.state.set_telemetry(self.tracker.snapshot());
        }
        apex::log::info!(
            target: "apex.workbench.lifecycle",
            width = *size.width(),
            height = *size.height(),
            scale = scale,
            monitor_hz = ?monitor_hz,
            effective_hz = self.tracker.effective_target_hz(),
            vsync = self.vsync,
            "Workbench desktop window ready"
        );
    }

    fn on_window_metrics_changed(&mut self, window: &Window, now: Instant) -> bool {
        let monitor_hz = window.refresh_rate_hz();
        let changed = self.update_monitor_hz(monitor_hz, now);
        if changed {
            apex::log::info!(
                target: "apex.workbench.lifecycle",
                monitor_hz = ?monitor_hz,
                effective_hz = self.tracker.effective_target_hz(),
                "Workbench display refresh rate changed"
            );
        }
        changed
    }

    fn on_frame(&mut self, now: Instant) -> bool {
        let _ = self.sync_config_from_state(now);
        let force_hud = std::mem::take(&mut self.pending_force_hud);
        let (action, advance_anim) = self.scheduler.on_frame(now, force_hud);
        let mut needs_sync = advance_anim
            && self
                .benchmark
                .as_ref()
                .is_some_and(|sample| sample.scenario == BenchmarkScenario::Table);

        self.animation_changed = advance_anim
            && self.state.is_animation_running()
            && self.state.active_tab() == WorkbenchTab::StressLab
            && !self.state.ui_config().reduced_motion();
        self.refresh_animation_labels = self.animation_changed
            && self.last_animation_label.is_none_or(|last| {
                now.saturating_duration_since(last) >= Duration::from_millis(50)
            });
        if self.refresh_animation_labels {
            self.last_animation_label = Some(now);
        }
        if self.animation_changed {
            let dt = self.last_frame_at.map_or(0.016_f32, |prev| {
                now.saturating_duration_since(prev)
                    .as_secs_f32()
                    .clamp(0.0, MAX_ANIMATION_DT_SECS)
            });
            self.state.advance_animation_phase(dt);
            needs_sync = true;
        }
        self.last_frame_at = Some(now);

        match action {
            ScheduleAction::None => {}
            ScheduleAction::PublishHud => {
                self.state.set_telemetry(self.tracker.snapshot());
                needs_sync = true;
            }
            ScheduleAction::EnterIdle => {
                self.tracker.mark_idle();
                self.state.set_telemetry(self.tracker.snapshot());
                needs_sync = true;
            }
        }

        needs_sync
    }

    fn animate_view(&mut self, ui: &mut Ui) -> Result<(), UiError> {
        if self.animation_changed {
            crate::ui::stress_lab::update_wave(ui, &self.state, self.refresh_animation_labels)?;
        }
        if let Some(sample) = &mut self.benchmark
            && sample.scenario == BenchmarkScenario::Table
            && let Some(now) = self.last_frame_at
        {
            sample.scroll_table(ui, now);
        }
        Ok(())
    }

    fn on_presented(&mut self, backend: Backend, stats: FrameStats, now: Instant) {
        let was_hud_settle = self.scheduler.is_settling_hud();
        self.scheduler.clear_settling_hud();

        if was_hud_settle && self.tracker.is_idle() {
            apex::log::info!(
                target: "apex.workbench.telemetry",
                total_frames = stats.frames(),
                gpu_submissions = stats.gpu_submissions(),
                "On-demand mode settled into zero-idle standby (0.0 FPS)"
            );
        }

        // 严格只在内存采样器中记录帧数据，绝不在此处写响应式 Signal，避免自激重绘循环。
        self.tracker.record_stats(backend, stats, now);
        if let Some(benchmark) = &mut self.benchmark {
            benchmark.record(backend, stats, now, &self.tracker);
        }

        if !self.first_presented_logged {
            self.first_presented_logged = true;
            apex::log::info!(
                target: "apex.workbench.lifecycle",
                backend = ?backend,
                frames = stats.frames(),
                render_ms = self.tracker.last_render_ms(),
                "First workbench frame presented"
            );
        }

        let render_ms = self.tracker.last_render_ms();
        let budget_ms = self.tracker.budget_ms();
        if render_ms > budget_ms {
            let log_allowed = self
                .last_over_budget_log
                .is_none_or(|prev| now.saturating_duration_since(prev) >= OVER_BUDGET_LOG_INTERVAL);
            if log_allowed {
                self.last_over_budget_log = Some(now);
                apex::log::warn!(
                    target: "apex.workbench.telemetry",
                    render_ms = render_ms,
                    budget_ms = budget_ms,
                    frames = stats.frames(),
                    "Frame render duration exceeded target budget"
                );
            }
        }

        self.scheduler.on_presented(now, was_hud_settle);
    }

    fn inspect_presented_view(&mut self, ui: &Ui, scene: &Scene, stats: FrameStats, now: Instant) {
        if !self.state.is_fps_expanded()
            || self.last_inspection.is_some_and(|last| {
                now.saturating_duration_since(last) < Duration::from_millis(500)
            })
        {
            return;
        }
        if let Some(bounds) = ui.viewport_bounds() {
            let snapshot = Inspector::new().capture(ui, scene, stats, bounds);
            self.tracker
                .record_inspected_counts(snapshot.nodes().len(), snapshot.paint_order().len());
            self.last_inspection = Some(now);
        }
    }

    fn accepts_input(&self) -> bool {
        self.benchmark.is_none()
    }

    fn should_close(&self) -> bool {
        self.benchmark
            .as_ref()
            .is_some_and(|benchmark| benchmark.finished.get().is_some())
    }

    fn next_frame_deadline(&mut self, now: Instant) -> Option<Instant> {
        let _ = self.sync_config_from_state(now);
        self.scheduler.next_deadline(now)
    }

    fn paces_presented_frames(&self) -> bool {
        true
    }
}

/// Launches the interactive native desktop window for Apex Workbench.
///
/// # Errors
/// Returns an error if native window creation, rendering, or reactive view sync fails.
pub fn run_desktop(config: &AppConfig) -> anyhow::Result<FrameStats> {
    apex::log::info!(
        target: "apex.workbench.lifecycle",
        backend = ?config.backend(),
        vsync = config.vsync(),
        mode = config.initial_mode().label(),
        target_hz = config.target_rate().hz(),
        "Starting Apex Workbench desktop session"
    );
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        config.initial_mode(),
        config.target_rate(),
        config.vsync(),
    );
    let mut observer = WorkbenchObserver::new(state.clone(), config.vsync());
    let benchmark_completed = Rc::new(Cell::new(None));
    if let Some(scenario) = config.benchmark {
        match scenario {
            BenchmarkScenario::Stress => {
                state.set_stress_node_count(crate::state::MAX_STRESS_NODES)
            }
            BenchmarkScenario::Table => state.set_active_tab(WorkbenchTab::VirtualTable),
        }
        observer.benchmark = Some(DesktopBenchmark::new(
            scenario,
            Rc::clone(&benchmark_completed),
        ));
    }
    let host = build_view_host(graph, state);
    let options = WindowOptions::new(
        "Apex Workbench · 综合展示与实时帧率监控",
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
    )
    .with_vsync(config.vsync());
    let stats = run_view_with_observer(
        options,
        config.backend(),
        Color::rgb(15, 20, 28),
        host,
        observer,
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        config.benchmark.is_none() || benchmark_completed.get().is_some(),
        "The native benchmark window closed before sampling completed"
    );
    anyhow::ensure!(
        config.benchmark.is_none()
            || cfg!(debug_assertions)
            || benchmark_completed.get() == Some(true),
        "Native release benchmark exceeded a performance budget; see the benchmark report"
    );
    apex::log::info!(
        target: "apex.workbench.lifecycle",
        frames = stats.frames(),
        gpu_submissions = stats.gpu_submissions(),
        last_render_ms = stats.last_render_time().as_secs_f64() * 1000.0,
        "Apex Workbench desktop session closed cleanly"
    );
    Ok(stats)
}

/// Runs a deterministic offscreen verification pass across all tabs, themes, and FPS bar states.
///
/// # Errors
/// Returns an error if scene synchronization, software rasterization, or invariant checks fail.
pub fn run_headless_smoke(config: &AppConfig) -> anyhow::Result<TelemetrySnapshot> {
    apex::log::info!(
        target: "apex.workbench.lifecycle",
        mode = config.initial_mode().label(),
        target_hz = config.target_rate().hz(),
        "Starting headless smoke verification"
    );

    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        config.initial_mode(),
        config.target_rate(),
        config.vsync(),
    );
    let mut tracker = FpsTracker::new(config.initial_mode(), config.target_rate(), config.vsync());
    let mut host = build_view_host(graph, state.clone());
    let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
    let mut window = HeadlessWindow::new(size, Color::rgb(15, 20, 28));

    // 1. 连续驱动 12 帧压测动画并记录真实软件光栅耗时（与桌面端一致：在同步前发布节流快照）。
    for step in 0..12_u32 {
        state.advance_animation_phase(0.016);
        if let Some(ui) = host.ui_mut() {
            crate::ui::stress_lab::update_wave(ui, &state, step % 4 == 0)?;
        }
        if step > 0 && step % 3 == 0 {
            state.set_telemetry(tracker.snapshot());
        }
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        let rendered = window.render()?;
        anyhow::ensure!(rendered, "expected headless frame {step} to render");
        tracker.record_stats(Backend::Software, window.stats(), Instant::now());
    }

    // 2. 验证场景与状态均未变时 HeadlessWindow 返回 false（零空闲重绘不变式）。
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    let idle_rendered = window.render()?;
    anyhow::ensure!(
        !idle_rendered,
        "unchanged scene must not trigger a redundant headless render"
    );

    // 3. 覆盖折叠底部监控栏、切组件实验室 + 邮箱校验、切浅色主题与十万行虚拟表。
    state.toggle_fps_expanded();
    state.set_active_tab(WorkbenchTab::ComponentLab);
    state.set_email_input(String::from("smoke@apex.dev"));
    state.submit_email();
    state.toggle_theme();
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    anyhow::ensure!(window.render()?, "component lab frame failed to render");
    tracker.record_stats(Backend::Software, window.stats(), Instant::now());

    state.toggle_fps_expanded();
    state.set_active_tab(WorkbenchTab::VirtualTable);
    state.toggle_wide_id_column();
    state.set_telemetry(tracker.snapshot());
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    anyhow::ensure!(window.render()?, "virtual table frame failed to render");
    tracker.record_stats(Backend::Software, window.stats(), Instant::now());

    let pixels = window.pixels();
    let first_pixel = pixels.first().copied().unwrap_or(0);
    anyhow::ensure!(
        pixels.iter().any(|&px| px != first_pixel),
        "headless framebuffer remained a flat solid background"
    );

    let final_snapshot = tracker.snapshot();
    apex::log::info!(
        target: "apex.workbench.lifecycle",
        total_frames = final_snapshot.total_frames(),
        live_fps = final_snapshot.live_fps(),
        avg_ms = final_snapshot.avg_ms(),
        p95_ms = final_snapshot.p95_ms(),
        budget_ms = final_snapshot.budget_ms(),
        history_bars = final_snapshot.history().len(),
        "Headless smoke verification completed successfully"
    );
    Ok(final_snapshot)
}

/// Parses process command-line arguments and runs either the headless smoke suite or desktop window.
///
/// # Errors
/// Returns an error if CLI argument parsing, headless verification, or desktop execution fails.
pub fn run_cli() -> anyhow::Result<()> {
    let config = match parse_args(std::env::args().skip(1)) {
        Ok(cfg) => cfg,
        Err(err) => {
            apex::log::error!(
                target: "apex.workbench.cli",
                error = %err,
                "Failed to parse CLI arguments"
            );
            return Err(err);
        }
    };

    if config.show_help() {
        apex::log::info!(target: "apex.workbench.cli", usage = usage_text(), "CLI usage");
        return Ok(());
    }

    apex::log::info!(
        target: "apex.workbench.cli",
        headless = config.headless(),
        backend = ?config.backend(),
        vsync = config.vsync(),
        mode = config.initial_mode().label(),
        target_hz = config.target_rate().hz(),
        "Launching Apex Workbench"
    );

    if config.headless() {
        let snapshot = run_headless_smoke(&config)?;
        apex::log::info!(
            target: "apex.workbench.cli",
            frames = snapshot.total_frames(),
            avg_ms = snapshot.avg_ms(),
            p95_ms = snapshot.p95_ms(),
            "Apex Workbench headless run exited cleanly"
        );
    } else {
        let stats = run_desktop(&config)?;
        apex::log::info!(
            target: "apex.workbench.cli",
            frames = stats.frames(),
            gpu_submissions = stats.gpu_submissions(),
            "Apex Workbench exited cleanly"
        );
    }

    Ok(())
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod coverage_tests;

#[cfg(test)]
mod tests {
    use apex::runtime::Backend;

    use super::{AppConfig, BenchmarkScenario, parse_args};
    use crate::telemetry::{SamplingMode, TargetRefreshRate};

    #[test]
    fn monitor_changes_update_the_vsync_cap_and_ignore_duplicate_notifications() {
        for (vsync, expected) in [(true, 60), (false, 180)] {
            let graph = super::Reactive::default();
            let state = super::WorkbenchState::new(
                &graph,
                SamplingMode::Continuous,
                TargetRefreshRate::Hz180,
                vsync,
            );
            let mut observer = super::WorkbenchObserver::new(state, vsync);
            let now = super::Instant::now();
            assert!(observer.update_monitor_hz(Some(165), now));
            assert_eq!(
                observer.snapshot().effective_target_hz(),
                if vsync { 165 } else { 180 }
            );
            assert!(observer.update_monitor_hz(Some(60), now));
            assert!(!observer.update_monitor_hz(Some(60), now));
            assert_eq!(observer.snapshot().monitor_hz(), Some(60));
            assert_eq!(observer.snapshot().effective_target_hz(), expected);
        }
    }

    #[test]
    fn parse_args_handles_defaults_and_all_supported_flags() -> anyhow::Result<()> {
        let defaults = parse_args(std::iter::empty::<&str>())?;
        assert_eq!(defaults, AppConfig::default());

        let parsed = parse_args([
            "--headless",
            "--software",
            "--no-vsync",
            "--idle",
            "--target-fps",
            "180",
        ])?;
        assert!(parsed.headless());
        assert_eq!(parsed.backend(), Backend::Software);
        assert!(!parsed.vsync());
        assert_eq!(parsed.initial_mode(), SamplingMode::OnDemandIdle);
        assert_eq!(parsed.target_rate(), TargetRefreshRate::Hz180);

        assert_eq!(
            parse_args(["--target-fps", "240"])?.target_rate(),
            TargetRefreshRate::Hz240
        );
        let help = parse_args(["--help"])?;
        assert!(help.show_help());
        Ok(())
    }

    #[test]
    fn table_benchmark_actually_scrolls_the_mounted_table() -> anyhow::Result<()> {
        let config = parse_args(["--benchmark-table", "--gpu"])?;
        assert_eq!(config.target_rate(), TargetRefreshRate::Hz60);
        assert!(parse_args(["--benchmark-table", "--benchmark"]).is_err());
        assert!(parse_args(["--headless", "--benchmark-table"]).is_err());
        let graph = super::Reactive::default();
        let state =
            super::WorkbenchState::new(&graph, config.initial_mode(), config.target_rate(), false);
        state.set_active_tab(super::WorkbenchTab::VirtualTable);
        let mut host = super::build_view_host(graph, state);
        let size = super::PhysicalSize::new(super::WINDOW_WIDTH, super::WINDOW_HEIGHT);
        host.sync(&mut super::Scene::default(), size, 1.0)?;
        let ui = host
            .ui_mut()
            .ok_or_else(|| anyhow::anyhow!("missing mounted view"))?;
        let table = ui
            .find_by_key("vtable-data")
            .ok_or_else(|| anyhow::anyhow!("missing table"))?;
        let body = ui
            .children(table)
            .and_then(|children| children.get(1))
            .copied()
            .ok_or_else(|| anyhow::anyhow!("missing table body"))?;
        let mut sample =
            super::DesktopBenchmark::new(BenchmarkScenario::Table, std::rc::Rc::default());
        sample.scroll_table(ui, super::Instant::now());
        assert!(sample.scrolled);
        assert_eq!(
            ui.scroll_position(body).map(|(offset, _)| offset),
            Some(26.0)
        );
        Ok(())
    }

    #[test]
    fn native_budget_rejects_unbatched_frames_and_slow_rendering() {
        let mut sample =
            super::DesktopBenchmark::new(BenchmarkScenario::Stress, std::rc::Rc::default());
        sample.frames = 2;
        sample.gpu_frames = 2;
        sample.frame_cadence.record(4.0);
        sample.sync.record(1.0);
        sample.render.record(1.0);
        sample.max_draws = 19;
        assert!(sample.budget_met(216.0, 240, Backend::Gpu));
        assert!(!sample.budget_met(215.0, 240, Backend::Gpu));
        sample.max_draws = 20;
        assert!(!sample.budget_met(216.0, 240, Backend::Gpu));
        sample.max_draws = 1;
        sample.frames += 1;
        sample.gpu_frames += 1;
        sample.render.record(5.0);
        assert!(!sample.budget_met(216.0, 240, Backend::Gpu));
    }

    #[test]
    fn parse_args_rejects_unknown_flags_and_invalid_fps() {
        assert!(parse_args(["--unknown"]).is_err());
        assert!(parse_args(["--target-fps"]).is_err());
        assert!(parse_args(["--target-fps", "75"]).is_err());
        assert!(parse_args(["--target-fps", "abc"]).is_err());
    }
}
