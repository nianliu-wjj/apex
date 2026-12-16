//! Streaming Markdown parser, incremental line-mapped [`IncrementalDocument`], KaTeX-inspired
//! math box layout, flowchart diagram layout, and strict HTML/SVG/URL/asset-path sanitization.

mod ast;
mod diagram;
mod gfm_math_v3;
mod incremental;
mod math;
mod mermaid_math;
mod parser;
mod sanitize;
mod studio;

pub use ast::{Block, BlockUpdate, Inline};
pub use diagram::{
    DiagramEdge, DiagramGraph, DiagramNode, LayoutNode, layout_flowchart, parse_flowchart,
};
pub use gfm_math_v3::{
    DualMathOutput, GfmAlign, GfmBlock, MathAtomV2, MathStyleV2, parse_gfm_blocks, parse_math_v2,
    render_katex_mathml, render_math_html_and_mathml,
};
pub use incremental::{IncrementalDocument, SourceBlock, SyntaxDecoration};
pub use math::{MathAtom, MathBox, MathMetrics, layout_math};
pub use mermaid_math::{
    DiagramRegistry, MAX_MERMAID_EDGES, MAX_MERMAID_TEXT_SIZE, MathEngine, MathError, VList,
    render_mermaid_to_svg, sanitize_mermaid,
};
pub use parser::{StreamParser, parse_inlines, parse_markdown};
pub use sanitize::{
    AssetPathError, sanitize_html_label, sanitize_svg, sanitize_url, validate_local_asset_path,
};
pub use studio::{
    ECHO_SUPPRESSION_MS, MarkdownBudget, MarkdownViewMode, MarpDeck, PreviewEditPatch,
    SourceAnchor, SyncScrollMap, WikiEmbedResolution, WikiLink, apply_block_input_rule,
    export_single_file_html, parse_marp_slides, parse_wiki_links, resolve_wiki_embed,
};
