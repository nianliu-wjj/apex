# apex-canvas

Apex 的 2D 矢量画布、曲线展平与三角化、空间命中测试、事务撤销/重做、图表原语与安全 SVG 导入/导出内核。

## 模块职责

- **矢量路径与几何（`Path` / `flatten_path` / `tessellate_fill` / `contains_point`）**：支持 `MoveTo`/`LineTo`/`QuadTo`/`CubicTo`/`Close` 自适应 de Casteljau 贝塞尔细分、Ear-Clipping 三角化以及 NonZero / EvenOdd 命中测试。
- **2D 仿射变换（`Transform2D`）**：支持平移、缩放、旋转及矩阵组合。
- **保留式矢量场景（`CanvasScene`）**：按逆绘制序命中测试、增量代际计数以及原子化 `undo` / `redo` 事务历史。
- **数据可视化原语（`bar_chart` / `line_chart` / `pie_chart`）**：直接产出可交互、可导出的矢量场景图。
- **安全 SVG I/O（`export_svg` / `import_safe_svg_rects`）**：导出标准 SVG 1.1，导入外部 SVG 前强制经由 `apex-markdown::sanitize_svg` 消毒。

## 快速使用

```rust
use apex_canvas::{ChartSeries, bar_chart, export_svg};
use apex_core::Color;

let series = ChartSeries::new("usage", vec![12.0, 48.0, 96.0], Color::rgb(35, 108, 198).into());
let scene = bar_chart(&series, 320.0, 160.0);
let svg = export_svg(&scene, 320.0, 160.0);
assert!(svg.contains("<svg"));
```

## 测试验证

```sh
cargo test -p apex-canvas --all-targets --all-features
cargo clippy -p apex-canvas --all-targets --all-features -- -D warnings
```
