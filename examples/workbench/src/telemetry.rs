//! Real-time FPS sampler, frame-time percentile aggregator, mini bar-chart history ring buffer,
//! and dual-mode zero-self-loop frame schedule state machine.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use apex::inspector::FrameProfiler;
use apex::runtime::{Backend, FramePacer, FrameStats};

/// Number of recent frames retained for the bottom-bar mini bar-chart trend graph.
pub const HISTORY_CAPACITY: usize = 40;

/// Number of recent frame render durations retained by the underlying [`FrameProfiler`].
pub const PROFILER_CAPACITY: usize = 120;

/// Sliding time window used to compute live presentation FPS.
pub const FPS_WINDOW: Duration = Duration::from_secs(1);

/// Minimum HUD snapshot publication interval in continuous sampling mode (10 Hz).
pub const CONTINUOUS_HUD_INTERVAL: Duration = Duration::from_millis(100);

/// Debounce interval before publishing HUD metrics after user-driven frames in on-demand mode.
pub const ON_DEMAND_HUD_DEBOUNCE: Duration = Duration::from_millis(120);

/// Inactivity threshold after which on-demand mode transitions once to zero-idle (`0.0 FPS`).
pub const IDLE_DECAY_DELAY: Duration = Duration::from_secs(1);

/// Minimum visible normalized bar height so fast sub-millisecond frames remain legible.
const MIN_BAR_HEIGHT_RATIO: f32 = 0.08;

/// Guard band subtracted from the pacer interval so presentation-paced frame intervals stay
/// within the nominal refresh budget despite sub-millisecond OS timer and callback jitter.
const PRESENTATION_GUARD: Duration = Duration::from_micros(50);

/// Frame driving mode controlling whether the workbench ticks continuously or sleeps at zero-idle.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SamplingMode {
    /// Drives frames continuously via [`FramePacer`] at the active target refresh rate.
    #[default]
    Continuous,
    /// Renders strictly on user input/events and settles to true zero-idle (`0.0 FPS`) when quiet.
    OnDemandIdle,
}

impl SamplingMode {
    /// Human-readable Chinese label displayed in the header and bottom monitor bar.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Continuous => "持续刷新",
            Self::OnDemandIdle => "空闲零提交",
        }
    }

    /// Returns the opposite sampling mode.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Continuous => Self::OnDemandIdle,
            Self::OnDemandIdle => Self::Continuous,
        }
    }
}

/// Selectable target refresh-rate tiers aligned with Apex's 60–240 Hz pacer design.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TargetRefreshRate {
    /// Standard 60 Hz display target (16.67 ms budget).
    Hz60,
    /// High-refresh 120 Hz baseline target (8.33 ms budget).
    #[default]
    Hz120,
    /// High-refresh 144 Hz target (6.94 ms budget).
    Hz144,
    /// High-refresh 165 Hz target (6.06 ms budget).
    Hz165,
    /// Ultra-high-refresh 180 Hz target (5.56 ms budget).
    Hz180,
    /// 240 Hz target for high-refresh stress testing (4.17 ms budget).
    Hz240,
}

impl TargetRefreshRate {
    /// All supported refresh-rate tiers in ascending order.
    pub const ALL: [Self; 6] = [
        Self::Hz60,
        Self::Hz120,
        Self::Hz144,
        Self::Hz165,
        Self::Hz180,
        Self::Hz240,
    ];

    /// Target frames per second as an integer frequency.
    #[must_use]
    pub const fn hz(self) -> u32 {
        match self {
            Self::Hz60 => 60,
            Self::Hz120 => 120,
            Self::Hz144 => 144,
            Self::Hz165 => 165,
            Self::Hz180 => 180,
            Self::Hz240 => 240,
        }
    }

    /// Ideal per-frame time budget in milliseconds (`1000.0 / hz`).
    #[must_use]
    pub fn budget_ms(self) -> f64 {
        1000.0 / f64::from(self.hz())
    }

    /// Compact button label (`"60Hz"` .. `"240Hz"`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hz60 => "60Hz",
            Self::Hz120 => "120Hz",
            Self::Hz144 => "144Hz",
            Self::Hz165 => "165Hz",
            Self::Hz180 => "180Hz",
            Self::Hz240 => "240Hz",
        }
    }

    /// Parses an integer refresh-rate tier if supported.
    #[must_use]
    pub const fn from_hz(hz: u32) -> Option<Self> {
        match hz {
            60 => Some(Self::Hz60),
            120 => Some(Self::Hz120),
            144 => Some(Self::Hz144),
            165 => Some(Self::Hz165),
            180 => Some(Self::Hz180),
            240 => Some(Self::Hz240),
            _ => None,
        }
    }
}

/// Visual health tier derived from comparing frame render duration against the active frame budget.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum FrameBudgetHealth {
    /// Within target frame budget (`<= budget_ms`).
    #[default]
    Healthy,
    /// Moderately above budget (`budget_ms < render_ms <= budget_ms * 1.5`).
    Warning,
    /// Severely above budget (`> budget_ms * 1.5`).
    OverBudget,
}

impl FrameBudgetHealth {
    /// Classifies `render_ms` against `budget_ms`.
    #[must_use]
    pub fn classify(render_ms: f64, budget_ms: f64) -> Self {
        let safe_budget = if budget_ms.is_finite() && budget_ms > 0.0 {
            budget_ms
        } else {
            8.33
        };
        if !render_ms.is_finite() || render_ms <= safe_budget {
            Self::Healthy
        } else if render_ms <= safe_budget * 1.5 {
            Self::Warning
        } else {
            Self::OverBudget
        }
    }

    /// Human-readable status label displayed in the expanded telemetry header.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Healthy => "预算达标",
            Self::Warning => "接近上限",
            Self::OverBudget => "超出预算",
        }
    }
}

/// One bar entry in the bottom monitor strip's recent-frames trend chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistorySample {
    render_ms: f64,
    fps_estimate: f64,
    health: FrameBudgetHealth,
    height_ratio: f32,
}

impl HistorySample {
    /// Creates a normalized bar sample against `budget_ms` so the budget line sits at 50% height.
    #[must_use]
    pub fn new(render_ms: f64, fps_estimate: f64, budget_ms: f64) -> Self {
        let safe_render = if render_ms.is_finite() && render_ms >= 0.0 {
            render_ms
        } else {
            0.0
        };
        let safe_fps = if fps_estimate.is_finite() && fps_estimate >= 0.0 {
            fps_estimate
        } else {
            0.0
        };
        let safe_budget = if budget_ms.is_finite() && budget_ms > 0.0 {
            budget_ms
        } else {
            8.33
        };
        // 将柱图满量程设为 2 倍预算，使目标预算阈值恒定落在图表 50% 中线位置，便于目视识别毛刺。
        let ratio = (safe_render / (safe_budget * 2.0)).clamp(f64::from(MIN_BAR_HEIGHT_RATIO), 1.0);
        Self {
            render_ms: safe_render,
            fps_estimate: safe_fps,
            health: FrameBudgetHealth::classify(safe_render, safe_budget),
            height_ratio: ratio as f32,
        }
    }

    /// Single-frame render duration in milliseconds.
    #[must_use]
    pub const fn render_ms(self) -> f64 {
        self.render_ms
    }

    /// Estimated instantaneous FPS at the moment this frame presented.
    #[must_use]
    pub const fn fps_estimate(self) -> f64 {
        self.fps_estimate
    }

    /// Budget health classification controlling this bar's color.
    #[must_use]
    pub const fn health(self) -> FrameBudgetHealth {
        self.health
    }

    /// Normalized vertical bar height in `[0.08, 1.0]`.
    #[must_use]
    pub const fn height_ratio(self) -> f32 {
        self.height_ratio
    }
}

/// Immutable telemetry snapshot published to the reactive UI layer on a throttled cadence.
#[derive(Debug, Clone, PartialEq)]
pub struct TelemetrySnapshot {
    mode: SamplingMode,
    live_fps: f64,
    target_rate: TargetRefreshRate,
    effective_target_hz: u32,
    monitor_hz: Option<u32>,
    vsync_enabled: bool,
    avg_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    last_render_ms: f64,
    budget_ms: f64,
    budget_pass_rate: f64,
    over_budget_frames: u64,
    sample_count: usize,
    total_frames: u64,
    gpu_submissions: u64,
    last_gpu_draw_calls: Option<u32>,
    last_frame_stats: Option<FrameStats>,
    inspected_counts: Option<(usize, usize)>,
    backend_label: &'static str,
    is_idle: bool,
    health: FrameBudgetHealth,
    history: Vec<HistorySample>,
}

impl TelemetrySnapshot {
    /// Creates an initial empty snapshot for startup before the first frame presents.
    #[must_use]
    pub fn initial(
        mode: SamplingMode,
        target_rate: TargetRefreshRate,
        vsync_enabled: bool,
    ) -> Self {
        let effective_target_hz = target_rate.hz();
        Self {
            mode,
            live_fps: 0.0,
            target_rate,
            effective_target_hz,
            monitor_hz: None,
            vsync_enabled,
            avg_ms: 0.0,
            p50_ms: 0.0,
            p95_ms: 0.0,
            p99_ms: 0.0,
            max_ms: 0.0,
            last_render_ms: 0.0,
            budget_ms: 1000.0 / f64::from(effective_target_hz),
            budget_pass_rate: 100.0,
            over_budget_frames: 0,
            sample_count: 0,
            total_frames: 0,
            gpu_submissions: 0,
            last_gpu_draw_calls: None,
            last_frame_stats: None,
            inspected_counts: None,
            backend_label: "Pending",
            is_idle: mode == SamplingMode::OnDemandIdle,
            health: FrameBudgetHealth::Healthy,
            history: Vec::new(),
        }
    }

    /// Latest measured frame stages, independent of the rolling render latency.
    #[must_use]
    pub const fn last_frame_stats(&self) -> Option<FrameStats> {
        self.last_frame_stats
    }

    /// Most recently inspected numbers of mounted UI nodes and paint items.
    #[must_use]
    pub const fn inspected_counts(&self) -> Option<(usize, usize)> {
        self.inspected_counts
    }

    /// Active sampling mode.
    #[must_use]
    pub const fn mode(&self) -> SamplingMode {
        self.mode
    }

    /// Live presented frames per second (`0.0` when settled in zero-idle state).
    #[must_use]
    pub const fn live_fps(&self) -> f64 {
        self.live_fps
    }

    /// User-selected target refresh-rate tier.
    #[must_use]
    pub const fn target_rate(&self) -> TargetRefreshRate {
        self.target_rate
    }

    /// Effective target refresh rate after applying optional VSync monitor capping.
    #[must_use]
    pub const fn effective_target_hz(&self) -> u32 {
        self.effective_target_hz
    }

    /// OS-reported monitor refresh rate in Hertz, if available.
    #[must_use]
    pub const fn monitor_hz(&self) -> Option<u32> {
        self.monitor_hz
    }

    /// Whether vertical sync capping is enabled.
    #[must_use]
    pub const fn vsync_enabled(&self) -> bool {
        self.vsync_enabled
    }

    /// Arithmetic mean frame render duration in milliseconds.
    #[must_use]
    pub const fn avg_ms(&self) -> f64 {
        self.avg_ms
    }

    /// 50th percentile (median) frame render duration in milliseconds.
    #[must_use]
    pub const fn p50_ms(&self) -> f64 {
        self.p50_ms
    }

    /// 95th percentile frame render duration in milliseconds.
    #[must_use]
    pub const fn p95_ms(&self) -> f64 {
        self.p95_ms
    }

    /// 99th percentile frame render duration in milliseconds.
    #[must_use]
    pub const fn p99_ms(&self) -> f64 {
        self.p99_ms
    }

    /// Maximum sampled frame render duration in milliseconds.
    #[must_use]
    pub const fn max_ms(&self) -> f64 {
        self.max_ms
    }

    /// Most recent single-frame render duration in milliseconds.
    #[must_use]
    pub const fn last_render_ms(&self) -> f64 {
        self.last_render_ms
    }

    /// Active frame time budget in milliseconds (`1000.0 / effective_target_hz`).
    #[must_use]
    pub const fn budget_ms(&self) -> f64 {
        self.budget_ms
    }

    /// Percentage of sampled frames meeting `budget_ms` (`0.0..=100.0`).
    #[must_use]
    pub const fn budget_pass_rate(&self) -> f64 {
        self.budget_pass_rate
    }

    /// Cumulative sampled frames exceeding `budget_ms` since last reset or rate change.
    #[must_use]
    pub const fn over_budget_frames(&self) -> u64 {
        self.over_budget_frames
    }

    /// Number of frame samples currently in the rolling profiler window.
    #[must_use]
    pub const fn sample_count(&self) -> usize {
        self.sample_count
    }

    /// Cumulative presented frames since window creation.
    #[must_use]
    pub const fn total_frames(&self) -> u64 {
        self.total_frames
    }

    /// Cumulative GPU command submissions since window creation.
    #[must_use]
    pub const fn gpu_submissions(&self) -> u64 {
        self.gpu_submissions
    }

    /// Draw call count reported by the latest GPU frame, or `None` on software rendering.
    #[must_use]
    pub const fn last_gpu_draw_calls(&self) -> Option<u32> {
        self.last_gpu_draw_calls
    }

    /// Active presenter backend label (`"GPU"`, `"Software"`, or `"Pending"`).
    #[must_use]
    pub const fn backend_label(&self) -> &'static str {
        self.backend_label
    }

    /// Whether the app has settled into zero-idle standby with zero frame submissions.
    #[must_use]
    pub const fn is_idle(&self) -> bool {
        self.is_idle
    }

    /// Overall frame budget health classification based on P95 (or latest) render time.
    #[must_use]
    pub const fn health(&self) -> FrameBudgetHealth {
        self.health
    }

    /// Up to [`HISTORY_CAPACITY`] most recent frame bar samples, oldest to newest.
    #[must_use]
    pub fn history(&self) -> &[HistorySample] {
        &self.history
    }
}

/// Computes effective target frequency applying monitor VSync capping when active.
#[must_use]
pub const fn compute_effective_hz(
    target_rate: TargetRefreshRate,
    vsync_enabled: bool,
    monitor_hz: Option<u32>,
) -> u32 {
    let target = target_rate.hz();
    if vsync_enabled
        && let Some(hz) = monitor_hz
        && hz > 0
        && hz < target
    {
        return hz;
    }
    target
}

/// Pure in-memory FPS & frame-time collector run on the UI thread without triggering UI rebuilds.
#[derive(Debug, Clone)]
pub struct FpsTracker {
    mode: SamplingMode,
    target_rate: TargetRefreshRate,
    vsync_enabled: bool,
    monitor_hz: Option<u32>,
    effective_target_hz: u32,
    profiler: FrameProfiler,
    timestamps: VecDeque<Instant>,
    history: VecDeque<HistorySample>,
    recorded_since_reset: u64,
    last_render_ms: f64,
    live_fps: f64,
    total_frames: u64,
    gpu_submissions: u64,
    last_gpu_draw_calls: Option<u32>,
    last_frame_stats: Option<FrameStats>,
    inspected_counts: Option<(usize, usize)>,
    backend_label: &'static str,
    is_idle: bool,
}

impl FpsTracker {
    /// Creates a new tracker configured for `mode`, `target_rate`, and `vsync_enabled`.
    #[must_use]
    pub fn new(mode: SamplingMode, target_rate: TargetRefreshRate, vsync_enabled: bool) -> Self {
        let effective_target_hz = compute_effective_hz(target_rate, vsync_enabled, None);
        let budget_ms = 1000.0 / f64::from(effective_target_hz);
        Self {
            mode,
            target_rate,
            vsync_enabled,
            monitor_hz: None,
            effective_target_hz,
            profiler: FrameProfiler::new(PROFILER_CAPACITY, budget_ms),
            timestamps: VecDeque::with_capacity(256),
            history: VecDeque::with_capacity(HISTORY_CAPACITY),
            recorded_since_reset: 0,
            last_render_ms: 0.0,
            live_fps: 0.0,
            total_frames: 0,
            gpu_submissions: 0,
            last_gpu_draw_calls: None,
            last_frame_stats: None,
            inspected_counts: None,
            backend_label: "Pending",
            is_idle: mode == SamplingMode::OnDemandIdle,
        }
    }

    /// Updates OS-reported monitor refresh rate and recalculates effective budget if capped by VSync.
    pub fn set_monitor_hz(&mut self, monitor_hz: Option<u32>) {
        self.monitor_hz = monitor_hz.filter(|&hz| hz > 0);
        self.recompute_budget(false);
    }

    /// Switches sampling mode (`Continuous` vs `OnDemandIdle`).
    pub fn set_mode(&mut self, mode: SamplingMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        if mode == SamplingMode::Continuous {
            self.is_idle = false;
        }
        apex::log::info!(
            target: "apex.workbench.telemetry",
            mode = mode.label(),
            effective_hz = self.effective_target_hz,
            "Telemetry sampling mode switched"
        );
    }

    /// Updates user-selected refresh-rate tier and resets budget-specific history cleanly.
    pub fn set_target_rate(&mut self, target_rate: TargetRefreshRate) {
        if self.target_rate == target_rate {
            return;
        }
        self.target_rate = target_rate;
        self.recompute_budget(true);
        apex::log::info!(
            target: "apex.workbench.telemetry",
            target_hz = target_rate.hz(),
            effective_hz = self.effective_target_hz,
            budget_ms = self.budget_ms(),
            "Telemetry target refresh rate updated"
        );
    }

    /// Resets rolling samples, over-budget counters, and bar-chart history while preserving hardware info.
    pub fn reset(&mut self) {
        let budget_ms = self.budget_ms();
        self.profiler = FrameProfiler::new(PROFILER_CAPACITY, budget_ms);
        self.timestamps.clear();
        self.history.clear();
        self.recorded_since_reset = 0;
        self.last_render_ms = 0.0;
        self.last_frame_stats = None;
        self.inspected_counts = None;
        self.live_fps = 0.0;
        apex::log::info!(
            target: "apex.workbench.telemetry",
            effective_hz = self.effective_target_hz,
            "Telemetry statistics reset"
        );
    }

    /// Records presentation counters directly from [`FrameStats`] at monotonic timestamp `now`.
    pub fn record_stats(&mut self, backend: Backend, stats: FrameStats, now: Instant) {
        self.last_frame_stats = Some(stats);
        let render_ms = stats.last_render_time().as_secs_f64() * 1000.0;
        #[cfg(feature = "gpu")]
        let gpu_draw_calls = stats.last_gpu_frame().map(|frame| *frame.draw_calls());
        #[cfg(not(feature = "gpu"))]
        let gpu_draw_calls: Option<u32> = None;
        self.record_frame(
            backend,
            render_ms,
            stats.frames(),
            stats.gpu_submissions(),
            gpu_draw_calls,
            now,
        );
    }

    pub(crate) fn record_inspected_counts(&mut self, nodes: usize, paint_items: usize) {
        self.inspected_counts = Some((nodes, paint_items));
    }

    /// Records one presented frame sample with explicit timing inputs (deterministically unit-testable).
    pub fn record_frame(
        &mut self,
        backend: Backend,
        render_ms: f64,
        total_frames: u64,
        gpu_submissions: u64,
        gpu_draw_calls: Option<u32>,
        now: Instant,
    ) {
        self.backend_label = match backend {
            Backend::Gpu => "GPU",
            Backend::Software => "Software",
            Backend::Auto | Backend::GpuPreferred | Backend::Policy { .. } => {
                if gpu_submissions > 0 {
                    "GPU"
                } else {
                    "Software"
                }
            }
        };
        self.total_frames = total_frames;
        self.gpu_submissions = gpu_submissions;
        self.last_gpu_draw_calls = gpu_draw_calls;
        self.is_idle = false;

        // 严格过滤非有限或负渲染时长，防止异常时钟/平台数据污染百分位与图表。
        if !render_ms.is_finite() || render_ms < 0.0 {
            apex::log::warn!(
                target: "apex.workbench.telemetry",
                render_ms = render_ms,
                "Ignored non-finite or negative frame duration sample"
            );
            return;
        }

        // 维护最近 1.0 秒内的单调呈现时间戳队列。
        if let Some(&last_ts) = self.timestamps.back()
            && now < last_ts
        {
            // 防御极端非单调输入：重置滑窗以保持时间单调递增不变式。
            self.timestamps.clear();
        }
        self.timestamps.push_back(now);
        while let Some(&oldest) = self.timestamps.front() {
            if now.saturating_duration_since(oldest) > FPS_WINDOW {
                self.timestamps.pop_front();
            } else {
                break;
            }
        }

        self.live_fps = self.compute_window_fps();
        self.last_render_ms = render_ms;
        self.profiler.record(render_ms);
        self.recorded_since_reset = self.recorded_since_reset.saturating_add(1);

        let sample = HistorySample::new(render_ms, self.live_fps, self.budget_ms());
        if self.history.len() == HISTORY_CAPACITY {
            self.history.pop_front();
        }
        self.history.push_back(sample);
    }

    /// Marks the window settled in zero-idle state (`0.0 FPS`) without deleting historical frame-time stats.
    pub fn mark_idle(&mut self) {
        self.is_idle = true;
        self.live_fps = 0.0;
        self.timestamps.clear();
    }

    pub(crate) const fn is_idle(&self) -> bool {
        self.is_idle
    }

    /// Effective target refresh rate in Hertz.
    #[must_use]
    pub const fn effective_target_hz(&self) -> u32 {
        self.effective_target_hz
    }

    /// Active frame budget in milliseconds.
    #[must_use]
    pub const fn budget_ms(&self) -> f64 {
        self.profiler.budget_ms()
    }

    /// Most recent single-frame render duration in milliseconds.
    #[must_use]
    pub const fn last_render_ms(&self) -> f64 {
        self.last_render_ms
    }

    /// Produces an immutable [`TelemetrySnapshot`] ready to publish into the reactive UI graph.
    #[must_use]
    pub fn snapshot(&self) -> TelemetrySnapshot {
        let budget_ms = self.budget_ms();
        let over_budget = self.profiler.over_budget_count();
        let pass_rate = if self.recorded_since_reset == 0 {
            100.0
        } else {
            let passed = self.recorded_since_reset.saturating_sub(over_budget);
            (passed as f64 / self.recorded_since_reset as f64) * 100.0
        };
        let p95 = self.profiler.p95_ms();
        let health_probe = if self.profiler.sample_count() > 0 {
            p95
        } else {
            self.last_render_ms
        };
        TelemetrySnapshot {
            mode: self.mode,
            live_fps: if self.is_idle { 0.0 } else { self.live_fps },
            target_rate: self.target_rate,
            effective_target_hz: self.effective_target_hz,
            monitor_hz: self.monitor_hz,
            vsync_enabled: self.vsync_enabled,
            avg_ms: self.profiler.mean_ms(),
            p50_ms: self.profiler.p50_ms(),
            p95_ms: p95,
            p99_ms: self.profiler.p99_ms(),
            max_ms: self.profiler.max_ms(),
            last_render_ms: self.last_render_ms,
            budget_ms,
            budget_pass_rate: pass_rate,
            over_budget_frames: over_budget,
            sample_count: self.profiler.sample_count(),
            total_frames: self.total_frames,
            gpu_submissions: self.gpu_submissions,
            last_gpu_draw_calls: self.last_gpu_draw_calls,
            last_frame_stats: self.last_frame_stats,
            inspected_counts: self.inspected_counts,
            backend_label: self.backend_label,
            is_idle: self.is_idle,
            health: FrameBudgetHealth::classify(health_probe, budget_ms),
            history: self.history.iter().copied().collect(),
        }
    }

    fn recompute_budget(&mut self, clear_samples: bool) {
        let next_hz = compute_effective_hz(self.target_rate, self.vsync_enabled, self.monitor_hz);
        let changed = next_hz != self.effective_target_hz;
        self.effective_target_hz = next_hz;
        if changed || clear_samples {
            let budget_ms = 1000.0 / f64::from(next_hz);
            self.profiler = FrameProfiler::new(PROFILER_CAPACITY, budget_ms);
            self.recorded_since_reset = 0;
            self.history.clear();
        }
    }

    fn compute_window_fps(&self) -> f64 {
        let count = self.timestamps.len();
        if count < 2 {
            return if count == 1 && self.mode == SamplingMode::Continuous {
                f64::from(self.effective_target_hz)
            } else {
                0.0
            };
        }
        let (Some(&first), Some(&last)) = (self.timestamps.front(), self.timestamps.back()) else {
            return 0.0;
        };
        let span = last.saturating_duration_since(first);
        if span >= Duration::from_millis(50) {
            // 使用窗口内帧间隔数 (count - 1) 除以首尾时间跨度，避免窗口边界采样抖动。
            ((count - 1) as f64 / span.as_secs_f64()).min(1000.0)
        } else if let Some(&prev) = self.timestamps.get(count - 2) {
            let dt = last.saturating_duration_since(prev).as_secs_f64();
            if dt > 0.0 {
                (1.0 / dt).min(1000.0)
            } else {
                f64::from(self.effective_target_hz)
            }
        } else {
            0.0
        }
    }
}

/// Action the observer should perform during a scheduled `on_frame` tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleAction {
    /// No HUD update needed on this frame.
    None,
    /// Publish the latest telemetry snapshot to the UI signal before layout/paint.
    PublishHud,
    /// Transition the HUD once to zero-idle (`0.0 FPS`) and stop scheduling further frames.
    EnterIdle,
}

/// Deterministic dual-mode scheduler guaranteeing zero self-sustaining HUD redraw loops.
#[derive(Debug, Clone)]
pub struct FrameScheduleState {
    mode: SamplingMode,
    pacer: FramePacer,
    continuous_deadline: Option<Instant>,
    last_hud_publish: Option<Instant>,
    hud_dirty: bool,
    settling_hud: bool,
    pending_hud_deadline: Option<Instant>,
    idle_decay_deadline: Option<Instant>,
}

impl FrameScheduleState {
    /// Initializes scheduling state for `mode`, `target_rate`, and `vsync`.
    #[must_use]
    pub fn new(mode: SamplingMode, target_rate: TargetRefreshRate, vsync: bool) -> Self {
        Self {
            mode,
            pacer: FramePacer::new(target_rate.hz())
                .with_vsync_cap(vsync, None)
                .with_guard(PRESENTATION_GUARD),
            continuous_deadline: None,
            last_hud_publish: None,
            hud_dirty: false,
            settling_hud: false,
            pending_hud_deadline: None,
            idle_decay_deadline: None,
        }
    }

    /// Reconfigures pacer and scheduling state after mode, target rate, or monitor changes.
    pub fn reconfigure(
        &mut self,
        mode: SamplingMode,
        target_rate: TargetRefreshRate,
        vsync: bool,
        monitor_hz: Option<u32>,
        now: Instant,
    ) {
        self.mode = mode;
        self.pacer = FramePacer::new(target_rate.hz())
            .with_vsync_cap(vsync, monitor_hz)
            .with_guard(PRESENTATION_GUARD);
        self.continuous_deadline = None;
        self.settling_hud = false;
        match mode {
            SamplingMode::Continuous => {
                self.hud_dirty = false;
                self.pending_hud_deadline = None;
                self.idle_decay_deadline = None;
            }
            SamplingMode::OnDemandIdle => {
                // 刚切入按需模式时安排一次短暂防抖与 1s 零空闲衰减，确认静止后完全零提交。
                self.hud_dirty = true;
                self.pending_hud_deadline = Some(now + ON_DEMAND_HUD_DEBOUNCE);
                self.idle_decay_deadline = Some(now + IDLE_DECAY_DELAY);
            }
        }
    }

    /// Records that a frame has presented at `now`, separating business frames from HUD settle frames.
    pub fn on_presented(&mut self, now: Instant, was_hud_settle: bool) {
        if self.mode != SamplingMode::OnDemandIdle {
            return;
        }
        // 纯 HUD 同步帧与空闲衰减帧绝不再次标记 hud_dirty，彻底杜绝自激循环。
        if was_hud_settle {
            return;
        }
        self.hud_dirty = true;
        if self.pending_hud_deadline.is_none() {
            self.pending_hud_deadline = Some(now + ON_DEMAND_HUD_DEBOUNCE);
        }
        self.idle_decay_deadline = Some(now + IDLE_DECAY_DELAY);
    }

    /// Evaluates what work should run on a scheduled `AppEvent::Frame(now)`.
    ///
    /// Returns `(action, should_advance_animation)`.
    pub fn on_frame(&mut self, now: Instant, force_hud_publish: bool) -> (ScheduleAction, bool) {
        match self.mode {
            SamplingMode::Continuous => {
                if let Some(due) = self.continuous_deadline.filter(|&at| at <= now) {
                    self.continuous_deadline = Some(self.pacer.schedule(Some(due), now));
                }
                self.settling_hud = false;
                let hud_due = force_hud_publish
                    || self.last_hud_publish.is_none_or(|prev| {
                        now.saturating_duration_since(prev) >= CONTINUOUS_HUD_INTERVAL
                    });
                let action = if hud_due {
                    self.last_hud_publish = Some(now);
                    ScheduleAction::PublishHud
                } else {
                    ScheduleAction::None
                };
                (action, true)
            }
            SamplingMode::OnDemandIdle => {
                if force_hud_publish
                    || (self.hud_dirty && self.pending_hud_deadline.is_some_and(|due| now >= due))
                {
                    self.hud_dirty = false;
                    self.pending_hud_deadline = None;
                    self.last_hud_publish = Some(now);
                    self.settling_hud = true;
                    return (ScheduleAction::PublishHud, false);
                }
                if self.idle_decay_deadline.is_some_and(|due| now >= due) {
                    self.idle_decay_deadline = None;
                    self.pending_hud_deadline = None;
                    self.hud_dirty = false;
                    self.last_hud_publish = Some(now);
                    self.settling_hud = true;
                    return (ScheduleAction::EnterIdle, false);
                }
                (ScheduleAction::None, false)
            }
        }
    }

    /// Computes the next monotonic deadline the runtime should schedule, or `None` for zero-idle wait.
    #[must_use]
    pub fn next_deadline(&mut self, now: Instant) -> Option<Instant> {
        match self.mode {
            SamplingMode::Continuous => {
                // A presentation may be early or late; only a due callback consumes the slot.
                Some(
                    *self
                        .continuous_deadline
                        .get_or_insert_with(|| self.pacer.schedule(None, now)),
                )
            }
            SamplingMode::OnDemandIdle => {
                if let Some(hud_at) = self.pending_hud_deadline {
                    Some(hud_at)
                } else {
                    self.idle_decay_deadline
                }
            }
        }
    }

    /// Returns whether the currently rendering frame is a pure HUD settle or idle-decay frame.
    #[must_use]
    pub const fn is_settling_hud(&self) -> bool {
        self.settling_hud
    }

    /// Clears the HUD settle marker after `on_presented` observes it.
    pub fn clear_settling_hud(&mut self) {
        self.settling_hud = false;
    }

    /// Active pacer target FPS.
    #[must_use]
    pub const fn pacer_target_fps(&self) -> u32 {
        self.pacer.target_fps()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use apex::runtime::Backend;

    use super::{
        CONTINUOUS_HUD_INTERVAL, FpsTracker, FrameBudgetHealth, FrameScheduleState,
        HISTORY_CAPACITY, IDLE_DECAY_DELAY, ON_DEMAND_HUD_DEBOUNCE, SamplingMode, ScheduleAction,
        TargetRefreshRate,
    };

    #[test]
    fn fps_tracker_steady_120hz_computes_accurate_fps_and_percentiles() {
        let mut tracker =
            FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, false);
        let base = Instant::now();
        let step = Duration::from_nanos(8_333_333);

        for i in 0..=120_u64 {
            let now = base + step.saturating_mul(i as u32);
            tracker.record_frame(Backend::Gpu, 1.5, i + 1, i + 1, Some(18), now);
        }

        let snap = tracker.snapshot();
        assert!(
            (118.0..=122.0).contains(&snap.live_fps()),
            "expected ~120 FPS, got {}",
            snap.live_fps()
        );
        assert!((snap.avg_ms() - 1.5).abs() < 0.01);
        assert!((snap.p95_ms() - 1.5).abs() < 0.01);
        assert!((snap.budget_pass_rate() - 100.0).abs() < 0.01);
        assert_eq!(snap.over_budget_frames(), 0);
        assert_eq!(snap.history().len(), HISTORY_CAPACITY);
        assert_eq!(snap.health(), FrameBudgetHealth::Healthy);
        assert_eq!(snap.backend_label(), "GPU");
        assert_eq!(snap.last_gpu_draw_calls(), Some(18));
    }

    #[test]
    fn fps_tracker_classifies_budget_health_and_over_budget_counts() {
        let budget = TargetRefreshRate::Hz120.budget_ms();
        assert_eq!(
            FrameBudgetHealth::classify(budget * 0.5, budget),
            FrameBudgetHealth::Healthy
        );
        assert_eq!(
            FrameBudgetHealth::classify(budget * 1.25, budget),
            FrameBudgetHealth::Warning
        );
        assert_eq!(
            FrameBudgetHealth::classify(budget * 2.0, budget),
            FrameBudgetHealth::OverBudget
        );

        let mut tracker =
            FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, false);
        let base = Instant::now();
        tracker.record_frame(Backend::Software, 4.0, 1, 0, None, base);
        tracker.record_frame(
            Backend::Software,
            10.0,
            2,
            0,
            None,
            base + Duration::from_millis(10),
        );
        tracker.record_frame(
            Backend::Software,
            15.0,
            3,
            0,
            None,
            base + Duration::from_millis(20),
        );
        tracker.record_frame(
            Backend::Software,
            5.0,
            4,
            0,
            None,
            base + Duration::from_millis(30),
        );

        let snap = tracker.snapshot();
        assert_eq!(snap.over_budget_frames(), 2);
        assert!((snap.budget_pass_rate() - 50.0).abs() < 0.01);
        assert_eq!(snap.health(), FrameBudgetHealth::OverBudget);
        assert_eq!(snap.backend_label(), "Software");
    }

    #[test]
    fn fps_tracker_vsync_caps_effective_target_to_monitor_hz() {
        let mut capped = FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz180, true);
        capped.set_monitor_hz(Some(60));
        assert_eq!(capped.effective_target_hz(), 60);
        assert!((capped.budget_ms() - (1000.0 / 60.0)).abs() < 0.01);

        let mut uncapped =
            FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz180, false);
        uncapped.set_monitor_hz(Some(60));
        assert_eq!(uncapped.effective_target_hz(), 180);
        assert!((uncapped.budget_ms() - (1000.0 / 180.0)).abs() < 0.01);
    }

    #[test]
    fn fps_tracker_ignores_invalid_durations_and_supports_reset() {
        let mut tracker =
            FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, false);
        tracker.set_monitor_hz(Some(144));
        let base = Instant::now();
        tracker.record_frame(Backend::Gpu, f64::NAN, 1, 1, Some(4), base);
        tracker.record_frame(
            Backend::Gpu,
            -2.0,
            2,
            2,
            Some(4),
            base + Duration::from_millis(8),
        );
        assert_eq!(tracker.snapshot().sample_count(), 0);

        tracker.record_frame(
            Backend::Gpu,
            2.5,
            3,
            3,
            Some(4),
            base + Duration::from_millis(16),
        );
        assert_eq!(tracker.snapshot().sample_count(), 1);

        tracker.reset();
        let after_reset = tracker.snapshot();
        assert_eq!(after_reset.sample_count(), 0);
        assert!(after_reset.history().is_empty());
        assert_eq!(after_reset.over_budget_frames(), 0);
        assert_eq!(after_reset.monitor_hz(), Some(144));
    }

    #[test]
    fn schedule_state_on_demand_debounces_hud_and_decays_to_true_zero_idle() {
        let mut sched =
            FrameScheduleState::new(SamplingMode::OnDemandIdle, TargetRefreshRate::Hz120, true);
        let t0 = Instant::now();

        // 业务交互帧呈现后，预约 120ms 防抖 HUD 帧。
        sched.on_presented(t0, false);
        let hud_due = sched.next_deadline(t0);
        assert_eq!(hud_due, Some(t0 + ON_DEMAND_HUD_DEBOUNCE));

        // 120ms 到达：触发一次 PublishHud，并标记 settling_hud = true。
        let t_hud = t0 + ON_DEMAND_HUD_DEBOUNCE;
        let (action, advance_anim) = sched.on_frame(t_hud, false);
        assert_eq!(action, ScheduleAction::PublishHud);
        assert!(!advance_anim);
        assert!(sched.is_settling_hud());

        // HUD 同步帧呈现完成后不重新触发 HUD，仅保留一次性 1s 空闲衰减截止时间。
        sched.on_presented(t_hud, true);
        sched.clear_settling_hud();
        assert_eq!(sched.next_deadline(t_hud), Some(t0 + IDLE_DECAY_DELAY));

        // 1s 空闲衰减触发：进入零空闲态并标记 settling_hud = true。
        let t_idle = t0 + IDLE_DECAY_DELAY;
        let (idle_action, advance_anim) = sched.on_frame(t_idle, false);
        assert_eq!(idle_action, ScheduleAction::EnterIdle);
        assert!(!advance_anim);
        assert!(sched.is_settling_hud());

        // 零空闲帧呈现后彻底停止预约后续帧（真正零提交、无自激循环）。
        sched.on_presented(t_idle, true);
        sched.clear_settling_hud();
        assert_eq!(sched.next_deadline(t_idle), None);
    }

    #[test]
    fn continuous_deadline_is_consumed_by_a_due_frame_not_by_a_query_or_present() {
        let mut sched =
            FrameScheduleState::new(SamplingMode::Continuous, TargetRefreshRate::Hz165, true);
        let t0 = Instant::now();
        let interval = sched.pacer.interval();
        let first = t0 + interval;
        assert_eq!(sched.next_deadline(t0), Some(first));

        // An unrelated reactive frame presents early; keep the observer's pending slot.
        let early = t0 + interval / 2;
        sched.on_frame(early, false);
        sched.on_presented(early, false);
        assert_eq!(sched.next_deadline(early), Some(first));

        sched.on_frame(first, false);
        let second = first + interval;
        let late = second + interval + interval / 2;
        // The preceding draw ran long. Presenting it must not silently drop the due slot.
        sched.on_presented(late, false);
        assert_eq!(sched.next_deadline(late), Some(second));

        sched.on_frame(late, false);
        // Consume one late frame, not a burst of all the missed slots.
        assert_eq!(sched.next_deadline(late), Some(second + 2 * interval));
    }

    #[test]
    fn schedule_state_continuous_mode_paces_frames_and_throttles_hud_at_100ms() {
        let mut sched =
            FrameScheduleState::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, false);
        let t0 = Instant::now();

        let (first_action, advance_anim) = sched.on_frame(t0, false);
        assert_eq!(first_action, ScheduleAction::PublishHud);
        assert!(advance_anim);
        assert!(sched.next_deadline(t0).is_some());

        // 50ms 内不重复发布 HUD 快照，减少高频 UI 抖动。
        let (mid_action, advance_anim) = sched.on_frame(t0 + Duration::from_millis(50), false);
        assert_eq!(mid_action, ScheduleAction::None);
        assert!(advance_anim);

        // 达到 100ms 节流窗口后发布下一次快照。
        let (next_action, advance_anim) = sched.on_frame(t0 + CONTINUOUS_HUD_INTERVAL, false);
        assert_eq!(next_action, ScheduleAction::PublishHud);
        assert!(advance_anim);
    }
}
