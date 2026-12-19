//! Vector path construction, adaptive de Casteljau Bezier flattening, point-in-path, and ear-clipping tessellation.

/// 2D point in logical canvas coordinates.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct PathPoint {
    x: f32,
    y: f32,
}

impl PathPoint {
    /// Constructs a new [`PathPoint`].
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Fill winding rule used for hit testing and tessellation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FillRule {
    /// Non-zero winding rule.
    #[default]
    NonZero,
    /// Even-odd parity rule.
    EvenOdd,
}

/// Atomic vector path command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathVerb {
    /// Begin a new subpath at `(x, y)`.
    MoveTo(PathPoint),
    /// Straight segment to point.
    LineTo(PathPoint),
    /// Quadratic Bezier curve (`control`, `end`).
    QuadTo(PathPoint, PathPoint),
    /// Cubic Bezier curve (`c1`, `c2`, `end`).
    CubicTo(PathPoint, PathPoint, PathPoint),
    /// Close the active subpath back to its start point.
    Close,
}

/// Indexed triangle referencing flattened polygon vertices.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct Triangle {
    indices: [usize; 3],
}

/// Composable 2D vector path.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Path {
    verbs: Vec<PathVerb>,
}

impl Path {
    /// Creates an empty path.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a closed axis-aligned rectangle path.
    #[must_use]
    pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Self {
        let mut p = Self::new();
        p.move_to(x, y)
            .line_to(x + width, y)
            .line_to(x + width, y + height)
            .line_to(x, y + height)
            .close();
        p
    }

    /// Starts a subpath at `(x, y)`.
    pub fn move_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.verbs.push(PathVerb::MoveTo(PathPoint::new(x, y)));
        self
    }

    /// Appends a line segment to `(x, y)`.
    pub fn line_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.verbs.push(PathVerb::LineTo(PathPoint::new(x, y)));
        self
    }

    /// Appends a quadratic Bezier curve.
    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) -> &mut Self {
        self.verbs.push(PathVerb::QuadTo(
            PathPoint::new(cx, cy),
            PathPoint::new(x, y),
        ));
        self
    }

    /// Appends a cubic Bezier curve.
    pub fn cubic_to(
        &mut self,
        c1x: f32,
        c1y: f32,
        c2x: f32,
        c2y: f32,
        x: f32,
        y: f32,
    ) -> &mut Self {
        self.verbs.push(PathVerb::CubicTo(
            PathPoint::new(c1x, c1y),
            PathPoint::new(c2x, c2y),
            PathPoint::new(x, y),
        ));
        self
    }

    /// Closes the current subpath.
    pub fn close(&mut self) -> &mut Self {
        self.verbs.push(PathVerb::Close);
        self
    }

    /// Returns the underlying verb sequence.
    #[must_use]
    pub fn verbs(&self) -> &[PathVerb] {
        &self.verbs
    }

    /// Computes the flattened axis-aligned bounding box `(min_x, min_y, max_x, max_y)`.
    #[must_use]
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let pts = flatten_path(&self.verbs, 0.5);
        let first = pts.first()?;
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (first.x, first.y, first.x, first.y);
        for p in &pts[1..] {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
        Some((min_x, min_y, max_x, max_y))
    }
}

/// Flattens a sequence of [`PathVerb`] into polyline vertices using adaptive de Casteljau subdivision.
#[must_use]
pub fn flatten_path(verbs: &[PathVerb], tolerance: f32) -> Vec<PathPoint> {
    let tol = tolerance.clamp(0.05, 8.0);
    let mut out = Vec::new();
    let mut current = PathPoint::new(0.0, 0.0);
    let mut start = current;

    for &verb in verbs {
        match verb {
            PathVerb::MoveTo(p) => {
                current = p;
                start = p;
                out.push(p);
            }
            PathVerb::LineTo(p) => {
                current = p;
                out.push(p);
            }
            PathVerb::QuadTo(c, end) => {
                flatten_quad(current, c, end, tol, 0, &mut out);
                current = end;
            }
            PathVerb::CubicTo(c1, c2, end) => {
                flatten_cubic(current, c1, c2, end, tol, 0, &mut out);
                current = end;
            }
            PathVerb::Close => {
                if (current.x - start.x).abs() > 1e-4 || (current.y - start.y).abs() > 1e-4 {
                    out.push(start);
                }
                current = start;
            }
        }
    }
    out
}

fn flatten_quad(
    p0: PathPoint,
    p1: PathPoint,
    p2: PathPoint,
    tol: f32,
    depth: u8,
    out: &mut Vec<PathPoint>,
) {
    let mid_chord = midpoint(p0, p2);
    let dist_sq = sq_dist(p1, mid_chord);
    if depth >= 10 || dist_sq <= tol * tol * 4.0 {
        out.push(p2);
        return;
    }
    let p01 = midpoint(p0, p1);
    let p12 = midpoint(p1, p2);
    let p012 = midpoint(p01, p12);
    flatten_quad(p0, p01, p012, tol, depth + 1, out);
    flatten_quad(p012, p12, p2, tol, depth + 1, out);
}

fn flatten_cubic(
    p0: PathPoint,
    p1: PathPoint,
    p2: PathPoint,
    p3: PathPoint,
    tol: f32,
    depth: u8,
    out: &mut Vec<PathPoint>,
) {
    let d1 = point_line_dist_sq(p1, p0, p3);
    let d2 = point_line_dist_sq(p2, p0, p3);
    if depth >= 10 || d1.max(d2) <= tol * tol {
        out.push(p3);
        return;
    }
    let p01 = midpoint(p0, p1);
    let p12 = midpoint(p1, p2);
    let p23 = midpoint(p2, p3);
    let p012 = midpoint(p01, p12);
    let p123 = midpoint(p12, p23);
    let p0123 = midpoint(p012, p123);
    flatten_cubic(p0, p01, p012, p0123, tol, depth + 1, out);
    flatten_cubic(p0123, p123, p23, p3, tol, depth + 1, out);
}

fn midpoint(a: PathPoint, b: PathPoint) -> PathPoint {
    PathPoint::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

fn sq_dist(a: PathPoint, b: PathPoint) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

fn point_line_dist_sq(p: PathPoint, a: PathPoint, b: PathPoint) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-8 {
        return sq_dist(p, a);
    }
    let cross = (p.x - a.x) * dy - (p.y - a.y) * dx;
    (cross * cross) / len_sq
}

/// Tests whether `point` lies inside the closed polygon formed by `vertices` under `rule`.
#[must_use]
pub fn contains_point(vertices: &[PathPoint], point: PathPoint, rule: FillRule) -> bool {
    if vertices.len() < 3 {
        return false;
    }
    match rule {
        FillRule::EvenOdd => {
            let mut inside = false;
            let mut j = vertices.len() - 1;
            for i in 0..vertices.len() {
                let vi = vertices[i];
                let vj = vertices[j];
                if ((vi.y > point.y) != (vj.y > point.y))
                    && (point.x < (vj.x - vi.x) * (point.y - vi.y) / (vj.y - vi.y) + vi.x)
                {
                    inside = !inside;
                }
                j = i;
            }
            inside
        }
        FillRule::NonZero => {
            let mut winding: i32 = 0;
            for i in 0..vertices.len() {
                let a = vertices[i];
                let b = vertices[(i + 1) % vertices.len()];
                if a.y <= point.y {
                    if b.y > point.y && cross2d(a, b, point) > 0.0 {
                        winding += 1;
                    }
                } else if b.y <= point.y && cross2d(a, b, point) < 0.0 {
                    winding -= 1;
                }
            }
            winding != 0
        }
    }
}

/// Tessellates a simple closed polygon into triangles via robust ear clipping.
#[must_use]
pub fn tessellate_fill(polygon: &[PathPoint]) -> Vec<Triangle> {
    let mut ring: Vec<usize> = (0..polygon.len()).collect();
    if ring.len() >= 2 {
        let first = polygon[ring[0]];
        let last = polygon[ring[ring.len() - 1]];
        if sq_dist(first, last) < 1e-6 {
            ring.pop();
        }
    }
    if ring.len() < 3 {
        return Vec::new();
    }
    // Ensure counter-clockwise orientation so convex ears have positive cross product.
    let signed_area: f32 = (0..ring.len())
        .map(|i| {
            let a = polygon[ring[i]];
            let b = polygon[ring[(i + 1) % ring.len()]];
            a.x * b.y - b.x * a.y
        })
        .sum();
    if signed_area < 0.0 {
        ring.reverse();
    }

    let mut tris = Vec::with_capacity(ring.len().saturating_sub(2));
    let mut guard = ring.len() * ring.len();
    while ring.len() > 3 && guard > 0 {
        guard -= 1;
        let mut clipped = false;
        let n = ring.len();
        for i in 0..n {
            let prev = ring[(i + n - 1) % n];
            let curr = ring[i];
            let next = ring[(i + 1) % n];
            let (a, b, c) = (polygon[prev], polygon[curr], polygon[next]);
            if cross2d(a, b, c) <= 1e-6 {
                continue;
            }
            let has_inner = ring.iter().copied().any(|idx| {
                idx != prev
                    && idx != curr
                    && idx != next
                    && point_in_triangle(polygon[idx], a, b, c)
            });
            if !has_inner {
                tris.push(Triangle {
                    indices: [prev, curr, next],
                });
                ring.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if ring.len() == 3 {
        tris.push(Triangle {
            indices: [ring[0], ring[1], ring[2]],
        });
    }
    tris
}

fn cross2d(a: PathPoint, b: PathPoint, c: PathPoint) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn point_in_triangle(p: PathPoint, a: PathPoint, b: PathPoint, c: PathPoint) -> bool {
    let c1 = cross2d(a, b, p);
    let c2 = cross2d(b, c, p);
    let c3 = cross2d(c, a, p);
    c1 >= -1e-5 && c2 >= -1e-5 && c3 >= -1e-5
}
