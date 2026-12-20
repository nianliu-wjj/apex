//! UI-thread samples scoped to one opt-in native presentation callback.

use std::cell::Cell;
use std::time::{Duration, Instant};

use crate::runtime::FrameStats;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SoftwarePrepareTiming {
    resize: Duration,
    acquire: Duration,
    damage: Duration,
    raster: Duration,
}

impl SoftwarePrepareTiming {
    pub(crate) fn measured(
        started: Instant,
        resized: Instant,
        acquired: Instant,
        raster_started: Instant,
        prepared: Instant,
    ) -> Option<Self> {
        Some(Self {
            resize: resized.checked_duration_since(started)?,
            acquire: acquired.checked_duration_since(resized)?,
            damage: raster_started.checked_duration_since(acquired)?,
            raster: prepared.checked_duration_since(raster_started)?,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ScheduledRedrawSample {
    pub(crate) deadline: Instant,
    pub(crate) requested: Instant,
    pub(crate) wait_started: Option<Instant>,
    pub(crate) wake: Option<Instant>,
}

/// Additional measurements from the current opt-in native presentation callback.
/// These are UI-thread elapsed observations, excluding physical display timestamps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BenchmarkFrameSample {
    software: Option<SoftwarePrepareTiming>,
    deadline_to_request: Option<Duration>,
    request_to_redraw: Option<Duration>,
    wake_to_request: Option<Duration>,
    wait_to_deadline: Option<Duration>,
    wait_to_wake: Option<Duration>,
}

impl BenchmarkFrameSample {
    pub(crate) fn new(
        software: Option<SoftwarePrepareTiming>,
        scheduled: Option<ScheduledRedrawSample>,
        redraw: Instant,
    ) -> Self {
        let deadline_to_request =
            scheduled.and_then(|sample| sample.requested.checked_duration_since(sample.deadline));
        let request_to_redraw =
            scheduled.and_then(|sample| redraw.checked_duration_since(sample.requested));
        let wake_to_request = scheduled.and_then(|sample| {
            sample
                .wake
                .and_then(|wake| sample.requested.checked_duration_since(wake))
        });
        let wait = scheduled.and_then(|sample| {
            let started = sample.wait_started?;
            Some((
                sample.deadline.checked_duration_since(started)?,
                sample.wake?.checked_duration_since(started)?,
            ))
        });
        Self {
            software,
            deadline_to_request,
            request_to_redraw,
            wake_to_request,
            wait_to_deadline: wait.map(|value| value.0),
            wait_to_wake: wait.map(|value| value.1),
        }
    }

    /// Software resize/pixel validation, buffer acquisition, damage resolution, and raster time.
    /// Returns `None` for GPU draws or unavailable measurements.
    #[must_use]
    pub fn software_prepare_parts(self) -> Option<[Duration; 4]> {
        self.software
            .map(|value| [value.resize, value.acquire, value.damage, value.raster])
    }

    /// Time from a single-window timer deadline to its observed native redraw request.
    /// Immediate input, worker wake requests, and multi-window timer requests remain absent.
    #[must_use]
    pub const fn deadline_to_request(self) -> Option<Duration> {
        self.deadline_to_request
    }

    /// Time from that observed native request to UI-thread redraw entry.
    #[must_use]
    pub const fn request_to_redraw(self) -> Option<Duration> {
        self.request_to_redraw
    }

    /// Time from the current winit wait-wake observation to that native request.
    /// A poll/initial turn supplies no wait-wake measurement.
    #[must_use]
    pub const fn wake_to_request(self) -> Option<Duration> {
        self.wake_to_request
    }

    /// Time from winit's supplied wait start to the due single-window deadline.
    /// An already overdue deadline before that wait start remains unavailable.
    #[must_use]
    pub const fn wait_to_deadline(self) -> Option<Duration> {
        self.wait_to_deadline
    }

    /// Time from that wait start to UI-thread `new_events` entry.
    /// This excludes physical display timing and may include event-loop dispatch overhead.
    #[must_use]
    pub const fn wait_to_wake(self) -> Option<Duration> {
        self.wait_to_wake
    }
}

/// 比较两帧的 GPU 统计。未编译 GPU 后端时两者都没有 GPU 帧，恒为相等。
#[cfg(feature = "gpu")]
fn same_gpu_frame(a: FrameStats, b: FrameStats) -> bool {
    a.last_gpu_frame() == b.last_gpu_frame()
}

#[cfg(not(feature = "gpu"))]
const fn same_gpu_frame(_a: FrameStats, _b: FrameStats) -> bool {
    true
}

thread_local! {
    static CURRENT: Cell<Option<(FrameStats, BenchmarkFrameSample)>> = const { Cell::new(None) };
}

/// Reads the opt-in sample while handling its native `Presented` callback on the UI thread.
/// Matches the native draw counters and timings; view synchronization may be attached afterward.
/// Returns `None` outside that callback, on another thread, or for another successful draw.
#[must_use]
pub fn benchmark_frame_sample(stats: FrameStats) -> Option<BenchmarkFrameSample> {
    CURRENT.with(|current| {
        current.get().and_then(|(recorded, sample)| {
            (recorded.frames() == stats.frames()
                && recorded.gpu_submissions() == stats.gpu_submissions()
                && same_gpu_frame(recorded, stats)
                && recorded.last_frame_time() == stats.last_frame_time()
                && recorded.last_render_time() == stats.last_render_time()
                && recorded.paint_list() == stats.paint_list()
                && recorded.prepare() == stats.prepare()
                && recorded.present() == stats.present())
            .then_some(sample)
        })
    })
}

pub(crate) struct FrameSampleScope(Option<(FrameStats, BenchmarkFrameSample)>);

impl FrameSampleScope {
    pub(crate) fn new(stats: FrameStats, sample: BenchmarkFrameSample) -> Self {
        Self(CURRENT.with(|current| current.replace(Some((stats, sample)))))
    }
}

impl Drop for FrameSampleScope {
    fn drop(&mut self) {
        CURRENT.with(|current| current.set(self.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::ViewSyncTiming;

    fn fixture() -> (FrameStats, BenchmarkFrameSample) {
        let start = Instant::now();
        let ms = Duration::from_millis;
        let software = SoftwarePrepareTiming::measured(
            start,
            start + ms(1),
            start + ms(3),
            start + ms(6),
            start + ms(10),
        );
        let sample = BenchmarkFrameSample::new(
            software,
            Some(ScheduledRedrawSample {
                deadline: start,
                requested: start + ms(2),
                wait_started: Some(start),
                wake: Some(start + ms(1)),
            }),
            start + ms(4),
        );
        let mut stats = FrameStats::default();
        stats.record(None, ms(20), ms(12));
        stats.set_render_stages(ms(1), ms(10), ms(1));
        (stats, sample)
    }

    #[test]
    fn callback_scope_matches_native_draw_and_expires_without_stale_measurements() {
        let (stats, sample) = fixture();
        assert_eq!(benchmark_frame_sample(stats), None);
        {
            let _scope = FrameSampleScope::new(stats, sample);
            assert_eq!(benchmark_frame_sample(stats), Some(sample));
            let mut another = stats;
            another.record(None, Duration::from_millis(1), Duration::from_millis(1));
            assert_eq!(benchmark_frame_sample(another), None);
            another = stats;
            another.set_render_stages(Duration::ZERO, Duration::ZERO, Duration::ZERO);
            assert_eq!(benchmark_frame_sample(another), None);
            let mut synced = stats;
            synced.set_view_sync(ViewSyncTiming {
                build: Duration::from_millis(1),
                ..ViewSyncTiming::default()
            });
            assert_eq!(benchmark_frame_sample(synced), Some(sample));
        }
        assert_eq!(benchmark_frame_sample(stats), None);
    }

    #[test]
    fn nested_callback_restores_the_outer_sample_and_thread_observation_is_local() {
        let (stats, sample) = fixture();
        let outer = FrameSampleScope::new(stats, sample);
        let mut inner_stats = stats;
        inner_stats.record(None, Duration::from_millis(1), Duration::from_millis(1));
        {
            let _inner = FrameSampleScope::new(inner_stats, sample);
            assert_eq!(benchmark_frame_sample(stats), None);
            assert_eq!(benchmark_frame_sample(inner_stats), Some(sample));
        }
        assert_eq!(benchmark_frame_sample(stats), Some(sample));
        let elsewhere = std::thread::spawn(move || benchmark_frame_sample(stats));
        assert!(elsewhere.join().is_ok_and(|value| value.is_none()));
        drop(outer);
        assert_eq!(benchmark_frame_sample(stats), None);
    }

    #[test]
    fn reversed_measurements_remain_unavailable_and_software_parts_close_prepare() {
        let start = Instant::now();
        let ms = Duration::from_millis;
        assert_eq!(
            SoftwarePrepareTiming::measured(
                start,
                start,
                start + ms(2),
                start + ms(1),
                start + ms(3)
            ),
            None
        );
        let (stats, sample) = fixture();
        assert_eq!(
            sample
                .software_prepare_parts()
                .map(|parts| parts.into_iter().sum::<Duration>()),
            Some(stats.prepare())
        );
        assert_eq!(sample.deadline_to_request(), Some(ms(2)));
        assert_eq!(sample.request_to_redraw(), Some(ms(2)));
        assert_eq!(sample.wake_to_request(), Some(ms(1)));
        assert_eq!(sample.wait_to_deadline(), Some(Duration::ZERO));
        assert_eq!(sample.wait_to_wake(), Some(ms(1)));
        assert_eq!(
            sample.wait_to_deadline().unwrap_or_default()
                + sample.deadline_to_request().unwrap_or_default(),
            sample.wait_to_wake().unwrap_or_default()
                + sample.wake_to_request().unwrap_or_default()
        );
        let absent = BenchmarkFrameSample::new(None, None, start);
        assert_eq!(absent.software_prepare_parts(), None);
        assert_eq!(absent.deadline_to_request(), None);
        assert_eq!(absent.request_to_redraw(), None);
        assert_eq!(absent.wake_to_request(), None);
        assert_eq!(absent.wait_to_deadline(), None);
        assert_eq!(absent.wait_to_wake(), None);
    }

    #[test]
    fn early_callback_error_drops_the_sample_scope() {
        fn fail(stats: FrameStats, sample: BenchmarkFrameSample) -> Result<(), &'static str> {
            let _scope = FrameSampleScope::new(stats, sample);
            assert_eq!(benchmark_frame_sample(stats), Some(sample));
            Err("intentional callback error")
        }
        let (stats, sample) = fixture();
        assert!(fail(stats, sample).is_err());
        assert_eq!(benchmark_frame_sample(stats), None);
    }
}
