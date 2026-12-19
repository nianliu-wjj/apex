//! Interactive multi-series chart model exposing computed axes, clickable legend hit regions,
//! data-point tooltip hit testing, and horizontal zoom/pan state.

use crate::core::{Point, Rect};
use apex_macros::Getter;

use crate::canvas::ChartSeries;

/// Computed numeric tick labels along the chart X and Y axes.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartAxisTicks {
    y_ticks: Vec<f32>,
    x_count: usize,
}

impl ChartAxisTicks {
    /// Ordered Y-axis tick values from minimum to maximum.
    #[must_use]
    pub fn y_ticks(&self) -> &[f32] {
        &self.y_ticks
    }

    /// Number of X-axis sample slots.
    #[must_use]
    pub const fn x_count(&self) -> usize {
        self.x_count
    }
}

/// Interactive legend item carrying series index and clickable logical hit box.
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct LegendHitEntry {
    series_index: usize,
    label: String,
    bounds: Rect,
}

/// Positioned chart data point used for hover/click tooltip hit testing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataHitPoint {
    series_index: usize,
    sample_index: usize,
    x: f32,
    y: f32,
    value: f32,
}

impl DataHitPoint {
    /// Logical X coordinate in chart space.
    #[must_use]
    pub const fn x(self) -> f32 {
        self.x
    }

    /// Logical Y coordinate in chart space.
    #[must_use]
    pub const fn y(self) -> f32 {
        self.y
    }

    /// Data value at this sample.
    #[must_use]
    pub const fn value(self) -> f32 {
        self.value
    }
}

/// Tooltip payload resolved when a pointer hits a chart data point.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartTooltip {
    series_label: String,
    sample_index: usize,
    value: f32,
}

impl ChartTooltip {
    /// Matched series name.
    #[must_use]
    pub fn series_label(&self) -> &str {
        &self.series_label
    }

    /// Matched sample index.
    #[must_use]
    pub const fn sample_index(&self) -> usize {
        self.sample_index
    }

    /// Numeric sample value.
    #[must_use]
    pub const fn value(&self) -> f32 {
        self.value
    }
}

/// Interactive multi-series chart controller with axes, legend toggling, tooltips, and zoom/pan.
#[derive(Debug, Clone)]
pub struct InteractiveChart {
    series: Vec<ChartSeries>,
    visible: Vec<bool>,
    width: f32,
    height: f32,
    zoom_x: f32,
    pan_x: f32,
    legend_entries: Vec<LegendHitEntry>,
    points: Vec<DataHitPoint>,
}

impl InteractiveChart {
    /// Creates an interactive chart laying out axes, legend boxes, and sample hit points.
    #[must_use]
    pub fn new(series: Vec<ChartSeries>, width: f32, height: f32) -> Self {
        let count = series.len();
        let mut chart = Self {
            series,
            visible: vec![true; count],
            width: width.max(64.0),
            height: height.max(64.0),
            zoom_x: 1.0,
            pan_x: 0.0,
            legend_entries: Vec::new(),
            points: Vec::new(),
        };
        chart.rebuild_hit_regions();
        chart
    }

    /// Computes evenly spaced Y-axis ticks across visible series values.
    #[must_use]
    pub fn compute_axes(&self, y_tick_count: usize) -> ChartAxisTicks {
        let ticks = y_tick_count.max(2);
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        let mut x_count = 0usize;
        for (idx, s) in self.series.iter().enumerate() {
            if !self.visible[idx] {
                continue;
            }
            x_count = x_count.max(s.values().len());
            for &v in s.values() {
                if v.is_finite() {
                    min_v = min_v.min(v);
                    max_v = max_v.max(v);
                }
            }
        }
        if !min_v.is_finite() || !max_v.is_finite() {
            min_v = 0.0;
            max_v = 1.0;
        }
        let span = (max_v - min_v).max(1.0);
        let y_ticks = (0..ticks)
            .map(|i| min_v + span * (i as f32 / (ticks - 1) as f32))
            .collect();
        ChartAxisTicks { y_ticks, x_count }
    }

    /// Clickable legend entries laid out along the top margin.
    #[must_use]
    pub fn legend_entries(&self) -> &[LegendHitEntry] {
        &self.legend_entries
    }

    /// Positioned data hit points for all currently visible series.
    #[must_use]
    pub fn data_points(&self) -> &[DataHitPoint] {
        &self.points
    }

    /// Toggles visibility of the series whose legend hit box contains `(x, y)`.
    pub fn toggle_series_at(&mut self, x: f32, y: f32) -> bool {
        let pt = Point::new(f64::from(x), f64::from(y));
        if let Some(entry) = self.legend_entries.iter().find(|e| e.bounds.contains(pt)) {
            let idx = entry.series_index;
            self.visible[idx] = !self.visible[idx];
            self.rebuild_hit_regions();
            return true;
        }
        false
    }

    /// Returns whether series `index` is currently visible.
    #[must_use]
    pub fn is_series_visible(&self, index: usize) -> bool {
        self.visible.get(index).copied().unwrap_or(false)
    }

    /// Finds the nearest visible data point within `radius` logical pixels of `(x, y)`.
    #[must_use]
    pub fn hit_test_tooltip(&self, x: f32, y: f32, radius: f32) -> Option<ChartTooltip> {
        let max_d = radius.max(1.0);
        let mut best: Option<(f32, DataHitPoint)> = None;
        for &pt in &self.points {
            let dist = (pt.x - x).hypot(pt.y - y);
            if dist <= max_d && best.is_none_or(|(d, _)| dist < d) {
                best = Some((dist, pt));
            }
        }
        let (_, hit) = best?;
        Some(ChartTooltip {
            series_label: self.series[hit.series_index].label().to_string(),
            sample_index: hit.sample_index,
            value: hit.value,
        })
    }

    /// Zooms the horizontal domain by `factor` anchored at normalized `anchor_ratio` (`0..=1`).
    pub fn zoom(&mut self, factor: f32, anchor_ratio: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let old = self.zoom_x;
        self.zoom_x = (self.zoom_x * factor).clamp(1.0, 32.0);
        let anchor_x = self.width * anchor_ratio.clamp(0.0, 1.0);
        self.pan_x = anchor_x - (anchor_x - self.pan_x) * (self.zoom_x / old);
        self.rebuild_hit_regions();
    }

    /// Pans the horizontal domain by `delta_x` logical pixels.
    pub fn pan(&mut self, delta_x: f32) {
        if delta_x.is_finite() {
            self.pan_x += delta_x;
            self.rebuild_hit_regions();
        }
    }

    /// Active horizontal zoom multiplier.
    #[must_use]
    pub const fn zoom_x(&self) -> f32 {
        self.zoom_x
    }

    /// Active horizontal pan offset in logical pixels.
    #[must_use]
    pub const fn pan_x(&self) -> f32 {
        self.pan_x
    }

    fn rebuild_hit_regions(&mut self) {
        self.legend_entries.clear();
        let mut lx = 12.0_f32;
        for (idx, s) in self.series.iter().enumerate() {
            let lw = (s.label().len() as f32 * 8.0 + 28.0).max(56.0);
            if let Some(bounds) = Rect::from_xywh(lx, 8.0, lw, 22.0) {
                self.legend_entries.push(LegendHitEntry {
                    series_index: idx,
                    label: s.label().to_string(),
                    bounds,
                });
            }
            lx += lw + 8.0;
        }

        self.points.clear();
        let axes = self.compute_axes(2);
        let min_y = axes.y_ticks.first().copied().unwrap_or(0.0);
        let max_y = axes.y_ticks.last().copied().unwrap_or(1.0);
        let span_y = (max_y - min_y).max(1.0);
        let plot_top = 40.0_f32;
        let plot_h = (self.height - 64.0).max(16.0);
        let plot_w = (self.width - 48.0).max(16.0);

        for (s_idx, s) in self.series.iter().enumerate() {
            if !self.visible[s_idx] {
                continue;
            }
            let n = s.values().len();
            if n == 0 {
                continue;
            }
            for (i, &val) in s.values().iter().enumerate() {
                let u = if n == 1 {
                    0.5
                } else {
                    i as f32 / (n - 1) as f32
                };
                let x = 24.0 + u * plot_w * self.zoom_x + self.pan_x;
                let y = plot_top + plot_h * (1.0 - ((val - min_y) / span_y).clamp(0.0, 1.0));
                self.points.push(DataHitPoint {
                    series_index: s_idx,
                    sample_index: i,
                    x,
                    y,
                    value: val,
                });
            }
        }
    }
}
