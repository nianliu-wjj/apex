//! Mermaid-style flowchart parser and layered DAG layout without DOM `getBBox`.

use std::collections::{BTreeMap, VecDeque};

use crate::markdown::sanitize::sanitize_html_label;

/// Node inside a parsed flowchart diagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramNode {
    id: String,
    label: String,
}

impl DiagramNode {
    /// Node identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Sanitized human-readable label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
}

/// Directed edge between two diagram nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramEdge {
    from: String,
    to: String,
}

impl DiagramEdge {
    /// Source node id.
    #[must_use]
    pub fn from(&self) -> &str {
        &self.from
    }

    /// Destination node id.
    #[must_use]
    pub fn to(&self) -> &str {
        &self.to
    }
}

/// Parsed flowchart graph.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DiagramGraph {
    nodes: BTreeMap<String, DiagramNode>,
    edges: Vec<DiagramEdge>,
}

impl DiagramGraph {
    /// Returns all nodes ordered by id.
    #[must_use]
    pub const fn nodes(&self) -> &BTreeMap<String, DiagramNode> {
        &self.nodes
    }

    /// Returns all directed edges in declaration order.
    #[must_use]
    pub fn edges(&self) -> &[DiagramEdge] {
        &self.edges
    }
}

/// Positioned node produced by [`layout_flowchart`].
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutNode {
    id: String,
    label: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    layer: usize,
}

impl LayoutNode {
    /// Node identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Sanitized label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Top-left logical X coordinate.
    #[must_use]
    pub const fn x(&self) -> f32 {
        self.x
    }

    /// Top-left logical Y coordinate.
    #[must_use]
    pub const fn y(&self) -> f32 {
        self.y
    }

    /// Box width in logical pixels.
    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    /// Box height in logical pixels.
    #[must_use]
    pub const fn height(&self) -> f32 {
        self.height
    }

    /// Assigned topological rank layer.
    #[must_use]
    pub const fn layer(&self) -> usize {
        self.layer
    }
}

/// Parses a subset of Mermaid flowchart syntax (`A[Start] --> B[End]`) with sanitized labels.
#[must_use]
pub fn parse_flowchart(source: &str) -> DiagramGraph {
    let mut graph = DiagramGraph::default();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("flowchart")
            || trimmed.starts_with("graph")
            || trimmed.starts_with("%%")
        {
            continue;
        }
        if let Some((lhs, rhs)) = trimmed.split_once("-->") {
            let from = register_node(&mut graph, lhs.trim());
            let to = register_node(&mut graph, rhs.trim());
            if !from.is_empty() && !to.is_empty() {
                graph.edges.push(DiagramEdge { from, to });
            }
        }
    }
    graph
}

fn register_node(graph: &mut DiagramGraph, spec: &str) -> String {
    let (id, raw_label) = if let Some((id_part, rest)) = spec.split_once('[') {
        let label = rest.trim_end_matches(']');
        (id_part.trim(), label)
    } else {
        (spec.trim(), spec.trim())
    };
    if id.is_empty() {
        return String::new();
    }
    let clean_label = sanitize_html_label(raw_label);
    graph
        .nodes
        .entry(id.to_owned())
        .or_insert_with(|| DiagramNode {
            id: id.to_owned(),
            label: clean_label,
        });
    id.to_owned()
}

/// Computes deterministic layered positions using font-proportional box metrics (zero DOM dependency).
#[must_use]
pub fn layout_flowchart(graph: &DiagramGraph, char_width: f32, row_gap: f32) -> Vec<LayoutNode> {
    let mut indegree: BTreeMap<&str, usize> = graph.nodes.keys().map(|k| (k.as_str(), 0)).collect();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for edge in &graph.edges {
        if let Some(count) = indegree.get_mut(edge.to.as_str()) {
            *count += 1;
        }
        adj.entry(edge.from.as_str())
            .or_default()
            .push(edge.to.as_str());
    }

    let mut layer_of: BTreeMap<&str, usize> = BTreeMap::new();
    let mut queue: VecDeque<&str> = indegree
        .iter()
        .filter_map(|(&id, &deg)| (deg == 0).then_some(id))
        .collect();
    for &id in &queue {
        layer_of.insert(id, 0);
    }

    while let Some(curr) = queue.pop_front() {
        let curr_layer = layer_of.get(curr).copied().unwrap_or(0);
        if let Some(neighbors) = adj.get(curr) {
            for &next in neighbors {
                let candidate = curr_layer + 1;
                let entry = layer_of.entry(next).or_insert(0);
                if candidate > *entry {
                    *entry = candidate;
                }
                if let Some(deg) = indegree.get_mut(next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(next);
                    }
                }
            }
        }
    }

    let mut by_layer: BTreeMap<usize, Vec<&DiagramNode>> = BTreeMap::new();
    for node in graph.nodes.values() {
        let layer = layer_of.get(node.id.as_str()).copied().unwrap_or(0);
        by_layer.entry(layer).or_default().push(node);
    }

    let mut positioned = Vec::with_capacity(graph.nodes.len());
    let cw = char_width.clamp(5.0, 24.0);
    let node_h = 36.0;
    let gap_y = row_gap.max(16.0);
    for (layer, nodes) in by_layer {
        let mut cursor_x = 16.0;
        let y = 16.0 + layer as f32 * (node_h + gap_y);
        for node in nodes {
            let width = (node.label.chars().count().max(4) as f32 * cw + 24.0).max(72.0);
            positioned.push(LayoutNode {
                id: node.id.clone(),
                label: node.label.clone(),
                x: cursor_x,
                y,
                width,
                height: node_h,
                layer,
            });
            cursor_x += width + 24.0;
        }
    }
    positioned
}
