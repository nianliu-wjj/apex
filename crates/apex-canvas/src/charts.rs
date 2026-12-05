//! Data visualization primitives: bar chart, line chart, and pie chart vector generators.

use apex_core::Rgba;

use crate::path::Path;
use crate::scene::{CanvasScene, PaintStyle};
use crate::transform::Transform2D;

/// Labeled numeric series rendered into a [`CanvasScene`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries {
    label: String,
    values: Vec<f32>,
    color: Rgba,
}

impl ChartSeries {
    /// Creates a chart data series.
    #[must_use]
    pub fn new(label: impl Into<String>, values: Vec<f32>, color: Rgba) -> Self {
        Self {
            label: label.into(),
            values,
            color,
        }
    }

    /// Series label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Data values.
    #[must_use]
    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// Accent color.
    #[must_use]
    pub const fn color(&self) -> Rgba {
        self.color
    }
}

/// Generates a vertical bar chart [`CanvasScene`] scaled within `(width, height)`.
#[must_use]
pub fn bar_chart(series: &ChartSeries, width: f32, height: f32) -> CanvasScene {
    let mut scene = CanvasScene::new();
    let count = series.values.len();
    if count == 0 || width <= 0.0 || height <= 0.0 {
        return scene;
    }
    let max_val = series
        .values
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(1.0_f32, f32::max);
    let slot_w = width / count as f32;
    let bar_w = (slot_w * 0.72).max(2.0);
    let pad = (slot_w - bar_w) * 0.5;
    for (idx, &val) in series.values.iter().enumerate() {
        let ratio = if val.is_finite() {
            (val / max_val).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bar_h = (height * ratio).max(1.0);
        let x = idx as f32 * slot_w + pad;
        let y = height - bar_h;
        scene.add_node(
            format!("{}-bar-{idx}", series.label),
            Path::rect(x, y, bar_w, bar_h),
            PaintStyle::fill(series.color),
            Transform2D::IDENTITY,
        );
    }
    scene
}

/// Generates a polyline chart [`CanvasScene`] scaled within `(width, height)`.
#[must_use]
pub fn line_chart(series: &ChartSeries, width: f32, height: f32) -> CanvasScene {
    plot_series(series, width, height, false, 2.0)
}

/// Generates a chart filled between the series and its zero baseline.
#[must_use]
pub fn area_chart(series: &ChartSeries, width: f32, height: f32) -> CanvasScene {
    plot_series(series, width, height, true, 0.0)
}

/// Generates a compact one-logical-pixel trend line without a filled area.
#[must_use]
pub fn sparkline(series: &ChartSeries, width: f32, height: f32) -> CanvasScene {
    plot_series(series, width, height, false, 1.0)
}

fn plot_series(
    series: &ChartSeries,
    width: f32,
    height: f32,
    area: bool,
    stroke: f32,
) -> CanvasScene {
    let mut scene = CanvasScene::new();
    let count = series.values.len();
    if !width.is_finite() || !height.is_finite() || count < 2 || width <= 0.0 || height <= 0.0 {
        return scene;
    }
    let max_val = series
        .values
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(1.0_f32, f32::max);
    let step_x = width / (count - 1) as f32;
    let mut path = Path::new();
    for (idx, &val) in series.values.iter().enumerate() {
        let ratio = if val.is_finite() {
            (val / max_val).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let x = idx as f32 * step_x;
        let y = height * (1.0 - ratio);
        if idx == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
    let style = if area {
        path.line_to(width, height).line_to(0.0, height).close();
        PaintStyle::fill(series.color)
    } else {
        PaintStyle::fill(Rgba::new(*series.color.color(), 0)).with_stroke(series.color, stroke)
    };
    let suffix = if area {
        "area"
    } else if stroke == 1.0 {
        "sparkline"
    } else {
        "line"
    };
    scene.add_node(
        format!("{}-{suffix}", series.label),
        path,
        style,
        Transform2D::IDENTITY,
    );
    scene
}

/// Generates a polygonal pie chart [`CanvasScene`] centered inside `(size, size)`.
#[must_use]
pub fn pie_chart(slices: &[(&str, f32, Rgba)], size: f32) -> CanvasScene {
    circular_chart(slices, size, 0.0)
}

/// Generates an annular chart; the middle is transparent, not painted over.
#[must_use]
pub fn donut_chart(slices: &[(&str, f32, Rgba)], size: f32) -> CanvasScene {
    circular_chart(slices, size, 0.6)
}

fn circular_chart(slices: &[(&str, f32, Rgba)], size: f32, hole: f32) -> CanvasScene {
    let mut scene = CanvasScene::new();
    let total: f64 = slices
        .iter()
        .map(|(_, v, _)| {
            if v.is_finite() && *v > 0.0 {
                f64::from(*v)
            } else {
                0.0
            }
        })
        .sum();
    if total <= 0.0 || !size.is_finite() || size <= 0.0 {
        return scene;
    }
    let cx = size * 0.5;
    let cy = size * 0.5;
    let r = size * 0.45;
    let mut angle = -std::f32::consts::FRAC_PI_2;
    for &(label, value, color) in slices {
        let positive = if value.is_finite() && value > 0.0 {
            value
        } else {
            0.0
        };
        if positive <= 0.0 {
            continue;
        }
        let sweep = (f64::from(positive) / total) as f32 * std::f32::consts::TAU;
        let steps = ((sweep / 0.15).ceil() as usize).max(1);
        let point = |radius, step| {
            let theta = angle + sweep * (step as f32 / steps as f32);
            (cx + radius * theta.cos(), cy + radius * theta.sin())
        };
        // Split a complete ring so every path remains a simple polygon for tessellation.
        let segment = if steps > 21 && hole > 0.0 {
            steps.div_ceil(2)
        } else {
            steps
        };
        for start in (0..steps).step_by(segment) {
            let end = (start + segment).min(steps);
            let mut path = Path::new();
            let (x, y) = point(r, start);
            path.move_to(x, y);
            for step in start + 1..=end {
                let (x, y) = point(r, step);
                path.line_to(x, y);
            }
            if hole > 0.0 {
                for step in (start..=end).rev() {
                    let (x, y) = point(r * hole, step);
                    path.line_to(x, y);
                }
            } else {
                path.line_to(cx, cy);
            }
            path.close();
            scene.add_node(label, path, PaintStyle::fill(color), Transform2D::IDENTITY);
        }
        angle += sweep;
    }
    scene
}

/// Plots normalized `[x, y]` samples (zero at the lower-left); skips invalid or out-of-range samples.
#[must_use]
pub fn scatter_chart(points: &[[f32; 2]], width: f32, height: f32, color: Rgba) -> CanvasScene {
    let mut scene = CanvasScene::new();
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return scene;
    }
    let radius = 2.0_f32.min(width.min(height) * 0.25);
    for (index, &[x, y]) in points.iter().enumerate() {
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            continue;
        }
        let x = x.mul_add(width - 2.0 * radius, radius);
        let y = (1.0 - y).mul_add(height - 2.0 * radius, radius);
        let mut path = Path::new();
        path.move_to(x + radius, y);
        for step in 1..12 {
            let angle = step as f32 * (std::f32::consts::TAU / 12.0);
            path.line_to(x + radius * angle.cos(), y + radius * angle.sin());
        }
        path.close();
        scene.add_node(
            format!("point-{index}"),
            path,
            PaintStyle::fill(color),
            Transform2D::IDENTITY,
        );
    }
    scene
}
