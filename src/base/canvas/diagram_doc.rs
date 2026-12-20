//! Multi-page diagram document model (cells, ports, edges, styles), transactional atomic
//! undo/redo, port/perimeter orthogonal routing, cell->edge incremental invalidation,
//! PNG `tEXt` embedded editable XML round-tripping, and read-only `GraphViewer`.

use std::fmt::Write as _;

use crate::core::Rect;
use apex_macros::Getter;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const MXFILE_TEXT_KEY: &str = "mxfile";

/// Normalized `[0..1, 0..1]` port anchor attached to a [`DiagramCell`].
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct PortAnchor {
    name: String,
    u: f32,
    v: f32,
}

impl PortAnchor {
    /// Creates a port anchor at normalized coordinates `(u, v)` clamped to `0.0..=1.0`.
    #[must_use]
    pub fn new(name: impl Into<String>, u: f32, v: f32) -> Self {
        Self {
            name: name.into(),
            u: if u.is_finite() {
                u.clamp(0.0, 1.0)
            } else {
                0.5
            },
            v: if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.5
            },
        }
    }

    /// Resolves this port to world coordinates on `cell_bounds`.
    #[must_use]
    pub fn world_point(&self, cell_bounds: Rect) -> [f32; 2] {
        let [l, t, r, b] = cell_bounds.edges();
        [l + (r - l) * self.u, t + (b - t) * self.v]
    }
}

/// Visual node inside a [`DiagramPage`].
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct DiagramCell {
    id: u64,
    label: String,
    bounds: Rect,
    ports: Vec<PortAnchor>,
    style: String,
}

impl DiagramCell {
    /// Creates a diagram cell with logical geometry `bounds`.
    #[must_use]
    pub fn new(id: u64, label: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            label: label.into(),
            bounds,
            ports: Vec::new(),
            style: String::from("rounded=1;whiteSpace=wrap;"),
        }
    }

    /// Attaches a named [`PortAnchor`] to this cell.
    #[must_use]
    pub fn with_port(mut self, port: PortAnchor) -> Self {
        self.ports.push(port);
        self
    }

    /// Replaces the raw style string.
    #[must_use]
    pub fn with_style(mut self, style: impl Into<String>) -> Self {
        self.style = style.into();
        self
    }

    /// Finds a port anchor by name.
    #[must_use]
    pub fn port(&self, name: &str) -> Option<&PortAnchor> {
        self.ports.iter().find(|p| p.name == name)
    }
}

/// Edge geometry routing algorithm.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum EdgeRouting {
    /// Direct straight line connecting perimeter/port intersections.
    Straight,
    /// Axis-aligned horizontal/vertical orthogonal polyline routing.
    #[default]
    Orthogonal,
    /// Multi-segment routed polyline through explicit waypoints.
    Polyline,
}

/// Directed edge connecting two [`DiagramCell`] endpoints.
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct DiagramEdge {
    id: u64,
    source_cell: u64,
    target_cell: u64,
    source_port: Option<String>,
    target_port: Option<String>,
    routing: EdgeRouting,
}

impl DiagramEdge {
    /// Creates an edge connecting `source_cell` to `target_cell`.
    #[must_use]
    pub const fn new(id: u64, source_cell: u64, target_cell: u64) -> Self {
        Self {
            id,
            source_cell,
            target_cell,
            source_port: None,
            target_port: None,
            routing: EdgeRouting::Orthogonal,
        }
    }

    /// Pins explicit source and target port names on the endpoint cells.
    #[must_use]
    pub fn with_ports(
        mut self,
        source_port: impl Into<String>,
        target_port: impl Into<String>,
    ) -> Self {
        self.source_port = Some(source_port.into());
        self.target_port = Some(target_port.into());
        self
    }

    /// Sets edge routing strategy.
    #[must_use]
    pub const fn with_routing(mut self, routing: EdgeRouting) -> Self {
        self.routing = routing;
        self
    }
}

/// Single page inside a multi-page [`DiagramDocument`].
#[derive(Debug, Clone, PartialEq)]
pub struct DiagramPage {
    id: usize,
    name: String,
    cells: Vec<DiagramCell>,
    edges: Vec<DiagramEdge>,
    zoom: f32,
    pan: [f32; 2],
}

impl DiagramPage {
    fn new(id: usize, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            cells: Vec::new(),
            edges: Vec::new(),
            zoom: 1.0,
            pan: [0.0, 0.0],
        }
    }

    /// Page numeric index.
    #[must_use]
    pub const fn id(&self) -> usize {
        self.id
    }

    /// Display page name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// All cells on this page.
    #[must_use]
    pub fn cells(&self) -> &[DiagramCell] {
        &self.cells
    }

    /// All edges on this page.
    #[must_use]
    pub fn edges(&self) -> &[DiagramEdge] {
        &self.edges
    }

    /// Per-page viewport zoom.
    #[must_use]
    pub const fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Per-page viewport pan offset.
    #[must_use]
    pub const fn pan(&self) -> [f32; 2] {
        self.pan
    }
}

#[derive(Debug, Clone)]
enum DiagramOp {
    AddCell { page: usize, cell: DiagramCell },
    AddEdge { page: usize, edge: DiagramEdge },
}

/// Multi-page vector diagram document with transactional atomic undo/redo, port/perimeter routing,
/// and cell->edge incremental invalidation.
#[derive(Debug, Clone)]
pub struct DiagramDocument {
    pages: Vec<DiagramPage>,
    active_page: usize,
    pending_tx: Option<Vec<DiagramOp>>,
    undo_stack: Vec<Vec<DiagramOp>>,
    redo_stack: Vec<Vec<DiagramOp>>,
}

impl DiagramDocument {
    /// Creates a diagram document with one initial page named `first_page_name`.
    #[must_use]
    pub fn new(first_page_name: impl Into<String>) -> Self {
        Self {
            pages: vec![DiagramPage::new(0, first_page_name)],
            active_page: 0,
            pending_tx: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Appends a new page and returns its index.
    pub fn add_page(&mut self, name: impl Into<String>) -> usize {
        let id = self.pages.len();
        self.pages.push(DiagramPage::new(id, name));
        id
    }

    /// Renames page `page_index`.
    pub fn rename_page(&mut self, page_index: usize, name: impl Into<String>) {
        if let Some(page) = self.pages.get_mut(page_index) {
            page.name = name.into();
        }
    }

    /// Switches the active page index if in bounds.
    pub fn select_page(&mut self, page_index: usize) -> bool {
        if page_index < self.pages.len() {
            self.active_page = page_index;
            true
        } else {
            false
        }
    }

    /// All document pages.
    #[must_use]
    pub fn pages(&self) -> &[DiagramPage] {
        &self.pages
    }

    /// Currently active page.
    #[must_use]
    pub fn active_page(&self) -> &DiagramPage {
        &self.pages[self.active_page]
    }

    /// Begins grouping subsequent edits into a single atomic undo transaction.
    pub fn begin_transaction(&mut self) {
        if self.pending_tx.is_none() {
            self.pending_tx = Some(Vec::new());
        }
    }

    /// Commits the open transaction onto the undo stack and clears redo history.
    pub fn commit_transaction(&mut self) {
        if let Some(ops) = self.pending_tx.take()
            && !ops.is_empty()
        {
            self.undo_stack.push(ops);
            self.redo_stack.clear();
        }
    }

    /// Inserts `cell` into the active page and returns its id.
    pub fn add_cell(&mut self, cell: DiagramCell) -> u64 {
        let id = cell.id;
        let page = self.active_page;
        self.pages[page].cells.push(cell.clone());
        self.record_op(DiagramOp::AddCell { page, cell });
        id
    }

    /// Inserts `edge` into the active page and returns its id.
    pub fn add_edge(&mut self, edge: DiagramEdge) -> u64 {
        let id = edge.id;
        let page = self.active_page;
        self.pages[page].edges.push(edge.clone());
        self.record_op(DiagramOp::AddEdge { page, edge });
        id
    }

    fn record_op(&mut self, op: DiagramOp) {
        if let Some(tx) = &mut self.pending_tx {
            tx.push(op);
        } else {
            self.undo_stack.push(vec![op]);
            self.redo_stack.clear();
        }
    }

    /// Atomically undoes the latest committed transaction group.
    pub fn undo(&mut self) -> bool {
        let Some(tx) = self.undo_stack.pop() else {
            return false;
        };
        for op in tx.iter().rev() {
            match op {
                DiagramOp::AddCell { page, cell } => {
                    if let Some(p) = self.pages.get_mut(*page) {
                        p.cells.retain(|c| c.id != cell.id);
                    }
                }
                DiagramOp::AddEdge { page, edge } => {
                    if let Some(p) = self.pages.get_mut(*page) {
                        p.edges.retain(|e| e.id != edge.id);
                    }
                }
            }
        }
        self.redo_stack.push(tx);
        true
    }

    /// Atomically redoes the most recently undone transaction group.
    pub fn redo(&mut self) -> bool {
        let Some(tx) = self.redo_stack.pop() else {
            return false;
        };
        for op in &tx {
            match op {
                DiagramOp::AddCell { page, cell } => {
                    if let Some(p) = self.pages.get_mut(*page) {
                        p.cells.push(cell.clone());
                    }
                }
                DiagramOp::AddEdge { page, edge } => {
                    if let Some(p) = self.pages.get_mut(*page) {
                        p.edges.push(edge.clone());
                    }
                }
            }
        }
        self.undo_stack.push(tx);
        true
    }

    /// Computes port/perimeter anchored waypoints for `edge_id` on the active page.
    #[must_use]
    pub fn route_edge(&self, edge_id: u64) -> Option<Vec<[f32; 2]>> {
        let page = self.active_page();
        let edge = page.edges.iter().find(|e| e.id == edge_id)?;
        let src = page.cells.iter().find(|c| c.id == edge.source_cell)?;
        let dst = page.cells.iter().find(|c| c.id == edge.target_cell)?;

        let dst_center = rect_center(dst.bounds);
        let src_center = rect_center(src.bounds);
        let p0 = edge
            .source_port
            .as_deref()
            .and_then(|name| src.port(name))
            .map_or_else(
                || perimeter_intersection(src.bounds, dst_center),
                |p| p.world_point(src.bounds),
            );
        let p1 = edge
            .target_port
            .as_deref()
            .and_then(|name| dst.port(name))
            .map_or_else(
                || perimeter_intersection(dst.bounds, src_center),
                |p| p.world_point(dst.bounds),
            );

        match edge.routing {
            EdgeRouting::Straight => Some(vec![p0, p1]),
            EdgeRouting::Orthogonal | EdgeRouting::Polyline => {
                // 采用中点垂直过渡折线保证每段严格水平/垂直正交，兼容端口连接。
                let mid_x = (p0[0] + p1[0]) * 0.5;
                Some(vec![p0, [mid_x, p0[1]], [mid_x, p1[1]], p1])
            }
        }
    }

    /// Single-pass graph-level invalidation: changing `cell_id` invalidates that cell and every
    /// incident edge connected to it, leaving unrelated cells/edges untouched.
    #[must_use]
    pub fn invalidate_cell(&self, cell_id: u64) -> Vec<u64> {
        let mut affected = vec![cell_id];
        for edge in &self.active_page().edges {
            if edge.source_cell == cell_id || edge.target_cell == cell_id {
                affected.push(edge.id);
            }
        }
        affected
    }

    /// Serializes all pages, cells, and edges into an editable `mxfile`-style XML document.
    #[must_use]
    pub fn to_xml(&self) -> String {
        let mut xml = String::from("<mxfile>\n");
        for page in &self.pages {
            let _ = writeln!(
                xml,
                "  <diagram id=\"{}\" name=\"{}\">",
                page.id,
                escape_xml(&page.name)
            );
            for cell in &page.cells {
                let [l, t, r, b] = cell.bounds.edges();
                let _ = writeln!(
                    xml,
                    "    <mxCell id=\"{}\" value=\"{}\" x=\"{:.1}\" y=\"{:.1}\" w=\"{:.1}\" h=\"{:.1}\" />",
                    cell.id,
                    escape_xml(&cell.label),
                    l,
                    t,
                    r - l,
                    b - t
                );
            }
            for edge in &page.edges {
                let _ = writeln!(
                    xml,
                    "    <mxEdge id=\"{}\" source=\"{}\" target=\"{}\" />",
                    edge.id, edge.source_cell, edge.target_cell
                );
            }
            xml.push_str("  </diagram>\n");
        }
        xml.push_str("</mxfile>\n");
        xml
    }
}

/// Read-only projection of a [`DiagramDocument`] exposing summary metrics and screen-reader
/// accessible descriptions.
#[derive(Debug, Clone)]
pub struct GraphViewer {
    page_name: String,
    cell_labels: Vec<String>,
    edge_count: usize,
}

impl GraphViewer {
    /// Builds a read-only viewer snapshot from the active page of `doc`.
    #[must_use]
    pub fn from_document(doc: &DiagramDocument) -> Self {
        let page = doc.active_page();
        Self {
            page_name: page.name.clone(),
            cell_labels: page.cells.iter().map(|c| c.label.clone()).collect(),
            edge_count: page.edges.len(),
        }
    }

    /// Number of cells visible in this read-only view.
    #[must_use]
    pub fn cell_count(&self) -> usize {
        self.cell_labels.len()
    }

    /// Accessible plain-language diagram summary for screen readers and live regions.
    #[must_use]
    pub fn accessible_description(&self) -> String {
        format!(
            "Diagram '{}': {} nodes ({}), {} edges",
            self.page_name,
            self.cell_labels.len(),
            self.cell_labels.join(", "),
            self.edge_count
        )
    }
}

/// Embeds editable diagram XML inside a PNG byte stream as a standard `tEXt` chunk (`mxfile\0<xml>`)
/// immediately before `IEND`, enabling "open PNG image and continue editing" workflows.
///
/// # Errors
/// Returns an error if `png_bytes` does not start with the 8-byte PNG signature or lacks `IEND`.
pub fn embed_xml_in_png(png_bytes: &[u8], xml: &str) -> Result<Vec<u8>, String> {
    if png_bytes.len() < 8 || &png_bytes[..8] != PNG_SIGNATURE {
        return Err(String::from("invalid PNG signature"));
    }
    let mut offset = 8usize;
    while offset + 12 <= png_bytes.len() {
        let len = u32::from_be_bytes([
            png_bytes[offset],
            png_bytes[offset + 1],
            png_bytes[offset + 2],
            png_bytes[offset + 3],
        ]) as usize;
        let kind = &png_bytes[offset + 4..offset + 8];
        let chunk_end = offset
            .checked_add(12)
            .and_then(|v| v.checked_add(len))
            .ok_or_else(|| String::from("corrupt PNG chunk length"))?;
        if chunk_end > png_bytes.len() {
            return Err(String::from("truncated PNG chunk"));
        }
        if kind == b"IEND" {
            let mut out = Vec::with_capacity(png_bytes.len() + xml.len() + 32);
            out.extend_from_slice(&png_bytes[..offset]);
            let mut payload = Vec::with_capacity(MXFILE_TEXT_KEY.len() + 1 + xml.len());
            payload.extend_from_slice(MXFILE_TEXT_KEY.as_bytes());
            payload.push(0);
            payload.extend_from_slice(xml.as_bytes());
            write_png_chunk(&mut out, *b"tEXt", &payload);
            out.extend_from_slice(&png_bytes[offset..]);
            return Ok(out);
        }
        offset = chunk_end;
    }
    Err(String::from("PNG stream missing IEND chunk"))
}

/// Extracts editable diagram XML from a PNG stream previously produced by [`embed_xml_in_png`].
///
/// # Errors
/// Returns an error if the PNG stream is malformed or carries no `mxfile` `tEXt` chunk.
pub fn extract_xml_from_png(png_bytes: &[u8]) -> Result<String, String> {
    if png_bytes.len() < 8 || &png_bytes[..8] != PNG_SIGNATURE {
        return Err(String::from("invalid PNG signature"));
    }
    let mut offset = 8usize;
    while offset + 12 <= png_bytes.len() {
        let len = u32::from_be_bytes([
            png_bytes[offset],
            png_bytes[offset + 1],
            png_bytes[offset + 2],
            png_bytes[offset + 3],
        ]) as usize;
        let kind = &png_bytes[offset + 4..offset + 8];
        let data_start = offset + 8;
        let data_end = data_start
            .checked_add(len)
            .ok_or_else(|| String::from("corrupt PNG chunk length"))?;
        let chunk_end = data_end
            .checked_add(4)
            .ok_or_else(|| String::from("corrupt PNG chunk CRC"))?;
        if chunk_end > png_bytes.len() {
            return Err(String::from("truncated PNG chunk"));
        }
        if kind == b"tEXt" {
            let data = &png_bytes[data_start..data_end];
            if let Some(nul) = data.iter().position(|&b| b == 0)
                && &data[..nul] == MXFILE_TEXT_KEY.as_bytes()
            {
                return String::from_utf8(data[nul + 1..].to_vec())
                    .map_err(|_| String::from("embedded mxfile payload is not valid UTF-8"));
            }
        }
        offset = chunk_end;
    }
    Err(String::from("no embedded mxfile XML chunk found in PNG"))
}

fn rect_center(rect: Rect) -> [f32; 2] {
    let [l, t, r, b] = rect.edges();
    [(l + r) * 0.5, (t + b) * 0.5]
}

fn perimeter_intersection(rect: Rect, toward: [f32; 2]) -> [f32; 2] {
    let [l, t, r, b] = rect.edges();
    let cx = (l + r) * 0.5;
    let cy = (t + b) * 0.5;
    let dx = toward[0] - cx;
    let dy = toward[1] - cy;
    if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
        return [cx, cy];
    }
    let hw = (r - l) * 0.5;
    let hh = (b - t) * 0.5;
    let scale = (dx.abs() / hw.max(1e-4)).max(dy.abs() / hh.max(1e-4));
    [cx + dx / scale, cy + dy / scale]
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn write_png_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let mut crc: u32 = 0xffff_ffff;
    for &b in kind.iter().chain(data.iter()) {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    out.extend_from_slice(&(!crc).to_be_bytes());
}
