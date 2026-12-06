//! Chart 2.0 extended visualization families (Heatmap, Treemap, Gantt, Sankey, Network Graph,
//! Choropleth Map) and LTTB 100k-point feature-preserving decimation for 60fps interactivity.

use apex_core::{Color, Rgba};

use crate::{CanvasScene, PaintStyle, Path, Transform2D};

/// Single cell inside a [`heatmap_chart`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatmapCell {
    col: usize,
    row: usize,
    intensity: f32,
}

impl HeatmapCell {
    /// Creates a heatmap cell with normalized `intensity` in `0.0..=1.0`.
    #[must_use]
    pub fn new(col: usize, row: usize, intensity: f32) -> Self {
        Self {
            col,
            row,
            intensity: if intensity.is_finite() {
                intensity.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    }
}

/// Generates a matrix heatmap [`CanvasScene`].
#[must_use]
pub fn heatmap_chart(
    cells: &[HeatmapCell],
    cols: usize,
    rows: usize,
    width: f32,
    height: f32,
) -> CanvasScene {
    let mut scene = CanvasScene::new();
    if cols == 0 || rows == 0 || width <= 0.0 || height <= 0.0 {
        return scene;
    }
    let cw = width / cols as f32;
    let ch = height / rows as f32;
    for cell in cells {
        let r = (30.0 + 210.0 * cell.intensity) as u8;
        let g = (80.0 + 110.0 * (1.0 - cell.intensity)) as u8;
        let b = (220.0 * (1.0 - cell.intensity)) as u8;
        scene.add_node(
            format!("hm-{}-{}", cell.col, cell.row),
            Path::rect(
                cell.col as f32 * cw,
                cell.row as f32 * ch,
                (cw - 1.0).max(1.0),
                (ch - 1.0).max(1.0),
            ),
            PaintStyle::fill(Rgba::from(Color::rgb(r, g, b))),
            Transform2D::IDENTITY,
        );
    }
    scene
}

/// Weighted item inside a [`treemap_chart`].
#[derive(Debug, Clone)]
pub struct TreemapItem {
    label: String,
    weight: f32,
    color: Rgba,
}

impl TreemapItem {
    /// Creates a weighted treemap rectangle entry.
    #[must_use]
    pub fn new(label: impl Into<String>, weight: f32, color: Rgba) -> Self {
        Self {
            label: label.into(),
            weight: if weight.is_finite() {
                weight.max(0.0)
            } else {
                0.0
            },
            color,
        }
    }
}

/// Generates a proportional slice-and-dice treemap [`CanvasScene`].
#[must_use]
pub fn treemap_chart(items: &[TreemapItem], width: f32, height: f32) -> CanvasScene {
    let mut scene = CanvasScene::new();
    let total: f32 = items.iter().map(|i| i.weight).sum();
    if total <= 0.0 || width <= 0.0 || height <= 0.0 {
        return scene;
    }
    let mut x = 0.0_f32;
    for item in items {
        let w = (width * (item.weight / total)).max(1.0);
        scene.add_node(
            format!("tm-{}", item.label),
            Path::rect(x, 0.0, (w - 1.0).max(1.0), height),
            PaintStyle::fill(item.color),
            Transform2D::IDENTITY,
        );
        x += w;
    }
    scene
}

/// Scheduled task bar inside a [`gantt_chart`].
#[derive(Debug, Clone)]
pub struct GanttTask {
    label: String,
    start: f32,
    end: f32,
}

impl GanttTask {
    /// Creates a Gantt schedule bar spanning `[start, end]`.
    #[must_use]
    pub fn new(label: impl Into<String>, start: f32, end: f32) -> Self {
        let (s, e) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        Self {
            label: label.into(),
            start: s,
            end: e,
        }
    }
}

/// Generates a timeline Gantt chart [`CanvasScene`].
#[must_use]
pub fn gantt_chart(tasks: &[GanttTask], width: f32, height: f32) -> CanvasScene {
    let mut scene = CanvasScene::new();
    if tasks.is_empty() || width <= 0.0 || height <= 0.0 {
        return scene;
    }
    let min_t = tasks.iter().map(|t| t.start).fold(f32::INFINITY, f32::min);
    let max_t = tasks
        .iter()
        .map(|t| t.end)
        .fold(f32::NEG_INFINITY, f32::max);
    let span = (max_t - min_t).max(1.0);
    let row_h = (height / tasks.len() as f32).max(4.0);
    for (i, task) in tasks.iter().enumerate() {
        let x = ((task.start - min_t) / span) * width;
        let w = (((task.end - task.start) / span) * width).max(2.0);
        scene.add_node(
            format!("gantt-{}", task.label),
            Path::rect(x, i as f32 * row_h + 2.0, w, (row_h - 4.0).max(2.0)),
            PaintStyle::fill(Rgba::from(Color::rgb(35, 88, 178))),
            Transform2D::IDENTITY,
        );
    }
    scene
}

/// Weighted directional flow between two categories in a [`sankey_chart`].
#[derive(Debug, Clone)]
pub struct SankeyFlow {
    source: String,
    target: String,
    value: f32,
}

impl SankeyFlow {
    /// Creates a weighted Sankey flow.
    #[must_use]
    pub fn new(source: impl Into<String>, target: impl Into<String>, value: f32) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            value: value.max(0.0),
        }
    }
}

/// Generates a Sankey flow diagram [`CanvasScene`].
#[must_use]
pub fn sankey_chart(flows: &[SankeyFlow], width: f32, height: f32) -> CanvasScene {
    let mut scene = CanvasScene::new();
    let total: f32 = flows.iter().map(|f| f.value).sum();
    if total <= 0.0 || width <= 0.0 || height <= 0.0 {
        return scene;
    }
    let mut y = 0.0_f32;
    for flow in flows {
        let h = (height * (flow.value / total)).max(2.0);
        scene.add_node(
            format!("sankey-{}-{}", flow.source, flow.target),
            Path::rect(12.0, y, (width - 24.0).max(4.0), (h - 2.0).max(1.0)),
            PaintStyle::fill(Rgba::new(Color::rgb(64, 158, 255), 180)),
            Transform2D::IDENTITY,
        );
        y += h;
    }
    scene
}

/// Positioned vertex inside a [`network_graph_chart`].
#[derive(Debug, Clone)]
pub struct NetworkNode {
    label: String,
    x: f32,
    y: f32,
}

impl NetworkNode {
    /// Creates a positioned network graph vertex.
    #[must_use]
    pub fn new(label: impl Into<String>, x: f32, y: f32) -> Self {
        Self {
            label: label.into(),
            x,
            y,
        }
    }
}

/// Index-addressed link inside a [`network_graph_chart`].
#[derive(Debug, Clone, Copy)]
pub struct NetworkEdge {
    from: usize,
    to: usize,
}

impl NetworkEdge {
    /// Connects node `from` to node `to`.
    #[must_use]
    pub const fn new(from: usize, to: usize) -> Self {
        Self { from, to }
    }
}

/// Generates a force/coordinate network graph [`CanvasScene`].
#[must_use]
pub fn network_graph_chart(nodes: &[NetworkNode], edges: &[NetworkEdge]) -> CanvasScene {
    let mut scene = CanvasScene::new();
    for (i, edge) in edges.iter().enumerate() {
        if let (Some(a), Some(b)) = (nodes.get(edge.from), nodes.get(edge.to)) {
            let mut p = Path::new();
            p.move_to(a.x, a.y);
            p.line_to(b.x, b.y);
            scene.add_node(
                format!("net-edge-{i}"),
                p,
                PaintStyle::fill(Rgba::new(Color::rgb(0, 0, 0), 0))
                    .with_stroke(Rgba::from(Color::rgb(120, 134, 155)), 1.5),
                Transform2D::IDENTITY,
            );
        }
    }
    for (i, node) in nodes.iter().enumerate() {
        scene.add_node(
            format!("net-node-{}-{}", i, node.label),
            Path::rect(node.x - 8.0, node.y - 8.0, 16.0, 16.0),
            PaintStyle::fill(Rgba::from(Color::rgb(35, 88, 178))),
            Transform2D::IDENTITY,
        );
    }
    scene
}

/// Geographic bounding region inside a [`choropleth_map_chart`].
#[derive(Debug, Clone)]
pub struct MapRegion {
    name: String,
    rect: [f32; 4],
    value: f32,
}

impl MapRegion {
    /// Creates a choropleth map region `[x, y, w, h]` with normalized intensity `value` (`0..=1`).
    #[must_use]
    pub fn new(name: impl Into<String>, rect: [f32; 4], value: f32) -> Self {
        Self {
            name: name.into(),
            rect,
            value: value.clamp(0.0, 1.0),
        }
    }
}

/// Generates a choropleth geographic map [`CanvasScene`].
#[must_use]
pub fn choropleth_map_chart(regions: &[MapRegion], _width: f32, _height: f32) -> CanvasScene {
    let mut scene = CanvasScene::new();
    for reg in regions {
        let blue = (90.0 + 150.0 * reg.value) as u8;
        let green = (180.0 - 90.0 * reg.value) as u8;
        scene.add_node(
            format!("map-{}", reg.name),
            Path::rect(
                reg.rect[0],
                reg.rect[1],
                reg.rect[2].max(1.0),
                reg.rect[3].max(1.0),
            ),
            PaintStyle::fill(Rgba::from(Color::rgb(32, green, blue))),
            Transform2D::IDENTITY,
        );
    }
    scene
}

/// Feature-preserving Largest-Triangle-Three-Buckets (LTTB) downsampling reducing 100k+ samples
/// down to `target_points` while retaining endpoints and prominent visual spikes/valleys.
#[must_use]
pub fn decimate_lttb(values: &[f32], target_points: usize) -> Vec<f32> {
    if target_points == 0 || values.is_empty() {
        return Vec::new();
    }
    if values.len() <= target_points || target_points <= 2 {
        return values.iter().take(target_points).copied().collect();
    }
    let mut out = Vec::with_capacity(target_points);
    out.push(values[0]);
    let bucket_size = (values.len() - 2) as f64 / (target_points - 2) as f64;
    let mut a_idx = 0usize;

    for i in 0..(target_points - 2) {
        let range_start = ((i as f64 * bucket_size).floor() as usize + 1).min(values.len() - 1);
        let range_end = (((i + 1) as f64 * bucket_size).floor() as usize + 1).min(values.len() - 1);
        let next_start = range_end;
        let next_end = (((i + 2) as f64 * bucket_size).floor() as usize + 1).min(values.len());
        let next_count = next_end.saturating_sub(next_start).max(1);
        let avg_x = (next_start + next_end.saturating_sub(1)) as f64 * 0.5;
        let avg_y: f64 = values[next_start..next_end]
            .iter()
            .map(|&v| f64::from(v))
            .sum::<f64>()
            / next_count as f64;

        let ax = a_idx as f64;
        let ay = f64::from(values[a_idx]);
        let mut best_idx = range_start;
        let mut max_area = -1.0_f64;
        for (idx, &val) in values
            .iter()
            .enumerate()
            .take(range_end.max(range_start + 1))
            .skip(range_start)
        {
            let area =
                ((ax - avg_x) * (f64::from(val) - ay) - (ax - idx as f64) * (avg_y - ay)).abs();
            if area > max_area {
                max_area = area;
                best_idx = idx;
            }
        }
        out.push(values[best_idx]);
        a_idx = best_idx;
    }
    out.push(values[values.len() - 1]);
    out
}
