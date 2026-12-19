//! Ring-buffer [`FrameProfiler`], Chrome Tracing export, [`EventRecorder`], and [`DiagnosticBundle`].

use std::collections::VecDeque;
use std::fmt::Write as _;

use apex::core::Point;

use crate::inspector::diagnose::{
    FrameDropFinding, LayoutOverflowFinding, OverdrawHotspot, diagnose_frame_drops,
    diagnose_layout_overflow, diagnose_overdraw,
};
use crate::inspector::snapshot::SceneSnapshot;

/// Fixed-capacity ring-buffer frame duration profiler tracking mean, percentiles, and budget violations.
#[derive(Debug, Clone)]
pub struct FrameProfiler {
    capacity: usize,
    budget_ms: f64,
    samples: VecDeque<f64>,
    over_budget_total: u64,
}

impl FrameProfiler {
    /// Creates a profiler retaining up to `capacity` recent frame samples against `budget_ms`.
    #[must_use]
    pub fn new(capacity: usize, budget_ms: f64) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            budget_ms: if budget_ms.is_finite() && budget_ms > 0.0 {
                budget_ms
            } else {
                8.33
            },
            samples: VecDeque::with_capacity(cap),
            over_budget_total: 0,
        }
    }

    /// Appends one sampled frame duration in milliseconds.
    pub fn record(&mut self, duration_ms: f64) {
        if !duration_ms.is_finite() || duration_ms < 0.0 {
            return;
        }
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(duration_ms);
        if duration_ms > self.budget_ms {
            self.over_budget_total = self.over_budget_total.saturating_add(1);
        }
    }

    /// Number of samples currently retained in the ring buffer.
    #[must_use]
    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    /// Configured target frame budget in milliseconds (e.g., `8.33` for 120 Hz, `5.56` for 180 Hz).
    #[must_use]
    pub const fn budget_ms(&self) -> f64 {
        self.budget_ms
    }

    /// Cumulative count of recorded frames exceeding `budget_ms`.
    #[must_use]
    pub const fn over_budget_count(&self) -> u64 {
        self.over_budget_total
    }

    /// Arithmetic mean frame duration in milliseconds (`0.0` if empty).
    #[must_use]
    pub fn mean_ms(&self) -> f64 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let sum: f64 = self.samples.iter().copied().sum();
        sum / self.samples.len() as f64
    }

    /// 50th percentile (median) frame duration in milliseconds.
    #[must_use]
    pub fn p50_ms(&self) -> f64 {
        self.percentile(0.50)
    }

    /// 95th percentile frame duration in milliseconds.
    #[must_use]
    pub fn p95_ms(&self) -> f64 {
        self.percentile(0.95)
    }

    /// 99th percentile frame duration in milliseconds.
    #[must_use]
    pub fn p99_ms(&self) -> f64 {
        self.percentile(0.99)
    }

    /// Maximum sampled frame duration in milliseconds.
    #[must_use]
    pub fn max_ms(&self) -> f64 {
        self.samples
            .iter()
            .copied()
            .fold(0.0_f64, |acc, v| acc.max(v))
    }

    fn percentile(&self, ratio: f64) -> f64 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let mut sorted: Vec<f64> = self.samples.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        let idx = ((sorted.len() as f64 * ratio).ceil() as usize)
            .saturating_sub(1)
            .min(sorted.len() - 1);
        sorted[idx]
    }
}

/// Complete-event span record exported in Chrome Trace Event Format (`ph: "X"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceSpanRecord {
    name: String,
    category: String,
    start_us: u64,
    duration_us: u64,
    thread_id: u64,
}

impl TraceSpanRecord {
    /// Creates a trace span record in microseconds.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        category: impl Into<String>,
        start_us: u64,
        duration_us: u64,
        thread_id: u64,
    ) -> Self {
        Self {
            name: name.into(),
            category: category.into(),
            start_us,
            duration_us,
            thread_id,
        }
    }
}

/// Serializes `spans` into Chrome Tracing / Perfetto compatible JSON (`{"traceEvents":[...]}`).
#[must_use]
pub fn export_chrome_trace(spans: &[TraceSpanRecord]) -> String {
    let mut out = String::from("{\"traceEvents\":[");
    for (idx, span) in spans.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"name\":\"{}\",\"cat\":\"{}\",\"ph\":\"X\",\"ts\":{},\"dur\":{},\"pid\":1,\"tid\":{}}}",
            escape_json(&span.name),
            escape_json(&span.category),
            span.start_us,
            span.duration_us,
            span.thread_id
        );
    }
    out.push_str("]}");
    out
}

/// One recorded user interaction event for deterministic Inspector replay.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordedEvent {
    /// Primary pointer click at logical coordinates.
    Click(Point),
    /// Vertical scroll at logical origin.
    Scroll {
        /// Scroll origin in logical coordinates.
        origin: Point,
        /// Vertical scroll delta in logical pixels.
        dy: f32,
    },
    /// Committed text input string.
    Text(String),
}

/// Deterministic event recorder and replayer attached to an inspection session.
#[derive(Debug, Default, Clone)]
pub struct EventRecorder {
    entries: Vec<(u64, RecordedEvent)>,
}

impl EventRecorder {
    /// Creates an empty event recorder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an event at relative session timestamp `timestamp_ms`.
    pub fn record(&mut self, timestamp_ms: u64, event: RecordedEvent) {
        self.entries.push((timestamp_ms, event));
    }

    /// Returns all recorded `(timestamp_ms, event)` entries.
    #[must_use]
    pub fn entries(&self) -> &[(u64, RecordedEvent)] {
        &self.entries
    }

    /// Replays every recorded event in chronological insertion order through `sink`.
    pub fn replay(&self, mut sink: impl FnMut(u64, &RecordedEvent)) {
        for (ts, event) in &self.entries {
            sink(*ts, event);
        }
    }

    /// Clears all recorded entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Comprehensive diagnostic export combining scene, accessibility summary, frame profiler,
/// cache counters, and automated anomaly reports.
#[derive(Debug, Clone)]
pub struct DiagnosticBundle {
    a11y_node_count: usize,
    paint_item_count: usize,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    over_budget_frames: u64,
    frame_drops: Vec<FrameDropFinding>,
    overflows: Vec<LayoutOverflowFinding>,
    overdraw_hotspots: Vec<OverdrawHotspot>,
}

impl DiagnosticBundle {
    /// Builds a diagnostic bundle from a captured [`SceneSnapshot`] and [`FrameProfiler`].
    #[must_use]
    pub fn build(snapshot: &SceneSnapshot, profiler: &FrameProfiler, budget_ms: f64) -> Self {
        Self {
            a11y_node_count: snapshot.nodes().len(),
            paint_item_count: snapshot.paint_order().len(),
            p50_ms: profiler.p50_ms(),
            p95_ms: profiler.p95_ms(),
            p99_ms: profiler.p99_ms(),
            over_budget_frames: profiler.over_budget_count(),
            frame_drops: diagnose_frame_drops(snapshot, budget_ms),
            overflows: diagnose_layout_overflow(snapshot),
            overdraw_hotspots: diagnose_overdraw(snapshot, 4),
        }
    }

    /// Number of projected semantic/UI nodes in the diagnostic snapshot.
    #[must_use]
    pub const fn a11y_node_count(&self) -> usize {
        self.a11y_node_count
    }

    /// Located frame drop anomalies.
    #[must_use]
    pub fn frame_drops(&self) -> &[FrameDropFinding] {
        &self.frame_drops
    }

    /// Located layout overflow anomalies.
    #[must_use]
    pub fn overflows(&self) -> &[LayoutOverflowFinding] {
        &self.overflows
    }

    /// Located overdraw tile hotspots.
    #[must_use]
    pub fn overdraw_hotspots(&self) -> &[OverdrawHotspot] {
        &self.overdraw_hotspots
    }

    /// Serializes the diagnostic bundle to JSON for issue reports and CI artifacts.
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{{\"a11y_nodes\":{},\"paint_items\":{},\"p50_ms\":{:.3},\"p95_ms\":{:.3},\"p99_ms\":{:.3},\"over_budget_frames\":{},\"frame_drops\":{},\"layout_overflows\":{},\"overdraw_hotspots\":{}}}",
            self.a11y_node_count,
            self.paint_item_count,
            self.p50_ms,
            self.p95_ms,
            self.p99_ms,
            self.over_budget_frames,
            self.frame_drops.len(),
            self.overflows.len(),
            self.overdraw_hotspots.len(),
        )
    }
}

fn escape_json(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}
