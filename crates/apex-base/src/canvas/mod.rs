//! Vector canvas, adaptive Bezier flattening, polygon tessellation, 2D transforms,
//! spatial hit testing, transactional undo/redo, chart builders, and sanitized SVG I/O.

mod charts;
mod charts_v2;
mod diagram_doc;
mod interactive_chart;
mod mindmap;
mod path;
mod scene;
mod svg;
mod svg_import;
mod svg_path;
mod to_paths;
mod transform;

pub use charts::{
    ChartSeries, area_chart, bar_chart, donut_chart, line_chart, pie_chart, scatter_chart,
    sparkline,
};
pub use charts_v2::{
    GanttTask, HeatmapCell, MapRegion, NetworkEdge, NetworkNode, SankeyFlow, TreemapItem,
    choropleth_map_chart, decimate_lttb, force_directed_layout, gantt_chart, heatmap_chart,
    network_graph_chart, sankey_chart, treemap_chart,
};
pub use diagram_doc::{
    DiagramCell, DiagramDocument, DiagramEdge, DiagramPage, EdgeRouting, GraphViewer, PortAnchor,
    embed_xml_in_png, extract_xml_from_png,
};
pub use interactive_chart::{
    ChartAxisTicks, ChartTooltip, DataHitPoint, InteractiveChart, LegendHitEntry,
};
pub use mindmap::{
    AssociationLine, CanvasViewport, MindMapDocument, MindMapLayout, MindNode, MindNodeShape,
    PlacedMindNode, PresentationSession,
};
pub use path::{
    FillRule, Path, PathPoint, PathVerb, Triangle, contains_point, flatten_path, tessellate_fill,
};
pub use scene::{CanvasNode, CanvasNodeId, CanvasScene, PaintStyle};
pub use svg::{export_svg, import_safe_svg_rects};
pub use svg_import::{ImportedSvg, import_svg};
pub use svg_path::{ParsedSvgPath, SvgPathDiagnostic, parse_fill_rule, parse_svg_path};
pub use to_paths::{
    CanvasToPaths, FlattenedShape, canvas_bounds, flatten_shapes, insert_into_scene, to_path_prims,
};
pub use transform::Transform2D;
