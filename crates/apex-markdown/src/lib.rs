//! Streaming Markdown parser, incremental line-mapped [`IncrementalDocument`], KaTeX-inspired
//! math box layout, flowchart diagram layout, and strict HTML/SVG/URL/asset-path sanitization.

mod ast;
mod diagram;
mod incremental;
mod math;
mod parser;
mod sanitize;

pub use ast::{Block, BlockUpdate, Inline};
pub use diagram::{
    DiagramEdge, DiagramGraph, DiagramNode, LayoutNode, layout_flowchart, parse_flowchart,
};
pub use incremental::{IncrementalDocument, SourceBlock, SyntaxDecoration};
pub use math::{MathAtom, MathBox, MathMetrics, layout_math};
pub use parser::{StreamParser, parse_inlines, parse_markdown};
pub use sanitize::{
    AssetPathError, sanitize_html_label, sanitize_svg, sanitize_url, validate_local_asset_path,
};
