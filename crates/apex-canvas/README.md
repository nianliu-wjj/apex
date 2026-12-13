# apex-canvas

Apex 的 2D 矢量画布内核：自适应贝塞尔展平、Ear-Clipping 三角化、空间命中测试、事务撤销/重做、图表族、思维导图与多页图表文档，以及消毒后的 SVG 导入导出。

## 模块作用

- **定位**：纯 CPU 的几何、场景与图表数据层。向下依赖 `apex-core`（`Rgba` / `Color` / `Rect` / `Point`）与 `apex-markdown::sanitize_svg`（外部 SVG 安全边界），向上为 `apex-app` 与 `apex-macos` 提供 `CanvasScene` 与 SVG。
- **依赖**：`apex-core`、`apex-markdown`、`apex-macros`；可选 `logging` feature 启用 `apex-log`（节点新增时 `trace`）。
- **边界**：只产出路径几何与场景节点，不做 GPU 光栅化，因此同一 `CanvasScene` 可被 CPU、GPU 或导出器消费。

## 已实现功能

### 几何、场景与 SVG（`path.rs`、`transform.rs`、`scene.rs`、`svg.rs`）

- `PathVerb::{MoveTo, LineTo, QuadTo, CubicTo, Close}`；`Path::{new, rect, move_to, line_to, quad_to, cubic_to, close, verbs, bounds}` 支持链式构建。
- `flatten_path(verbs, tolerance)`：二次/三次贝塞尔用 de Casteljau 中点细分，容差钳制到 `0.05..=8.0`、深度上限 10；三次曲线以控制点到弦的距离平方判收敛。
- `contains_point(vertices, point, rule)` 支持 `FillRule::{NonZero, EvenOdd}`；`tessellate_fill(polygon) -> Vec<Triangle>` 先去重尾点、统一逆时针，再逐耳裁剪，`Triangle::indices` 引用展平顶点下标。
- `Transform2D::{IDENTITY, translate, scale, rotate, then, apply, elements}`（矩阵 `[a, b, c, d, tx, ty]`）；`PaintStyle::{fill, with_stroke, with_fill_rule, fill_color, stroke_color, stroke_width, fill_rule}`。
- `CanvasScene::{new, add_node, remove_node, undo, redo, hit_test, nodes, generation}`：`hit_test` 逆绘制序遍历，用节点局部变换后的展平路径做包容测试，返回最上层 `CanvasNodeId`。
- `export_svg(scene, width, height)` 把每个节点的变换烘进 `d`，输出 `fill` / `fill-rule` / `stroke` / `stroke-width`；`import_safe_svg_rects(raw_svg, default_color)` 先 `sanitize_svg` 消毒，再提取 `<rect>` 生成场景，忽略非正尺寸矩形。

### 图表（`charts.rs`、`charts_v2.rs`、`interactive_chart.rs`）

- `ChartSeries::new(label, values, color)`；`bar_chart`、`line_chart`、`area_chart`、`sparkline`、`pie_chart`、`donut_chart`、`scatter_chart` 全部输出 `CanvasScene`；弧形用三次贝塞尔近似（每 ≤ π/2 一段）。
- 图表 2.0：`heatmap_chart`、`treemap_chart`、`gantt_chart`、`sankey_chart`、`network_graph_chart`、`choropleth_map_chart`，配套 `HeatmapCell`、`TreemapItem`、`GanttTask`、`SankeyFlow`、`NetworkNode` / `NetworkEdge`、`MapRegion`。
- `decimate_lttb(values, target_points)`：LTTB 降采样，保留首尾点与视觉尖峰。
- `InteractiveChart::{new, compute_axes, legend_entries, data_points, toggle_series_at, is_series_visible, hit_test_tooltip, zoom, pan, zoom_x, pan_x}`，配套 `ChartAxisTicks`、`LegendHitEntry`、`DataHitPoint`、`ChartTooltip`。

### 图表文档与思维导图（`diagram_doc.rs`、`mindmap.rs`）

- `DiagramDocument::{new, add_page, rename_page, select_page, pages, active_page, begin_transaction, commit_transaction, add_cell, add_edge, undo, redo, route_edge, invalidate_cell, to_xml}`。
- `PortAnchor::world_point` 把归一化 `(u, v)` 映射到单元格边缘；`EdgeRouting::{Straight, Orthogonal, Polyline}`，未指定端口时用 `perimeter_intersection` 求边框交点。
- `embed_xml_in_png` / `extract_xml_from_png`：在 `IEND` 前插入关键字为 `mxfile` 的 `tEXt` 块并自行计算 CRC32，实现“PNG 打开继续编辑”。
- `GraphViewer::{from_document, cell_count, accessible_description}` 提供只读无障碍摘要。
- `MindNode`（`with_shape`/`with_tag`/`with_link`/`with_formula`/`with_todo`/`add_child`）与 `MindMapDocument`（`set_layout`、`add_association`、`add_frame`、`add_summary`、`find_node`、`search_and_replace`、`undo`/`redo`、`compute_layout`、`minimap_bounds`、`start_presentation`、`export_svg`、`export_outline_markdown`）。
- `MindMapLayout::ALL` 14 种布局、`MindNodeShape::ALL` 9 种形状、`AssociationLine`、`PlacedMindNode`、`PresentationSession`（`reveal_cloze`/`next_step`/`is_cloze_hidden`）、`CanvasViewport`（`fit_bounds`、`zoom_at_cursor`、`screen_to_world`）。

## 实现原理

展平、命中与三角化共用同一份展平顶点，保证“看到什么就能点中什么”：

```mermaid
flowchart TD
    V["PathVerb 序列"] --> F["flatten_path：自适应 de Casteljau"]
    F --> P["展平多边形顶点"]
    P --> H["contains_point：NonZero / EvenOdd"]
    P --> E["tessellate_fill"]
    E --> R1["去重尾点"]
    R1 --> R2["signed_area < 0 则反转为逆时针"]
    R2 --> R3{"凸耳？cross > 1e-6 且内部无其他顶点"}
    R3 -->|"是"| R4["裁掉该耳并 push Triangle"]
    R3 -->|"否"| R5["换下一个顶点；guard 耗尽即退出"]
    R4 --> R3
```

```rust
// crates/apex-canvas/src/path.rs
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
            continue; // 凹角或退化耳，跳过
        }
        let has_inner = ring.iter().copied().any(|idx| {
            idx != prev && idx != curr && idx != next && point_in_triangle(polygon[idx], a, b, c)
        });
        if !has_inner { /* 裁掉该耳并 push Triangle */ }
    }
    if !clipped { break; } // 自交等异常多边形提前退出
}
```

三次贝塞尔的收敛判据是控制点到弦的距离平方（`point_line_dist_sq`），并用 `depth >= 10` 兜底，避免尖锐曲线无限细分。

场景撤销采用动作日志而非整树快照：新增记录 `Added(id)`、删除记录 `Removed(pos, node)`，undo/redo 互为逆动作，`generation` 单调递增供宿主判断缓存失效。

正交布线用中点竖线过渡，保证每段严格水平或垂直：`route_edge` 在 `EdgeRouting::Orthogonal` 与 `Polyline` 下返回 `[p0, [mid_x, p0[1]], [mid_x, p1[1]], p1]`；未指定端口时 `perimeter_intersection` 求源/目标矩形边的交点。

## 使用方式

```rust
use apex_canvas::{
    CanvasScene, ChartSeries, FillRule, PaintStyle, Path, PathPoint, Transform2D, bar_chart,
    export_svg, flatten_path, tessellate_fill,
};
use apex_core::{Color, Rgba};

fn main() {
    let red: Rgba = Color::rgb(220, 40, 40).into();
    let blue: Rgba = Color::rgb(40, 80, 220).into();

    // 1. 两个带变换的矩形；命中测试按逆绘制序返回最上层
    let mut scene = CanvasScene::new();
    let base = scene.add_node(
        "base",
        Path::rect(0.0, 0.0, 100.0, 100.0),
        PaintStyle::fill(red),
        Transform2D::translate(10.0, 10.0),
    );
    let top = scene.add_node(
        "top",
        Path::rect(0.0, 0.0, 50.0, 50.0),
        PaintStyle::fill(blue).with_fill_rule(FillRule::NonZero),
        Transform2D::translate(30.0, 30.0),
    );
    assert_eq!(scene.hit_test(PathPoint::new(40.0, 40.0)), Some(top));
    assert!(scene.undo());
    assert_eq!(scene.hit_test(PathPoint::new(40.0, 40.0)), Some(base));

    // 2. 曲线展平 + 耳裁三角化
    let mut curve = Path::new();
    curve
        .move_to(0.0, 0.0)
        .cubic_to(40.0, 0.0, 100.0, 60.0, 100.0, 100.0)
        .line_to(0.0, 100.0)
        .close();
    let verts = flatten_path(curve.verbs(), 0.5);
    assert!(verts.len() > 6);
    assert!(tessellate_fill(&verts).len() >= 4);

    // 3. 图表与 SVG 导出
    let series = ChartSeries::new("usage", vec![12.0, 48.0, 96.0], blue);
    let bars = bar_chart(&series, 320.0, 160.0);
    assert!(export_svg(&bars, 320.0, 160.0).contains("<path"));
}
```

## 测试与校验

```sh
cargo test -p apex-canvas --all-targets
cargo clippy -p apex-canvas --all-targets -- -D warnings
```

`tests/path.rs`、`tests/scene.rs`、`tests/transforms.rs`、`tests/svg.rs`、`tests/charts.rs`、`tests/v2_charts_families.rs`、`tests/domain5_diagram_mindmap_chart.rs` 覆盖几何、场景、图表族、PNG 内嵌 XML 与思维导图布局。

## 已知边界

- `tessellate_fill` 只处理单环简单闭合多边形，不支持带洞（even-odd 镂空）三角化；自交多边形可能提前退出。
- `CanvasScene::hit_test` 每次重新展平并变换路径，未建 AABB 加速结构，节点很多时应由宿主先做包围盒剪枝。
- `import_safe_svg_rects` 只识别 `<rect>`，忽略 `<path>`/`<circle>`/`transform`，导入节点标签为合成的 `svg-rect-N`。
- `MindMapDocument::compute_layout` 对 14 种布局只切换坐标公式，同层节点不做重叠消除；`export_svg` 固定输出矩形 + 文本，不区分 `MindNodeShape`。
- `TreemapItem` 的 `label`/`weight` 与 `SankeyFlow` 的值没有公开读取方法；`choropleth_map_chart` 忽略 `width`/`height` 入参，直接使用 `MapRegion::rect` 绝对坐标。
