//! Automated performance budget regression gate and live headless benchmark runner
//! enforcing `docs/APEX.md` §12.1 and `docs/IMPLEMENTATION.md` §8 (120–180 Hz budgets).

use std::path::Path;
use std::time::Instant;

use apex::runtime::{
    Color, Element, HeadlessWindow, Node, PhysicalSize, Point, Reactive, Rgba, Scene, ViewHost,
};
use apex::text::{TextStyle, TextSystem};

use crate::cli::error::CliError;

/// Sampled performance telemetry evaluated against Apex release budgets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BenchMetrics {
    idle_software_frames: u64,
    static_1080p_p50_ms: f64,
    static_1080p_p99_ms: f64,
    list_100k_scroll_ms: f64,
    scene_batches: u32,
    shaping_hit_rate: f64,
    glyph_hit_rate: f64,
    hello_binary_mb: Option<f64>,
}

impl BenchMetrics {
    /// Constructs a metrics sample for regression gate evaluation.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub const fn new(
        idle_software_frames: u64,
        static_1080p_p50_ms: f64,
        static_1080p_p99_ms: f64,
        list_100k_scroll_ms: f64,
        scene_batches: u32,
        shaping_hit_rate: f64,
        glyph_hit_rate: f64,
        hello_binary_mb: f64,
    ) -> Self {
        Self {
            idle_software_frames,
            static_1080p_p50_ms,
            static_1080p_p99_ms,
            list_100k_scroll_ms,
            scene_batches,
            shaping_hit_rate,
            glyph_hit_rate,
            hello_binary_mb: Some(hello_binary_mb),
        }
    }

    /// Unexpected software frames after the first frame, with no scene edits (`0` required).
    #[must_use]
    pub const fn idle_software_frames(self) -> u64 {
        self.idle_software_frames
    }

    /// Median 1080p static frame preparation time in milliseconds.
    #[must_use]
    pub const fn static_1080p_p50_ms(self) -> f64 {
        self.static_1080p_p50_ms
    }

    /// 99th percentile 1080p static frame preparation time in milliseconds.
    #[must_use]
    pub const fn static_1080p_p99_ms(self) -> f64 {
        self.static_1080p_p99_ms
    }

    /// 100k-row virtual list scroll frame preparation time in milliseconds.
    #[must_use]
    pub const fn list_100k_scroll_ms(self) -> f64 {
        self.list_100k_scroll_ms
    }

    /// Planned scene batches; not a measurement of GPU draw calls.
    #[must_use]
    pub const fn scene_batches(self) -> u32 {
        self.scene_batches
    }

    /// Text shaping cache hit ratio (`0.0..=1.0`).
    #[must_use]
    pub const fn shaping_hit_rate(self) -> f64 {
        self.shaping_hit_rate
    }

    /// Glyph atlas cache hit ratio (`0.0..=1.0`).
    #[must_use]
    pub const fn glyph_hit_rate(self) -> f64 {
        self.glyph_hit_rate
    }

    /// Actual size in MiB if a hello binary was provided.
    #[must_use]
    pub const fn hello_binary_mb(self) -> Option<f64> {
        self.hello_binary_mb
    }

    pub(crate) fn measure_hello(&mut self, path: &Path) -> Result<(), CliError> {
        let metadata = std::fs::metadata(path).map_err(|source| CliError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if !metadata.is_file() || metadata.len() == 0 {
            return Err(CliError::InvalidArgs(format!(
                "expected a nonempty hello binary: {}",
                path.display()
            )));
        }
        self.hello_binary_mb = Some(metadata.len() as f64 / 1_048_576.0);
        Ok(())
    }

    /// Formats metrics and pass status as machine-readable JSON for CI consumption.
    /// Nonfinite observations are represented as `null`.
    #[must_use]
    pub fn to_json(self, passed: bool) -> String {
        let number = |value: f64, precision: usize| {
            if value.is_finite() {
                format!("{value:.precision$}")
            } else {
                String::from("null")
            }
        };
        format!(
            "{{\"passed\":{},\"idle_software_frames\":{},\"static_1080p_p50_ms\":{},\"static_1080p_p99_ms\":{},\"list_100k_scroll_ms\":{},\"scene_batches\":{},\"shaping_hit_rate\":{},\"glyph_hit_rate\":{},\"hello_binary_mb\":{}}}",
            passed,
            self.idle_software_frames,
            number(self.static_1080p_p50_ms, 3),
            number(self.static_1080p_p99_ms, 3),
            number(self.list_100k_scroll_ms, 3),
            self.scene_batches,
            number(self.shaping_hit_rate, 4),
            number(self.glyph_hit_rate, 4),
            self.hello_binary_mb
                .map_or_else(|| String::from("null"), |size| number(size, 4)),
        )
    }
}

/// One violated performance budget constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct BudgetViolation {
    metric: &'static str,
    actual: f64,
    limit: f64,
}

impl BudgetViolation {
    /// Metric name.
    #[must_use]
    pub const fn metric(&self) -> &'static str {
        self.metric
    }

    /// Observed value.
    #[must_use]
    pub const fn actual(&self) -> f64 {
        self.actual
    }

    /// Enforced hard threshold.
    #[must_use]
    pub const fn limit(&self) -> f64 {
        self.limit
    }
}

/// Result of [`evaluate_budget`].
#[derive(Debug, Clone, PartialEq)]
pub struct BudgetReport {
    violations: Vec<BudgetViolation>,
}

impl BudgetReport {
    /// Returns true when all hard performance budgets passed.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.violations.is_empty()
    }

    /// List of failed metrics.
    #[must_use]
    pub fn violations(&self) -> &[BudgetViolation] {
        &self.violations
    }
}

/// Evaluates `metrics` against the hard failure thresholds in `docs/APEX.md` §12.1–12.2.
/// Invalid observations fail, including nonfinite values, negative times, inconsistent
/// percentiles, empty scene batches, out-of-range hit rates and nonpositive binary sizes.
#[must_use]
pub fn evaluate_budget(metrics: BenchMetrics) -> BudgetReport {
    let mut violations = Vec::new();
    if metrics.idle_software_frames > 0 {
        violations.push(BudgetViolation {
            metric: "idle_software_frames",
            actual: metrics.idle_software_frames as f64,
            limit: 0.0,
        });
    }
    if !(0.0..=8.0).contains(&metrics.static_1080p_p50_ms) {
        violations.push(BudgetViolation {
            metric: "static_1080p_p50_ms",
            actual: metrics.static_1080p_p50_ms,
            limit: 8.0,
        });
    }
    if !(0.0..=16.0).contains(&metrics.static_1080p_p99_ms)
        || metrics.static_1080p_p99_ms < metrics.static_1080p_p50_ms
    {
        violations.push(BudgetViolation {
            metric: "static_1080p_p99_ms",
            actual: metrics.static_1080p_p99_ms,
            limit: 16.0,
        });
    }
    if !(0.0..=10.0).contains(&metrics.list_100k_scroll_ms) {
        violations.push(BudgetViolation {
            metric: "list_100k_scroll_ms",
            actual: metrics.list_100k_scroll_ms,
            limit: 10.0,
        });
    }
    if !(1..=20).contains(&metrics.scene_batches) {
        violations.push(BudgetViolation {
            metric: "scene_batches",
            actual: f64::from(metrics.scene_batches),
            limit: 20.0,
        });
    }
    if !(0.85..=1.0).contains(&metrics.shaping_hit_rate) {
        violations.push(BudgetViolation {
            metric: "shaping_hit_rate",
            actual: metrics.shaping_hit_rate,
            limit: 0.85,
        });
    }
    if !(0.90..=1.0).contains(&metrics.glyph_hit_rate) {
        violations.push(BudgetViolation {
            metric: "glyph_hit_rate",
            actual: metrics.glyph_hit_rate,
            limit: 0.90,
        });
    }
    if let Some(actual) = metrics
        .hello_binary_mb
        .filter(|&size| !size.is_finite() || size <= 0.0 || size > 8.0)
    {
        violations.push(BudgetViolation {
            metric: "hello_binary_mb",
            actual,
            limit: 8.0,
        });
    }
    BudgetReport { violations }
}

/// Measures scene preparation for 256 labeled cards, 100k-row virtual scrolling,
/// text cache lookups, and idle software frames. It does not open a GPU.
///
/// # Errors
/// Returns [`CliError`] if the workloads fail to build, scroll, or render.
pub fn run_live_headless_bench() -> Result<BenchMetrics, CliError> {
    const SIDE: usize = 16;
    let size = PhysicalSize::new(1920, 1080);
    let mut window = HeadlessWindow::new(size, Color::rgb(245, 248, 252));
    let mut host = ViewHost::new(Reactive::default(), || {
        Element::column((0..SIDE).map(|_| {
            Element::row((0..SIDE).map(|_| {
                Element::column([])
                    .width(112.0)
                    .height(56.0)
                    .radius(8.0)
                    .background(Rgba::new(Color::rgb(223, 234, 251), 255))
            }))
            .gap(8.0)
        }))
        .gap(8.0)
        .padding(4.0)
    });
    let mut text = TextSystem::new();
    let style = TextStyle::default();
    let ink = Rgba::new(Color::rgb(23, 43, 74), 255);
    // Seed a shared atlas page for every caption's glyphs, rather than one page per cold label.
    let alphabet = text
        .shape("Card 0123456789", style, None)
        .map_err(bench_error)?;
    text.paint(&alphabet, Point::new(0.0, 0.0), 1.0, ink)
        .map_err(bench_error)?;
    window.update_scene(|scene| {
        host.sync(scene, size, 1.0).map_err(bench_error)?;
        let ui = host.ui().ok_or_else(|| bench_error("missing card UI"))?;
        let root = ui.view().ok_or_else(|| bench_error("missing card root"))?;
        for &row in ui.children(root).unwrap_or_default() {
            for (col, &card) in ui.children(row).unwrap_or_default().iter().enumerate() {
                let bounds = ui
                    .bounds(card)
                    .ok_or_else(|| bench_error("missing card bounds"))?;
                let origin = Point::new(
                    f64::from(bounds.edges()[0] + 8.0),
                    f64::from(bounds.edges()[1] + 8.0),
                );
                let paragraph = text
                    .shape(&format!("Card {col:02}"), style, None)
                    .map_err(bench_error)?;
                let glyphs = text
                    .paint(&paragraph, origin, 1.0, ink)
                    .map_err(bench_error)?;
                if glyphs.is_empty() {
                    return Err(bench_error("no glyphs for card caption"));
                }
                // Nonoverlapping captions fit inside their cards and share a painter pass.
                for glyph in glyphs {
                    scene
                        .insert(
                            None,
                            Node::default().with_draw(Some(glyph.into())).with_layer(1),
                        )
                        .map_err(bench_error)?;
                }
            }
        }
        Ok::<_, CliError>(())
    })?;
    let text = text.stats();
    let mut timings = [0.0; 40];
    let mut items = Vec::new();
    let mut scene_batches = 0;
    for elapsed in &mut timings {
        let started = Instant::now();
        window.scene().collect_paint_items(&mut items);
        scene_batches = scene_batches.max(Scene::plan_batches(&items).len());
        *elapsed = started.elapsed().as_secs_f64() * 1000.0;
    }
    if items.len() <= SIDE * SIDE || !window.render().map_err(bench_error)? {
        return Err(bench_error("card or text workload did not render"));
    }
    let mut idle_software_frames = 0;
    for _ in 0..16 {
        idle_software_frames += u64::from(window.render().map_err(bench_error)?);
    }
    timings.sort_by(f64::total_cmp);
    Ok(BenchMetrics {
        idle_software_frames,
        static_1080p_p50_ms: timings[timings.len() / 2],
        static_1080p_p99_ms: timings[(timings.len() * 99).div_ceil(100) - 1],
        list_100k_scroll_ms: bench_list()?,
        scene_batches: u32::try_from(scene_batches).map_err(bench_error)?,
        shaping_hit_rate: hit_rate(*text.shape_hits(), *text.shape_misses()),
        glyph_hit_rate: hit_rate(*text.glyph_hits(), *text.glyph_misses()),
        hello_binary_mb: None,
    })
}

fn bench_error(error: impl std::fmt::Display) -> CliError {
    CliError::InvalidArgs(format!("live bench: {error}"))
}

fn hit_rate(hits: u64, misses: u64) -> f64 {
    if hits == 0 {
        0.0
    } else {
        hits as f64 / (hits as f64 + misses as f64)
    }
}

fn bench_list() -> Result<f64, CliError> {
    let size = PhysicalSize::new(480, 240);
    let mut list_host = ViewHost::new(Reactive::default(), || {
        Element::virtual_list(100_000, 24.0, |row| Element::text(format!("Row {row}")))
            .map_or_else(|_| Element::column([]), |el| el.height(240.0))
    });
    let mut list_scene = Scene::default();
    list_host
        .sync(&mut list_scene, size, 1.0)
        .map_err(|e| CliError::InvalidArgs(format!("live bench list sync failed: {e}")))?;
    let list_id = list_host
        .ui()
        .and_then(|ui| ui.view())
        .ok_or_else(|| CliError::InvalidArgs(String::from("missing bench list root")))?;
    let mut scroll_times = Vec::with_capacity(24);
    for step in 1..=24 {
        let t0 = Instant::now();
        let changed = list_host
            .ui_mut()
            .is_some_and(|ui| ui.scroll_to(list_id, f64::from(step) * 240.0));
        if !changed {
            return Err(CliError::InvalidArgs(String::from(
                "bench virtual list did not scroll",
            )));
        }
        list_host
            .sync(&mut list_scene, size, 1.0)
            .map_err(|e| CliError::InvalidArgs(format!("live bench scroll failed: {e}")))?;
        scroll_times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    scroll_times.sort_by(f64::total_cmp);
    Ok(scroll_times[scroll_times.len() / 2])
}
