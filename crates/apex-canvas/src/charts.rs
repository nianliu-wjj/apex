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
    let mut scene = CanvasScene::new();
    let count = series.values.len();
    if count < 2 || width <= 0.0 || height <= 0.0 {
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
    scene.add_node(
        format!("{}-line", series.label),
        path,
        PaintStyle::fill(series.color).with_stroke(series.color, 2.0),
        Transform2D::IDENTITY,
    );
    scene
}

/// Generates a polygonal pie chart [`CanvasScene`] centered inside `(size, size)`.
#[must_use]
pub fn pie_chart(slices: &[(&str, f32, Rgba)], size: f32) -> CanvasScene {
    let mut scene = CanvasScene::new();
    let total: f32 = slices
        .iter()
        .map(|(_, v, _)| if v.is_finite() && *v > 0.0 { *v } else { 0.0 })
        .sum();
    if total <= 0.0 || size <= 0.0 {
        return scene;
    }
    let cx = size * 0.5;
    let cy = size * 0.5;
    let r = (size * 0.45).max(4.0);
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
        let sweep = (positive / total) * std::f32::consts::TAU;
        let steps = ((sweep / 0.25).ceil() as usize).max(3);
        let mut path = Path::new();
        path.move_to(cx, cy);
        for s in 0..=steps {
            let theta = angle + sweep * (s as f32 / steps as f32);
            path.line_to(cx + r * theta.cos(), cy + r * theta.sin());
        }
        path.close();
        scene.add_node(label, path, PaintStyle::fill(color), Transform2D::IDENTITY);
        angle += sweep;
    }
    scene
}
