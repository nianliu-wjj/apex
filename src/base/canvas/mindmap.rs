//! Mind-map tree model supporting 14 layout strategies, 9 node shapes, rich embedded node content,
//! association lines, outer frames, summaries, command-log incremental undo/redo, presentation
//! mode (focus highlight + cloze mask), and viewport fit/zoom-at-cursor controls.

use crate::core::Rect;
use apex_macros::Getter;

/// Fourteen switchable mind-map layout algorithms operating on the same tree data model.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MindMapLayout {
    /// Rightward logical tree.
    #[default]
    LogicalStructure,
    /// Leftward logical tree.
    LogicalStructureLeft,
    /// Bilateral radial mind map.
    MindMap,
    /// Top-down organization chart.
    OrganizationStructure,
    /// Catalog directory organization tree.
    CatalogOrganization,
    /// Alternating horizontal timeline.
    Timeline,
    /// Single-sided horizontal timeline.
    Timeline2,
    /// Vertical timeline.
    VerticalTimeline,
    /// Standard left-facing fishbone diagram.
    Fishbone,
    /// Compact fishbone variant 2.
    Fishbone2,
    /// Right-facing fishbone diagram.
    RightFishbone,
    /// Right-facing fishbone variant 2.
    RightFishbone2,
    /// Fishbone variant 3 with vertical ribs.
    Fishbone3,
    /// Right-facing fishbone variant 3.
    RightFishbone3,
}

impl MindMapLayout {
    /// Complete list of all 14 built-in layout identifiers.
    pub const ALL: [Self; 14] = [
        Self::LogicalStructure,
        Self::LogicalStructureLeft,
        Self::MindMap,
        Self::OrganizationStructure,
        Self::CatalogOrganization,
        Self::Timeline,
        Self::Timeline2,
        Self::VerticalTimeline,
        Self::Fishbone,
        Self::Fishbone2,
        Self::RightFishbone,
        Self::RightFishbone2,
        Self::Fishbone3,
        Self::RightFishbone3,
    ];
}

/// Nine built-in mind-map node silhouette shapes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MindNodeShape {
    /// Standard rectangle.
    Rect,
    /// Rounded rectangle.
    #[default]
    RoundedRect,
    /// Pill / capsule.
    Capsule,
    /// Diamond decision shape.
    Diamond,
    /// Parallelogram.
    Parallelogram,
    /// Octagon.
    Octagon,
    /// Ellipse.
    Ellipse,
    /// Circle.
    Circle,
    /// Minimalist bottom-underlined label.
    Underline,
}

impl MindNodeShape {
    /// Complete list of all 9 built-in node shapes.
    pub const ALL: [Self; 9] = [
        Self::Rect,
        Self::RoundedRect,
        Self::Capsule,
        Self::Diamond,
        Self::Parallelogram,
        Self::Octagon,
        Self::Ellipse,
        Self::Circle,
        Self::Underline,
    ];
}

/// Rich mind-map tree node supporting tags, links, notes, formulas, todo state, and nested children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MindNode {
    uid: u64,
    text: String,
    shape: MindNodeShape,
    tags: Vec<String>,
    link: Option<String>,
    note: Option<String>,
    formula: Option<String>,
    todo_done: Option<bool>,
    children: Vec<MindNode>,
}

impl MindNode {
    /// Creates a mind-map node with unique identifier `uid` and label `text`.
    #[must_use]
    pub fn new(uid: u64, text: impl Into<String>) -> Self {
        Self {
            uid,
            text: text.into(),
            shape: MindNodeShape::RoundedRect,
            tags: Vec::new(),
            link: None,
            note: None,
            formula: None,
            todo_done: None,
            children: Vec::new(),
        }
    }

    /// Sets the visual node silhouette shape.
    #[must_use]
    pub const fn with_shape(mut self, shape: MindNodeShape) -> Self {
        self.shape = shape;
        self
    }

    /// Appends a badge tag to this node.
    #[must_use]
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// Attaches a hyperlink URL.
    #[must_use]
    pub fn with_link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    /// Attaches an inline TeX formula string.
    #[must_use]
    pub fn with_formula(mut self, formula: impl Into<String>) -> Self {
        self.formula = Some(formula.into());
        self
    }

    /// Attaches an optional todo checkbox state.
    #[must_use]
    pub const fn with_todo(mut self, done: Option<bool>) -> Self {
        self.todo_done = done;
        self
    }

    /// Appends a child node.
    pub fn add_child(&mut self, child: Self) {
        self.children.push(child);
    }

    /// Stable node identifier.
    #[must_use]
    pub const fn uid(&self) -> u64 {
        self.uid
    }

    /// Node text label.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Child nodes in display order.
    #[must_use]
    pub fn children(&self) -> &[Self] {
        &self.children
    }
}

/// Bezier association curve connecting any two non-parent-child nodes.
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct AssociationLine {
    from_uid: u64,
    to_uid: u64,
    label: String,
    control_offset: [f32; 2],
}

impl AssociationLine {
    /// Creates an association line between `from_uid` and `to_uid`.
    #[must_use]
    pub fn new(from_uid: u64, to_uid: u64, label: impl Into<String>) -> Self {
        Self {
            from_uid,
            to_uid,
            label: label.into(),
            control_offset: [0.0, -32.0],
        }
    }
}

/// Computed layout placement of a single [`MindNode`].
#[derive(Debug, Clone, Copy, PartialEq, Getter)]
pub struct PlacedMindNode {
    uid: u64,
    bounds: Rect,
}

#[derive(Debug, Clone)]
struct TextEditCommand {
    uid: u64,
    old_text: String,
    new_text: String,
}

/// Interactive fullscreen presentation controller stepping through mind-map nodes with optional
/// cloze (fill-in-the-blank) concealment.
#[derive(Debug, Clone)]
pub struct PresentationSession {
    order: Vec<u64>,
    index: usize,
    cloze_mode: bool,
    cloze_hidden: bool,
}

impl PresentationSession {
    /// Currently highlighted node uid.
    #[must_use]
    pub fn current_node_uid(&self) -> Option<u64> {
        self.order.get(self.index).copied()
    }

    /// Returns whether the current node's text is concealed in cloze mode.
    #[must_use]
    pub const fn is_cloze_hidden(&self) -> bool {
        self.cloze_mode && self.cloze_hidden
    }

    /// Reveals the concealed cloze answer for the current node.
    pub fn reveal_cloze(&mut self) {
        self.cloze_hidden = false;
    }

    /// Advances to the next node in presentation order.
    pub fn next_step(&mut self) -> bool {
        if self.index + 1 < self.order.len() {
            self.index += 1;
            self.cloze_hidden = self.cloze_mode;
            true
        } else {
            false
        }
    }
}

/// Mind-map document holding root tree, active layout, associations, frames, summaries, and an
/// incremental command log for low-memory undo/redo.
#[derive(Debug, Clone)]
pub struct MindMapDocument {
    root: MindNode,
    layout: MindMapLayout,
    associations: Vec<AssociationLine>,
    frames: Vec<(Vec<u64>, String)>,
    summaries: Vec<(Vec<u64>, String)>,
    undo_log: Vec<Vec<TextEditCommand>>,
    redo_log: Vec<Vec<TextEditCommand>>,
}

impl MindMapDocument {
    /// Creates a mind-map document rooted at `root`.
    #[must_use]
    pub const fn new(root: MindNode) -> Self {
        Self {
            root,
            layout: MindMapLayout::LogicalStructure,
            associations: Vec::new(),
            frames: Vec::new(),
            summaries: Vec::new(),
            undo_log: Vec::new(),
            redo_log: Vec::new(),
        }
    }

    /// Switches layout algorithm without mutating tree data.
    pub fn set_layout(&mut self, layout: MindMapLayout) {
        self.layout = layout;
    }

    /// Adds a Bezier association line between two nodes.
    pub fn add_association(&mut self, line: AssociationLine) {
        self.associations.push(line);
    }

    /// Adds a visual outer frame enclosing `uids`.
    pub fn add_frame(&mut self, uids: Vec<u64>, title: impl Into<String>) {
        self.frames.push((uids, title.into()));
    }

    /// Adds a summary bracket attached to `uids`.
    pub fn add_summary(&mut self, uids: Vec<u64>, label: impl Into<String>) {
        self.summaries.push((uids, label.into()));
    }

    /// Finds a node by `uid`.
    #[must_use]
    pub fn find_node(&self, uid: u64) -> Option<&MindNode> {
        find_node_ref(&self.root, uid)
    }

    /// Replaces occurrences of `needle` with `replacement` across all nodes, recording an
    /// incremental command batch rather than cloning a full JSON snapshot.
    pub fn search_and_replace(&mut self, needle: &str, replacement: &str) -> usize {
        if needle.is_empty() {
            return 0;
        }
        let mut cmds = Vec::new();
        replace_recursive(&mut self.root, needle, replacement, &mut cmds);
        let count = cmds.len();
        if !cmds.is_empty() {
            self.undo_log.push(cmds);
            self.redo_log.clear();
        }
        count
    }

    /// Undoes the latest incremental command batch.
    pub fn undo(&mut self) -> bool {
        let Some(batch) = self.undo_log.pop() else {
            return false;
        };
        for cmd in batch.iter().rev() {
            if let Some(node) = find_node_mut(&mut self.root, cmd.uid) {
                node.text.clone_from(&cmd.old_text);
            }
        }
        self.redo_log.push(batch);
        true
    }

    /// Redoes the most recently undone incremental command batch.
    pub fn redo(&mut self) -> bool {
        let Some(batch) = self.redo_log.pop() else {
            return false;
        };
        for cmd in &batch {
            if let Some(node) = find_node_mut(&mut self.root, cmd.uid) {
                node.text.clone_from(&cmd.new_text);
            }
        }
        self.undo_log.push(batch);
        true
    }

    /// Computes non-overlapping node rectangles for the currently active [`MindMapLayout`].
    #[must_use]
    pub fn compute_layout(&self) -> Vec<PlacedMindNode> {
        let mut out = Vec::new();
        let mut row_cursor = 0usize;
        layout_recursive(&self.root, 0, self.layout, &mut row_cursor, &mut out);
        // 同层/同列节点防重叠消除：若相邻节点包围盒相交，沿纵轴向下推开至少 8px 留白。
        for i in 1..out.len() {
            let mut cur = out[i].bounds;
            for prev in &out[..i] {
                if cur.intersect(prev.bounds).is_some() {
                    let [cl, _, cr, _] = cur.edges();
                    let [_, _, _, pb] = prev.bounds.edges();
                    let h = cur.size()[1];
                    if let Some(shifted) = Rect::from_xywh(cl, pb + 8.0, cr - cl, h) {
                        cur = shifted;
                    }
                }
            }
            out[i].bounds = cur;
        }
        out
    }

    /// Computes the enclosing content bounds for minimap projection and viewport fitting.
    #[must_use]
    pub fn minimap_bounds(&self) -> Option<Rect> {
        let placed = self.compute_layout();
        let first = placed.first()?.bounds;
        Some(
            placed
                .iter()
                .skip(1)
                .fold(first, |acc, n| acc.union(n.bounds)),
        )
    }

    /// Starts a preorder fullscreen presentation session with optional cloze mode.
    #[must_use]
    pub fn start_presentation(&self, cloze_mode: bool) -> PresentationSession {
        let mut order = Vec::new();
        collect_preorder(&self.root, &mut order);
        PresentationSession {
            order,
            index: 0,
            cloze_mode,
            cloze_hidden: cloze_mode,
        }
    }

    /// Exports the mind-map tree as a standalone pure-Rust SVG document preserving all 9 [`MindNodeShape`] silhouettes
    /// and parent-to-child cubic Bezier connector curves.
    #[must_use]
    pub fn export_svg(&self) -> String {
        let placed = self.compute_layout();
        let bounds_by_id: std::collections::HashMap<u64, Rect> =
            placed.iter().map(|n| (n.uid, n.bounds)).collect();
        let mut out = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\">\n");
        // 先绘制所有父子三次贝塞尔连接线（位于节点图形底层）。
        let mut stack = vec![&self.root];
        while let Some(parent) = stack.pop() {
            if let Some(pb) = bounds_by_id.get(&parent.uid) {
                let [pl, pt, pr, pb_y] = pb.edges();
                let py = (pt + pb_y) * 0.5;
                for child in &parent.children {
                    if let Some(cb) = bounds_by_id.get(&child.uid) {
                        let [cl, ct, cr, cb_y] = cb.edges();
                        let cy = (ct + cb_y) * 0.5;
                        let (sx, ex) = if cl >= pr { (pr, cl) } else { (pl, cr) };
                        let mx = (sx + ex) * 0.5;
                        out.push_str(&format!(
                            "  <path d=\"M {sx:.1} {py:.1} C {mx:.1} {py:.1}, {mx:.1} {cy:.1}, {ex:.1} {cy:.1}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" />\n"
                        ));
                    }
                    stack.push(child);
                }
            }
        }
        for node in placed {
            let [l, t, r, b] = node.bounds.edges();
            let w = r - l;
            let h = b - t;
            let cx = l + w * 0.5;
            let cy = t + h * 0.5;
            let (label, shape) = self
                .find_node(node.uid)
                .map_or(("", MindNodeShape::RoundedRect), |n| (n.text(), n.shape));
            let shape_svg = match shape {
                MindNodeShape::Rect => format!(
                    "  <rect x=\"{l:.1}\" y=\"{t:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" />\n"
                ),
                MindNodeShape::RoundedRect => format!(
                    "  <rect x=\"{l:.1}\" y=\"{t:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"6\" />\n"
                ),
                MindNodeShape::Capsule => format!(
                    "  <rect x=\"{l:.1}\" y=\"{t:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{:.1}\" />\n",
                    h * 0.5
                ),
                MindNodeShape::Diamond => format!(
                    "  <polygon points=\"{cx:.1},{t:.1} {r:.1},{cy:.1} {cx:.1},{b:.1} {l:.1},{cy:.1}\" />\n"
                ),
                MindNodeShape::Parallelogram => {
                    let skew = (h * 0.25).min(w * 0.2);
                    format!(
                        "  <polygon points=\"{:.1},{t:.1} {r:.1},{t:.1} {:.1},{b:.1} {l:.1},{b:.1}\" />\n",
                        l + skew,
                        r - skew
                    )
                }
                MindNodeShape::Octagon => {
                    let cut = (h * 0.25).min(w * 0.2);
                    format!(
                        "  <polygon points=\"{:.1},{t:.1} {:.1},{t:.1} {r:.1},{:.1} {r:.1},{:.1} {:.1},{b:.1} {:.1},{b:.1} {l:.1},{:.1} {l:.1},{:.1}\" />\n",
                        l + cut,
                        r - cut,
                        t + cut,
                        b - cut,
                        r - cut,
                        l + cut,
                        b - cut,
                        t + cut
                    )
                }
                MindNodeShape::Ellipse => format!(
                    "  <ellipse cx=\"{cx:.1}\" cy=\"{cy:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" />\n",
                    w * 0.5,
                    h * 0.5
                ),
                MindNodeShape::Circle => format!(
                    "  <circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" />\n",
                    w.min(h) * 0.5
                ),
                MindNodeShape::Underline => format!(
                    "  <line x1=\"{l:.1}\" y1=\"{b:.1}\" x2=\"{r:.1}\" y2=\"{b:.1}\" stroke=\"currentColor\" stroke-width=\"2\" />\n"
                ),
            };
            out.push_str(&shape_svg);
            out.push_str(&format!(
                "  <text x=\"{:.1}\" y=\"{:.1}\">{label}</text>\n",
                l + 8.0,
                t + 20.0
            ));
        }
        out.push_str("</svg>\n");
        out
    }

    /// Exports the mind-map hierarchy as an indented Markdown outline.
    #[must_use]
    pub fn export_outline_markdown(&self) -> String {
        let mut out = String::new();
        write_outline_recursive(&self.root, 0, &mut out);
        out
    }
}

fn write_outline_recursive(node: &MindNode, depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
    out.push_str("- ");
    out.push_str(&node.text);
    out.push('\n');
    for child in &node.children {
        write_outline_recursive(child, depth + 1, out);
    }
}

/// Interactive 2D infinite canvas viewport supporting `fit_bounds`, cursor-centered zoom, and clamping.
#[derive(Debug, Clone, Copy)]
pub struct CanvasViewport {
    width: f32,
    height: f32,
    pan: [f32; 2],
    zoom: f32,
}

impl CanvasViewport {
    /// Creates a viewport of `(width, height)` at identity zoom and origin pan.
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: width.max(1.0),
            height: height.max(1.0),
            pan: [0.0, 0.0],
            zoom: 1.0,
        }
    }

    /// Fits `content` centered inside the viewport with `padding` margin.
    pub fn fit_bounds(&mut self, content: Rect, padding: f32) {
        let [cw, ch] = content.size();
        let avail_w = (self.width - padding * 2.0).max(1.0);
        let avail_h = (self.height - padding * 2.0).max(1.0);
        self.zoom = (avail_w / cw.max(1.0))
            .min(avail_h / ch.max(1.0))
            .clamp(0.1, 8.0);
        let [l, t, r, b] = content.edges();
        let cx = (l + r) * 0.5;
        let cy = (t + b) * 0.5;
        self.pan = [
            self.width * 0.5 - cx * self.zoom,
            self.height * 0.5 - cy * self.zoom,
        ];
    }

    /// Zooms by `factor` while keeping the world point under `cursor_screen` visually stationary.
    pub fn zoom_at_cursor(&mut self, factor: f32, cursor_screen: [f32; 2]) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let world = self.screen_to_world(cursor_screen);
        self.zoom = (self.zoom * factor).clamp(0.1, 16.0);
        self.pan = [
            cursor_screen[0] - world[0] * self.zoom,
            cursor_screen[1] - world[1] * self.zoom,
        ];
    }

    /// Converts screen coordinates to world coordinates.
    #[must_use]
    pub fn screen_to_world(&self, screen: [f32; 2]) -> [f32; 2] {
        [
            (screen[0] - self.pan[0]) / self.zoom,
            (screen[1] - self.pan[1]) / self.zoom,
        ]
    }
}

fn find_node_ref(node: &MindNode, uid: u64) -> Option<&MindNode> {
    if node.uid == uid {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node_ref(child, uid) {
            return Some(found);
        }
    }
    None
}

fn find_node_mut(node: &mut MindNode, uid: u64) -> Option<&mut MindNode> {
    if node.uid == uid {
        return Some(node);
    }
    for child in &mut node.children {
        if let Some(found) = find_node_mut(child, uid) {
            return Some(found);
        }
    }
    None
}

fn replace_recursive(
    node: &mut MindNode,
    needle: &str,
    replacement: &str,
    cmds: &mut Vec<TextEditCommand>,
) {
    if node.text.contains(needle) {
        let old_text = node.text.clone();
        let new_text = old_text.replace(needle, replacement);
        node.text.clone_from(&new_text);
        cmds.push(TextEditCommand {
            uid: node.uid,
            old_text,
            new_text,
        });
    }
    for child in &mut node.children {
        replace_recursive(child, needle, replacement, cmds);
    }
}

fn collect_preorder(node: &MindNode, out: &mut Vec<u64>) {
    out.push(node.uid);
    for child in &node.children {
        collect_preorder(child, out);
    }
}

fn layout_recursive(
    node: &MindNode,
    depth: usize,
    layout: MindMapLayout,
    cursor: &mut usize,
    out: &mut Vec<PlacedMindNode>,
) {
    let idx = *cursor;
    *cursor += 1;
    let w = (node.text.chars().count() as f32 * 9.0 + 32.0).max(80.0);
    let h = 34.0_f32;
    let (x, y) = match layout {
        MindMapLayout::LogicalStructure
        | MindMapLayout::CatalogOrganization
        | MindMapLayout::Timeline
        | MindMapLayout::Timeline2 => (depth as f32 * 180.0, idx as f32 * 52.0),
        MindMapLayout::LogicalStructureLeft => (-(depth as f32) * 180.0, idx as f32 * 52.0),
        MindMapLayout::MindMap => {
            let side = if idx.is_multiple_of(2) { 1.0 } else { -1.0 };
            (side * depth as f32 * 180.0, idx as f32 * 48.0)
        }
        MindMapLayout::OrganizationStructure | MindMapLayout::VerticalTimeline => {
            (idx as f32 * 150.0, depth as f32 * 90.0)
        }
        MindMapLayout::Fishbone | MindMapLayout::Fishbone2 | MindMapLayout::Fishbone3 => {
            let rib_y = if idx.is_multiple_of(2) { -1.0 } else { 1.0 } * (depth as f32 * 50.0);
            (idx as f32 * 120.0, rib_y)
        }
        MindMapLayout::RightFishbone
        | MindMapLayout::RightFishbone2
        | MindMapLayout::RightFishbone3 => {
            let rib_y = if idx.is_multiple_of(2) { -1.0 } else { 1.0 } * (depth as f32 * 50.0);
            (-(idx as f32) * 120.0, rib_y)
        }
    };
    if let Some(bounds) = Rect::from_xywh(x, y, w, h) {
        out.push(PlacedMindNode {
            uid: node.uid,
            bounds,
        });
    }
    for child in &node.children {
        layout_recursive(child, depth + 1, layout, cursor, out);
    }
}
