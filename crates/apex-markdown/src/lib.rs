//! Streaming Markdown parser, KaTeX-inspired math box layout, flowchart diagram layout,
//! and strict HTML/SVG/URL sanitization for Apex.

mod ast;
mod diagram;
mod math;
mod parser;
mod sanitize;

pub use ast::{Block, BlockUpdate, Inline};
pub use diagram::{
    DiagramEdge, DiagramGraph, DiagramNode, LayoutNode, layout_flowchart, parse_flowchart,
};
pub use math::{MathAtom, MathBox, MathMetrics, layout_math};
pub use parser::{StreamParser, parse_inlines, parse_markdown};
pub use sanitize::{sanitize_html_label, sanitize_svg, sanitize_url};
