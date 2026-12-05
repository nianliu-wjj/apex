//! Arbitrary polygon vector path primitive with high-DPI scaling, exact fill/stroke hit testing,
//! and ear-clipping triangulation for GPU TriangleList rendering (`docs/IMPLEMENTATION.md` §6.6, #76).

use apex_core::{Point, Rect, Rgba};

/// Optional path outline stroke parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathStroke {
    color: Rgba,
    width: f32,
}

impl PathStroke {
    /// Creates a path stroke with clamped positive logical width.
    #[must_use]
    pub fn new(color: Rgba, width: f32) -> Self {
        Self {
            color,
            width: if width.is_finite() {
                width.max(0.5)
            } else {
                1.0
            },
        }
    }

    /// Stroke sRGB color and opacity.
    #[must_use]
    pub const fn color(self) -> Rgba {
        self.color
    }

    /// Stroke thickness in logical pixels.
    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }
}

/// Arbitrary closed polygon path primitive shared by GPU triangulation and CPU software rasterization.
#[derive(Debug, Clone, PartialEq)]
pub struct PathPrim {
    points: Vec<[f32; 2]>,
    fill: Rgba,
    stroke: Option<PathStroke>,
    bounds: Rect,
    scale: f32,
}

impl PathPrim {
    /// Creates a closed polygon path from at least 3 finite logical points.
    /// Returns `None` if fewer than 3 vertices are supplied, any coordinate is non-finite, or the
    /// bounding box has zero area.
    #[must_use]
    pub fn new(points: Vec<[f32; 2]>, fill: Rgba) -> Option<Self> {
        if points.len() < 3
            || points
                .iter()
                .any(|p| !p[0].is_finite() || !p[1].is_finite())
        {
            return None;
        }
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for &[x, y] in &points {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let bounds = Rect::from_edges(min_x, min_y, max_x, max_y)?;
        Some(Self {
            points,
            fill,
            stroke: None,
            bounds,
            scale: 1.0,
        })
    }

    /// Attaches an optional stroke outline around the polygon perimeter.
    #[must_use]
    pub const fn with_stroke(mut self, stroke: PathStroke) -> Self {
        self.stroke = Some(stroke);
        self
    }

    /// Sets the target HiDPI rasterization scale clamped to `0.5..=4.0`.
    #[must_use]
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = if scale.is_finite() {
            scale.clamp(0.5, 4.0)
        } else {
            1.0
        };
        self
    }

    /// Polygon vertices in window-logical coordinates.
    #[must_use]
    pub fn points(&self) -> &[[f32; 2]] {
        &self.points
    }

    /// Fill color.
    #[must_use]
    pub const fn fill(&self) -> Rgba {
        self.fill
    }

    /// Optional perimeter stroke.
    #[must_use]
    pub const fn stroke(&self) -> Option<PathStroke> {
        self.stroke
    }

    /// Axis-aligned logical bounding box.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Configured HiDPI scale factor (`0.5..=4.0`).
    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.scale
    }

    /// Exact geometric hit test supporting both filled interior (even-odd ray casting) and
    /// perimeter stroke distance (`width / 2`).
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        let px = *point.x() as f32;
        let py = *point.y() as f32;
        if !px.is_finite() || !py.is_finite() {
            return false;
        }
        if *self.fill.alpha() > 0 && point_in_polygon(&self.points, px, py) {
            return true;
        }
        if let Some(stroke) = self.stroke {
            let half_w = stroke.width * 0.5;
            let n = self.points.len();
            for i in 0..n {
                let a = self.points[i];
                let b = self.points[(i + 1) % n];
                if point_to_segment_distance(px, py, a, b) <= half_w {
                    return true;
                }
            }
        }
        false
    }

    /// Triangulates the closed polygon into counter-clockwise triangles using ear clipping
    /// (handles arbitrary simple concave polygons), falling back to a fan on degenerate inputs.
    #[must_use]
    pub fn triangles(&self) -> Vec<[[f32; 2]; 3]> {
        ear_clip_triangulate(&self.points)
    }
}

pub(crate) fn point_in_polygon(points: &[[f32; 2]], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = points.len().saturating_sub(1);
    for i in 0..points.len() {
        let [xi, yi] = points[i];
        let [xj, yj] = points[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn point_to_segment_distance(px: f32, py: f32, a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;
    if len_sq <= f32::EPSILON {
        return (px - a[0]).hypot(py - a[1]);
    }
    let t = (((px - a[0]) * dx + (py - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a[0] + t * dx;
    let proj_y = a[1] + t * dy;
    (px - proj_x).hypot(py - proj_y)
}

fn signed_area(pts: &[[f32; 2]]) -> f32 {
    let mut area = 0.0_f32;
    let n = pts.len();
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        area += a[0] * b[1] - b[0] * a[1];
    }
    area * 0.5
}

fn cross(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn point_in_triangle(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let c1 = cross(a, b, p);
    let c2 = cross(b, c, p);
    let c3 = cross(c, a, p);
    let has_neg = c1 < -1e-5 || c2 < -1e-5 || c3 < -1e-5;
    let has_pos = c1 > 1e-5 || c2 > 1e-5 || c3 > 1e-5;
    !(has_neg && has_pos)
}

fn ear_clip_triangulate(raw: &[[f32; 2]]) -> Vec<[[f32; 2]; 3]> {
    if raw.len() < 3 {
        return Vec::new();
    }
    // 统一将顶点顺序规范为 CCW（有向面积 > 0）以便耳切法凸角判定一致。
    let mut poly: Vec<[f32; 2]> = raw.to_vec();
    if signed_area(&poly) < 0.0 {
        poly.reverse();
    }
    let mut indices: Vec<usize> = (0..poly.len()).collect();
    let mut out = Vec::with_capacity(poly.len().saturating_sub(2));
    let mut guard = poly.len() * poly.len() + 4;

    while indices.len() > 3 && guard > 0 {
        guard -= 1;
        let m = indices.len();
        let mut clipped = false;
        for i in 0..m {
            let prev = indices[(i + m - 1) % m];
            let curr = indices[i];
            let next = indices[(i + 1) % m];
            let a = poly[prev];
            let b = poly[curr];
            let c = poly[next];
            if cross(a, b, c) <= 1e-6 {
                continue;
            }
            let contains_other = indices.iter().copied().any(|idx| {
                idx != prev && idx != curr && idx != next && point_in_triangle(poly[idx], a, b, c)
            });
            if !contains_other {
                out.push([a, b, c]);
                indices.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }

    if indices.len() == 3 {
        out.push([poly[indices[0]], poly[indices[1]], poly[indices[2]]]);
        return out;
    }
    if out.is_empty() {
        // 退化/自交多边形兜底使用扇形三角化，确保不产生空网格。
        for i in 1..poly.len() - 1 {
            out.push([poly[0], poly[i], poly[i + 1]]);
        }
    }
    out
}
