//! Arbitrary polygon vector path primitive with high-DPI scaling, exact fill/stroke hit testing,
//! ear-clipping triangulation, vector stroke tessellation (Miter/Bevel/Round joins & caps), and
//! analytic antialiasing fringe meshes for unified GPU `TriangleList` rendering.

use crate::core::{Point, Rect, Rgba};
use apex_macros::{AllArgsConstructor, Getter};

/// 生成单个反向凹圆角（外角实体、内侧四分之一圆弧挖空）的矢量填充路径原语（`cpui.render.round-corners-inverse`）。
///
/// `quadrant` 指定拐角位置：`0 = 左上`、`1 = 右上`、`2 = 右下`、`3 = 左下`。
#[must_use]
pub fn inverse_rounded_rect(
    corner: Rect,
    radius: f32,
    quadrant: u8,
    fill: Rgba,
) -> Option<PathPrim> {
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let [left, top, right, bottom] = corner.edges();
    let r = radius.min(right - left).min(bottom - top);
    if r <= 0.0 {
        return None;
    }
    let (outer_pt, cx, cy, start_angle, end_angle) = match quadrant % 4 {
        0 => (
            [left, top],
            left + r,
            top + r,
            std::f32::consts::PI,
            1.5 * std::f32::consts::PI,
        ),
        1 => (
            [right, top],
            right - r,
            top + r,
            1.5 * std::f32::consts::PI,
            2.0 * std::f32::consts::PI,
        ),
        2 => (
            [right, bottom],
            right - r,
            bottom - r,
            0.0,
            0.5 * std::f32::consts::PI,
        ),
        _ => (
            [left, bottom],
            left + r,
            bottom - r,
            0.5 * std::f32::consts::PI,
            std::f32::consts::PI,
        ),
    };
    const SEGMENTS: usize = 10;
    let mut pts = Vec::with_capacity(SEGMENTS + 2);
    pts.push(outer_pt);
    for step in 0..=SEGMENTS {
        let t = (step as f32) / (SEGMENTS as f32);
        let angle = start_angle + (end_angle - start_angle) * t;
        pts.push([cx + r * angle.cos(), cy + r * angle.sin()]);
    }
    PathPrim::new(pts, fill)
}

/// Corner join style connecting consecutive vector stroke segments.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LineJoin {
    /// Sharp miter join clamped by `miter_limit` (falls back to bevel on acute spikes).
    #[default]
    Miter,
    /// Flat beveled join bridging outer segment corners.
    Bevel,
    /// Circular arc join subdivided into smooth triangles around the corner vertex.
    Round,
}

/// Endpoint cap style for open stroke paths.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LineCap {
    /// Flush perpendicular cut at the endpoint.
    #[default]
    Butt,
    /// Extended square cap protruding by half stroke width.
    Square,
    /// Semicircular rounded cap.
    Round,
}

/// Single GPU-ready triangulated vector vertex carrying logical position and analytic AA coverage (`0.0..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Getter, AllArgsConstructor)]
pub struct AaVertex {
    pos: [f32; 2],
    coverage: f32,
}

/// Optional path outline stroke parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathStroke {
    color: Rgba,
    width: f32,
    join: LineJoin,
    cap: LineCap,
    miter_limit: f32,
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
            join: LineJoin::Miter,
            cap: LineCap::Butt,
            miter_limit: 4.0,
        }
    }

    /// Sets corner [`LineJoin`] style.
    #[must_use]
    pub const fn with_join(mut self, join: LineJoin) -> Self {
        self.join = join;
        self
    }

    /// Sets endpoint [`LineCap`] style.
    #[must_use]
    pub const fn with_cap(mut self, cap: LineCap) -> Self {
        self.cap = cap;
        self
    }

    /// Sets maximum miter length ratio before falling back to bevel (`>= 1.0`).
    #[must_use]
    pub fn with_miter_limit(mut self, limit: f32) -> Self {
        self.miter_limit = if limit.is_finite() {
            limit.max(1.0)
        } else {
            4.0
        };
        self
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

    /// Corner join style.
    #[must_use]
    pub const fn join(self) -> LineJoin {
        self.join
    }

    /// Endpoint cap style.
    #[must_use]
    pub const fn cap(self) -> LineCap {
        self.cap
    }

    /// Miter limit ratio.
    #[must_use]
    pub const fn miter_limit(self) -> f32 {
        self.miter_limit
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

    /// Computes a deterministic 64-bit FNV-1a geometry fingerprint covering vertex coordinates and
    /// stroke topology (independent of fill/stroke tint), used to cache tessellated meshes across frames.
    #[must_use]
    pub fn geometry_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |hash: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *hash ^= u64::from(b);
                *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, &(self.points.len() as u64).to_le_bytes());
        for &[x, y] in &self.points {
            mix(&mut h, &x.to_bits().to_le_bytes());
            mix(&mut h, &y.to_bits().to_le_bytes());
        }
        mix(&mut h, &self.scale.to_bits().to_le_bytes());
        if let Some(stroke) = self.stroke {
            mix(&mut h, &[1]);
            mix(&mut h, &stroke.width.to_bits().to_le_bytes());
            mix(&mut h, &stroke.miter_limit.to_bits().to_le_bytes());
            let join_tag = match stroke.join {
                LineJoin::Miter => 0u8,
                LineJoin::Bevel => 1,
                LineJoin::Round => 2,
            };
            let cap_tag = match stroke.cap {
                LineCap::Butt => 0u8,
                LineCap::Square => 1,
                LineCap::Round => 2,
            };
            mix(&mut h, &[join_tag, cap_tag]);
        } else {
            mix(&mut h, &[0]);
        }
        h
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

    /// Emits GPU-ready fill triangles with analytic antialiasing fringes (`aa_width` logical px):
    /// core triangles carry `coverage = 1.0`, while 1-pixel perimeter fringes ramp `1.0 -> 0.0`.
    #[must_use]
    pub fn fill_aa_triangles(&self, aa_width: f32) -> Vec<[AaVertex; 3]> {
        let aa = if aa_width.is_finite() && aa_width > 0.0 {
            aa_width
        } else {
            1.0
        };
        let mut poly = self.points.clone();
        if signed_area(&poly) < 0.0 {
            poly.reverse();
        }
        let core = ear_clip_triangulate(&poly);
        let mut out = Vec::with_capacity(core.len() + poly.len() * 2);
        for [a, b, c] in core {
            out.push([
                AaVertex::with_all(a, 1.0),
                AaVertex::with_all(b, 1.0),
                AaVertex::with_all(c, 1.0),
            ]);
        }
        // 为 CCW 多边形每条边生成向外 1 像素解析抗锯齿裙边（覆盖率从 1.0 线性衰减至 0.0）。
        let n = poly.len();
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            let Some([nx, ny]) = outward_ccw_normal(a, b) else {
                continue;
            };
            let a_out = [a[0] + nx * aa, a[1] + ny * aa];
            let b_out = [b[0] + nx * aa, b[1] + ny * aa];
            let va = AaVertex::with_all(a, 1.0);
            let vb = AaVertex::with_all(b, 1.0);
            let vao = AaVertex::with_all(a_out, 0.0);
            let vbo = AaVertex::with_all(b_out, 0.0);
            out.push([va, vb, vbo]);
            out.push([va, vbo, vao]);
        }
        out
    }

    /// Emits GPU-ready vector stroke triangles with Miter/Bevel/Round corner joins and dual-sided
    /// analytic antialiasing fringes (`coverage = 1.0` core, `0.0` outer/inner fringes).
    #[must_use]
    pub fn stroke_aa_triangles(&self, aa_width: f32) -> Vec<[AaVertex; 3]> {
        let Some(stroke) = self.stroke else {
            return Vec::new();
        };
        if self.points.len() < 3 {
            return Vec::new();
        }
        let aa = if aa_width.is_finite() && aa_width > 0.0 {
            aa_width
        } else {
            1.0
        };
        let hw = stroke.width * 0.5;
        let mut poly = self.points.clone();
        if signed_area(&poly) < 0.0 {
            poly.reverse();
        }
        let n = poly.len();
        let mut normals = Vec::with_capacity(n);
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            normals.push(outward_ccw_normal(a, b).unwrap_or([0.0, -1.0]));
        }

        let mut out = Vec::with_capacity(n * 8);
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            let [nx, ny] = normals[i];

            // 1. 描边核心矩形（coverage = 1.0）与内外两侧解析 AA 裙边（1.0 -> 0.0）。
            let a_out = [a[0] + nx * hw, a[1] + ny * hw];
            let b_out = [b[0] + nx * hw, b[1] + ny * hw];
            let a_in = [a[0] - nx * hw, a[1] - ny * hw];
            let b_in = [b[0] - nx * hw, b[1] - ny * hw];

            let a_out_aa = [a_out[0] + nx * aa, a_out[1] + ny * aa];
            let b_out_aa = [b_out[0] + nx * aa, b_out[1] + ny * aa];
            let a_in_aa = [a_in[0] - nx * aa, a_in[1] - ny * aa];
            let b_in_aa = [b_in[0] - nx * aa, b_in[1] - ny * aa];

            push_aa_quad(&mut out, a_in, b_in, b_out, a_out, 1.0, 1.0);
            push_aa_quad(&mut out, a_out, b_out, b_out_aa, a_out_aa, 1.0, 0.0);
            push_aa_quad(&mut out, a_in, b_in, b_in_aa, a_in_aa, 1.0, 0.0);

            // 2. 拐角连接处（Miter / Bevel / Round）。
            let prev_n = normals[(i + n - 1) % n];
            let curr_n = normals[i];
            let p_prev_out = [a[0] + prev_n[0] * hw, a[1] + prev_n[1] * hw];
            let p_curr_out = a_out;
            match stroke.join {
                LineJoin::Bevel => {
                    out.push([
                        AaVertex::with_all(a, 1.0),
                        AaVertex::with_all(p_prev_out, 1.0),
                        AaVertex::with_all(p_curr_out, 1.0),
                    ]);
                }
                LineJoin::Miter => {
                    let bx = prev_n[0] + curr_n[0];
                    let by = prev_n[1] + curr_n[1];
                    let blen = bx.hypot(by);
                    let dot = (prev_n[0] * curr_n[0] + prev_n[1] * curr_n[1]).clamp(-1.0, 1.0);
                    let miter_len = if blen > 1e-4 {
                        hw / ((1.0 + dot) * 0.5).sqrt().max(1e-4)
                    } else {
                        f32::INFINITY
                    };
                    if miter_len <= hw * stroke.miter_limit && blen > 1e-4 {
                        let miter = [
                            a[0] + (bx / blen) * miter_len,
                            a[1] + (by / blen) * miter_len,
                        ];
                        out.push([
                            AaVertex::with_all(a, 1.0),
                            AaVertex::with_all(p_prev_out, 1.0),
                            AaVertex::with_all(miter, 1.0),
                        ]);
                        out.push([
                            AaVertex::with_all(a, 1.0),
                            AaVertex::with_all(miter, 1.0),
                            AaVertex::with_all(p_curr_out, 1.0),
                        ]);
                    } else {
                        out.push([
                            AaVertex::with_all(a, 1.0),
                            AaVertex::with_all(p_prev_out, 1.0),
                            AaVertex::with_all(p_curr_out, 1.0),
                        ]);
                    }
                }
                LineJoin::Round => {
                    const ARC_STEPS: usize = 6;
                    let a0 = prev_n[1].atan2(prev_n[0]);
                    let mut a1 = curr_n[1].atan2(curr_n[0]);
                    let mut diff = a1 - a0;
                    if diff > std::f32::consts::PI {
                        diff -= std::f32::consts::TAU;
                    } else if diff < -std::f32::consts::PI {
                        diff += std::f32::consts::TAU;
                    }
                    a1 = a0 + diff;
                    let mut last_pt = p_prev_out;
                    let mut last_aa = [a[0] + prev_n[0] * (hw + aa), a[1] + prev_n[1] * (hw + aa)];
                    for step in 1..=ARC_STEPS {
                        let t = step as f32 / ARC_STEPS as f32;
                        let ang = a0 + (a1 - a0) * t;
                        let (s, c) = ang.sin_cos();
                        let next_pt = [a[0] + c * hw, a[1] + s * hw];
                        let next_aa = [a[0] + c * (hw + aa), a[1] + s * (hw + aa)];
                        out.push([
                            AaVertex::with_all(a, 1.0),
                            AaVertex::with_all(last_pt, 1.0),
                            AaVertex::with_all(next_pt, 1.0),
                        ]);
                        push_aa_quad(&mut out, last_pt, next_pt, next_aa, last_aa, 1.0, 0.0);
                        last_pt = next_pt;
                        last_aa = next_aa;
                    }
                }
            }
        }
        out
    }
}

fn outward_ccw_normal(a: [f32; 2], b: [f32; 2]) -> Option<[f32; 2]> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = dx.hypot(dy);
    if len <= 1e-5 {
        return None;
    }
    // 对 CCW 环绕的边 (dx, dy)，右手侧 (dy, -dx) 指向多边形外部。
    Some([dy / len, -dx / len])
}

fn push_aa_quad(
    out: &mut Vec<[AaVertex; 3]>,
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    cov_near: f32,
    cov_far: f32,
) {
    let v0 = AaVertex::with_all(p0, cov_near);
    let v1 = AaVertex::with_all(p1, cov_near);
    let v2 = AaVertex::with_all(p2, cov_far);
    let v3 = AaVertex::with_all(p3, cov_far);
    out.push([v0, v1, v2]);
    out.push([v0, v2, v3]);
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
