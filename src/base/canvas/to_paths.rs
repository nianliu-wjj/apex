//! 画布场景 → 保留场景图元的桥接。
//!
//! [`CanvasScene`] 是编辑/图表用的可变矢量模型（带撤销栈、节点标签）；
//! [`apex_base::scene::Scene`] 是渲染用的不可变绘制清单。两者分离是有意的：
//! 画布需要编辑语义，渲染只需要最终的图元。
//!
//! 本模块把前者转成 [`PathPrim`] 列表，并可直接插入目标场景。
//!
//! # 限制
//!
//! [`PathPrim`] 是**单环多边形**（`Vec<[f32;2]>` + 一个填充色）。因此：
//!
//! - 每个子路径单独成为一个图元，`evenodd` 的**洞不会被挖空**（甜甜圈会画成实心圆）。
//!   需要洞的图形应改用多个同色图元叠加，或在 `apex-render` 侧使用带 SDF 的路径管线。
//! - 贝塞尔在转换时被展平为折线，精度由 `tolerance` 决定；放大后可能看到多边形边。
//! - 渐变与图案填充不参与转换——`PaintStyle` 只有单一填充色。
//!
//! 这些限制都写在函数文档里，转换时不做静默近似。

use crate::core::{Rect, Rgba};
use crate::scene::{PathPrim, PathStroke};

use crate::canvas::path::{PathPoint, PathVerb, flatten_path};
use crate::canvas::scene::CanvasScene;

/// 转换参数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasToPaths {
    tolerance: f32,
    scale: f32,
    offset: [f32; 2],
}

impl Default for CanvasToPaths {
    fn default() -> Self {
        Self {
            tolerance: 0.25,
            scale: 1.0,
            offset: [0.0; 2],
        }
    }
}

impl CanvasToPaths {
    /// 构造转换参数。
    #[must_use]
    pub const fn new(tolerance: f32, scale: f32, offset: [f32; 2]) -> Self {
        Self {
            tolerance,
            scale,
            offset,
        }
    }

    /// 贝塞尔展平容差（逻辑像素）。
    #[must_use]
    pub const fn tolerance(&self) -> f32 {
        self.tolerance
    }

    /// 等比缩放倍率。
    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.scale
    }

    /// 缩放后的平移偏移。
    #[must_use]
    pub const fn offset(&self) -> [f32; 2] {
        self.offset
    }
    /// 等比缩放并平移到 `(x, y)`。
    #[must_use]
    pub fn scaled(scale: f32, x: f32, y: f32) -> Self {
        Self {
            tolerance: 0.25,
            scale: if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            },
            offset: [x, y],
        }
    }

    /// 应用缩放与平移。
    fn map(&self, point: PathPoint) -> [f32; 2] {
        [
            point.x() * self.scale + self.offset[0],
            point.y() * self.scale + self.offset[1],
        ]
    }
}

/// 把画布场景转成图元列表。
///
/// 每个闭合子路径产出一个填充 `PathPrim`；带描边的节点额外产出一个描边图元。
/// 少于 3 个顶点或面积为零的子路径会被跳过（它们不是可见面）。
#[must_use]
pub fn to_path_prims(scene: &CanvasScene, options: CanvasToPaths) -> Vec<PathPrim> {
    let mut out = Vec::new();
    for node in scene.nodes() {
        let style = node.style();
        for polygon in subpath_polygons(node.path().verbs(), options.tolerance) {
            let points: Vec<[f32; 2]> = polygon.iter().map(|point| options.map(*point)).collect();
            if let Some(fill) = style.fill_color()
                && let Some(mut prim) = PathPrim::new(points.clone(), fill)
            {
                if let Some(stroke) = style.stroke_color() {
                    prim = prim.with_stroke(PathStroke::new(stroke, style.stroke_width()));
                }
                out.push(prim);
            } else if let Some(stroke) = style.stroke_color() {
                // 纯描边路径（`fill="none"`）：PathPrim 要求 3 个点，描边用同一轮廓。
                if let Some(mut prim) =
                    PathPrim::new(points, Rgba::new(crate::core::Color::default(), 0))
                {
                    prim = prim.with_stroke(PathStroke::new(stroke, style.stroke_width()));
                    out.push(prim);
                }
            }
        }
    }
    out
}

/// 把画布场景插入到目标场景的根下，返回插入的图元数。
///
/// 每个图元成为一个独立的顶层节点，保持画布节点顺序（画师序）。
#[must_use]
pub fn insert_into_scene(
    canvas: &CanvasScene,
    scene: &mut crate::scene::Scene,
    options: CanvasToPaths,
) -> usize {
    let mut inserted = 0usize;
    for prim in to_path_prims(canvas, options) {
        let node = crate::scene::Node::default().with_draw(Some(prim.into()));
        if scene.insert(None, node).is_ok() {
            inserted += 1;
        }
    }
    inserted
}

/// 把一条路径切成若干闭合多边形（每个子路径一个）。
///
/// `flatten_path` 会把整条路径展平成一串点；这里按 `MoveTo` 的起点切分，
/// 保证多子路径（例如字母 `i` 的点与竖线）不会连成一条错误的折线。
fn subpath_polygons(verbs: &[PathVerb], tolerance: f32) -> Vec<Vec<PathPoint>> {
    let mut polygons = Vec::new();
    for chunk in split_subpaths(verbs) {
        let mut points = flatten_path(&chunk, tolerance);
        if points.len() < 3 {
            continue;
        }
        // 去掉重复的收尾点：闭合多边形首尾相同会导致退化三角形。
        if let (Some(first), Some(last)) = (points.first(), points.last())
            && (first.x() - last.x()).abs() < 1e-4
            && (first.y() - last.y()).abs() < 1e-4
        {
            points.pop();
        }
        if points.len() >= 3 {
            polygons.push(points);
        }
    }
    polygons
}

/// 按 `MoveTo` 切分子路径。
fn split_subpaths(verbs: &[PathVerb]) -> Vec<Vec<PathVerb>> {
    let mut out: Vec<Vec<PathVerb>> = Vec::new();
    for &verb in verbs {
        if matches!(verb, PathVerb::MoveTo(_)) || out.is_empty() {
            out.push(Vec::new());
        }
        if let Some(current) = out.last_mut() {
            current.push(verb);
        }
    }
    out.retain(|chunk| !chunk.is_empty());
    out
}

/// 一个已展平的闭合轮廓，连同它自己的填充/描边样式。
///
/// 与 [`to_path_prims`] 的区别：这里不做「一个子路径一个图元」的拆分，也不丢弃
/// 样式信息。调用方可以按需决定怎么消费——SVG 视图需要**按形状**把轮廓放进
/// 一个裁剪节点下，而不是把每个子路径变成独立场景节点。
#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedShape {
    points: Vec<[f32; 2]>,
    fill: Option<Rgba>,
    stroke: Option<(Rgba, f32)>,
    fill_follows_tint: bool,
    stroke_follows_tint: bool,
}

impl FlattenedShape {
    /// 展平后的闭合多边形顶点（不会首尾重复）。
    #[must_use]
    pub fn points(&self) -> &[[f32; 2]] {
        &self.points
    }

    /// 填充色；`None` 表示 `fill="none"`。
    #[must_use]
    pub const fn fill(&self) -> Option<Rgba> {
        self.fill
    }

    /// 描边色与线宽；`None` 表示无描边。
    #[must_use]
    pub const fn stroke(&self) -> Option<(Rgba, f32)> {
        self.stroke
    }

    /// 填充色是否来自 `currentColor`（主题着色时应当替换）。
    #[must_use]
    pub const fn fill_follows_tint(&self) -> bool {
        self.fill_follows_tint
    }

    /// 描边色是否来自 `currentColor`（主题着色时应当替换）。
    #[must_use]
    pub const fn stroke_follows_tint(&self) -> bool {
        self.stroke_follows_tint
    }
}

/// 按形状展平画布场景。
///
/// 返回顺序与画布节点顺序一致（画师序）。少于 3 个顶点或面积为零的子路径被跳过；
/// `tolerance` 会被夹到 `0.05..=8.0`，非有限值回退为 0.25。
#[must_use]
pub fn flatten_shapes(canvas: &CanvasScene, options: CanvasToPaths) -> Vec<FlattenedShape> {
    let tolerance = if options.tolerance.is_finite() {
        options.tolerance.clamp(0.05, 8.0)
    } else {
        0.25
    };
    let mut out = Vec::new();
    for node in canvas.nodes() {
        let style = node.style();
        let fill = style.fill_color();
        let stroke = style
            .stroke_color()
            .filter(|_| style.stroke_width() > 0.0)
            .map(|color| (color, style.stroke_width()));
        if fill.is_none() && stroke.is_none() {
            continue;
        }
        for polygon in subpath_polygons(node.path().verbs(), tolerance) {
            out.push(FlattenedShape {
                points: polygon.iter().map(|point| options.map(*point)).collect(),
                fill,
                stroke,
                fill_follows_tint: style.fill_is_current(),
                stroke_follows_tint: style.stroke_is_current(),
            });
        }
    }
    out
}

/// 计算画布内容的边界（用于按内容裁剪或居中）。
#[must_use]
pub fn canvas_bounds(canvas: &CanvasScene, options: CanvasToPaths) -> Option<Rect> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for node in canvas.nodes() {
        let Some((left, top, right, bottom)) = node.path().bounds() else {
            continue;
        };
        for (x, y) in [(left, top), (right, bottom)] {
            let mapped = options.map(PathPoint::new(x, y));
            min_x = min_x.min(mapped[0]);
            min_y = min_y.min(mapped[1]);
            max_x = max_x.max(mapped[0]);
            max_y = max_y.max(mapped[1]);
        }
    }
    if min_x.is_finite() && min_y.is_finite() && max_x > min_x && max_y > min_y {
        Rect::from_edges(min_x, min_y, max_x, max_y)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::scene::PaintStyle;
    use crate::canvas::svg_import::import_svg;
    use crate::canvas::transform::Transform2D;

    fn black() -> Rgba {
        Rgba::new(crate::core::Color::rgb(0, 0, 0), 255)
    }

    #[test]
    fn current_color_sources_are_flagged_and_explicit_colors_are_not() {
        let svg = r##"<svg viewBox="0 0 24 24"><path d="M2 2 L10 2 L10 10 Z" fill="currentColor"/></svg>"##;
        let imported = import_svg(svg, black());
        let shapes = flatten_shapes(imported.scene(), CanvasToPaths::default());
        assert_eq!(shapes.len(), 1);
        assert!(shapes[0].fill_follows_tint);

        let explicit =
            r##"<svg viewBox="0 0 24 24"><path d="M2 2 L10 2 L10 10 Z" fill="#ff0000"/></svg>"##;
        let imported = import_svg(explicit, black());
        let shapes = flatten_shapes(imported.scene(), CanvasToPaths::default());
        assert!(!shapes[0].fill_follows_tint);
    }

    #[test]
    fn a_two_subpath_icon_yields_two_polygons() {
        // 字母 i：点 + 竖线，两个子路径。
        let svg = r##"<svg viewBox="0 0 24 24"><path d="M12 4 L14 4 L14 6 L12 6 Z M11 9 L13 9 L13 20 L11 20 Z" fill="#000000"/></svg>"##;
        let imported = import_svg(svg, black());
        let prims = to_path_prims(imported.scene(), CanvasToPaths::default());
        assert_eq!(prims.len(), 2, "each subpath is its own polygon");
    }

    #[test]
    fn scale_and_offset_are_applied_to_every_vertex() {
        let mut canvas = CanvasScene::new();
        canvas.add_node(
            "sq",
            crate::canvas::path::Path::rect(0.0, 0.0, 10.0, 10.0),
            PaintStyle::fill(black()),
            Transform2D::IDENTITY,
        );
        let prims = to_path_prims(&canvas, CanvasToPaths::scaled(2.0, 5.0, 5.0));
        assert_eq!(prims.len(), 1);
        let bounds = prims[0].bounds();
        assert!((bounds.edges()[0] - 5.0).abs() < 0.01);
        assert!((bounds.edges()[2] - 25.0).abs() < 0.01);
    }

    #[test]
    fn stroke_only_paths_still_produce_a_primitive() {
        let mut canvas = CanvasScene::new();
        canvas.add_node(
            "line",
            crate::canvas::path::Path::rect(0.0, 0.0, 8.0, 8.0),
            PaintStyle::no_fill().with_stroke(black(), 2.0),
            Transform2D::IDENTITY,
        );
        let prims = to_path_prims(&canvas, CanvasToPaths::default());
        assert_eq!(prims.len(), 1);
        assert!(prims[0].stroke().is_some());
    }

    #[test]
    fn empty_canvas_yields_nothing_and_no_bounds() {
        let canvas = CanvasScene::new();
        assert!(to_path_prims(&canvas, CanvasToPaths::default()).is_empty());
        assert!(canvas_bounds(&canvas, CanvasToPaths::default()).is_none());
    }

    #[test]
    fn canvas_bounds_cover_all_nodes() -> Result<(), &'static str> {
        let mut canvas = CanvasScene::new();
        canvas.add_node(
            "a",
            crate::canvas::path::Path::rect(0.0, 0.0, 4.0, 4.0),
            PaintStyle::fill(black()),
            Transform2D::IDENTITY,
        );
        canvas.add_node(
            "b",
            crate::canvas::path::Path::rect(10.0, 10.0, 6.0, 6.0),
            PaintStyle::fill(black()),
            Transform2D::IDENTITY,
        );
        let bounds = canvas_bounds(&canvas, CanvasToPaths::default()).ok_or("bounds")?;
        assert!((bounds.edges()[2] - 16.0).abs() < 0.01);
        assert!((bounds.edges()[3] - 16.0).abs() < 0.01);
        Ok(())
    }

    #[test]
    fn degenerate_subpaths_are_skipped() {
        let mut canvas = CanvasScene::new();
        // 只有两个点的路径不构成面。
        let mut path = crate::canvas::path::Path::new();
        path.move_to(0.0, 0.0).line_to(5.0, 5.0);
        canvas.add_node(
            "degenerate",
            path,
            PaintStyle::fill(black()),
            Transform2D::IDENTITY,
        );
        assert!(to_path_prims(&canvas, CanvasToPaths::default()).is_empty());
    }

    #[test]
    fn inserts_into_a_retained_scene() {
        let mut canvas = CanvasScene::new();
        canvas.add_node(
            "sq",
            crate::canvas::path::Path::rect(0.0, 0.0, 4.0, 4.0),
            PaintStyle::fill(black()),
            Transform2D::IDENTITY,
        );
        let mut scene = crate::scene::Scene::default();
        let inserted = insert_into_scene(&canvas, &mut scene, CanvasToPaths::default());
        assert_eq!(inserted, 1);
        let mut items = Vec::new();
        scene.collect_paint_items(&mut items);
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn flatten_shapes_keeps_fill_and_stroke_style_per_shape() {
        let svg = r##"<svg viewBox="0 0 24 24"><path d="M2 2 L10 2 L10 10 Z" fill="#00ff00" stroke="#0000ff" stroke-width="2"/></svg>"##;
        let imported = import_svg(svg, black());
        let shapes = flatten_shapes(imported.scene(), CanvasToPaths::default());
        assert_eq!(shapes.len(), 1);
        let shape = &shapes[0];
        assert!(shape.fill.is_some_and(|fill| *fill.alpha() == 255));
        assert!(
            shape
                .stroke
                .is_some_and(|(_, width)| (width - 2.0).abs() < 0.01)
        );
        assert!(shape.points.len() >= 3);
    }

    #[test]
    fn flatten_shapes_drops_invisible_nodes_and_keeps_order() {
        let mut canvas = CanvasScene::new();
        canvas.add_node(
            "stroke-only",
            crate::canvas::path::Path::rect(0.0, 0.0, 4.0, 4.0),
            PaintStyle::no_fill().with_stroke(black(), 1.0),
            Transform2D::IDENTITY,
        );
        canvas.add_node(
            "invisible",
            crate::canvas::path::Path::rect(0.0, 0.0, 4.0, 4.0),
            PaintStyle::no_fill(),
            Transform2D::IDENTITY,
        );
        canvas.add_node(
            "filled",
            crate::canvas::path::Path::rect(8.0, 0.0, 4.0, 4.0),
            PaintStyle::fill(black()),
            Transform2D::IDENTITY,
        );
        let shapes = flatten_shapes(&canvas, CanvasToPaths::default());
        assert_eq!(shapes.len(), 2, "no-fill and no-stroke node is dropped");
        assert!(shapes[0].fill.is_none());
        assert!(shapes[0].stroke.is_some());
        assert!(shapes[1].fill.is_some());
        assert!(shapes[1].stroke.is_none());
    }

    #[test]
    fn flatten_shapes_clamps_invalid_tolerance_instead_of_panicking() {
        let mut canvas = CanvasScene::new();
        canvas.add_node(
            "sq",
            crate::canvas::path::Path::rect(0.0, 0.0, 4.0, 4.0),
            PaintStyle::fill(black()),
            Transform2D::IDENTITY,
        );
        let options = CanvasToPaths {
            tolerance: f32::NAN,
            ..CanvasToPaths::default()
        };
        assert_eq!(flatten_shapes(&canvas, options).len(), 1);
    }
}
