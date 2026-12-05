//! Vector canvas, adaptive Bezier flattening, polygon tessellation, 2D transforms,
//! spatial hit testing, transactional undo/redo, chart builders, and sanitized SVG I/O.

mod charts;
mod path;
mod scene;
mod svg;
mod transform;

pub use charts::{
    ChartSeries, area_chart, bar_chart, donut_chart, line_chart, pie_chart, scatter_chart,
    sparkline,
};
pub use path::{
    FillRule, Path, PathPoint, PathVerb, Triangle, contains_point, flatten_path, tessellate_fill,
};
pub use scene::{CanvasNode, CanvasNodeId, CanvasScene, PaintStyle};
pub use svg::{export_svg, import_safe_svg_rects};
pub use transform::Transform2D;
