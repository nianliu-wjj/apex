//! Inspector snapshot types capturing retained UI nodes, paint order, frame stats, and caches.

use std::fmt::Write as _;

use apex::components::{Role, Ui};
use apex::core::{NodeId, Point, Rect};
use apex::runtime::FrameStats;
use apex::scene::{Primitive, Scene};

/// Diagnostic record for one mounted UI node.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeSnapshot {
    id: NodeId,
    role: Role,
    label: Option<String>,
    bounds: Option<Rect>,
    depth: usize,
    children_count: usize,
}

impl NodeSnapshot {
    /// Mounted node id.
    #[must_use]
    pub const fn id(&self) -> NodeId {
        self.id
    }

    /// Semantic role.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    /// Visible label if any.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Logical layout box.
    #[must_use]
    pub const fn bounds(&self) -> Option<Rect> {
        self.bounds
    }

    /// Nesting depth in the UI tree.
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.depth
    }

    /// Direct child count.
    #[must_use]
    pub const fn children_count(&self) -> usize {
        self.children_count
    }
}

/// One emitted draw command in exact painter's order.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintOrderEntry {
    order: usize,
    node_id: NodeId,
    layer: i32,
    bounds: Rect,
    clipped: bool,
}

impl PaintOrderEntry {
    /// Zero-based draw order index.
    #[must_use]
    pub const fn order(&self) -> usize {
        self.order
    }

    /// Originating scene node id.
    #[must_use]
    pub const fn node_id(&self) -> NodeId {
        self.node_id
    }

    /// Paint layer.
    #[must_use]
    pub const fn layer(&self) -> i32 {
        self.layer
    }

    /// Logical draw bounds.
    #[must_use]
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Whether an active clip rect constrained this draw.
    #[must_use]
    pub const fn is_clipped(&self) -> bool {
        self.clipped
    }
}

/// Aggregated cache hit/miss budget summary surfaced in the Inspector.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CacheSummary {
    shaping_hits: u64,
    shaping_misses: u64,
    glyph_hits: u64,
    glyph_misses: u64,
    gpu_texture_bytes: u64,
}

impl CacheSummary {
    /// Constructs a cache telemetry record.
    #[must_use]
    pub const fn new(
        shaping_hits: u64,
        shaping_misses: u64,
        glyph_hits: u64,
        glyph_misses: u64,
        gpu_texture_bytes: u64,
    ) -> Self {
        Self {
            shaping_hits,
            shaping_misses,
            glyph_hits,
            glyph_misses,
            gpu_texture_bytes,
        }
    }

    /// Text shaping cache hit ratio in `0.0..=1.0`.
    #[must_use]
    pub fn shaping_hit_rate(self) -> f64 {
        let total = self.shaping_hits + self.shaping_misses;
        if total == 0 {
            1.0
        } else {
            self.shaping_hits as f64 / total as f64
        }
    }

    /// Glyph atlas cache hit ratio in `0.0..=1.0`.
    #[must_use]
    pub fn glyph_hit_rate(self) -> f64 {
        let total = self.glyph_hits + self.glyph_misses;
        if total == 0 {
            1.0
        } else {
            self.glyph_hits as f64 / total as f64
        }
    }

    /// Resident GPU texture bytes.
    #[must_use]
    pub const fn gpu_texture_bytes(self) -> u64 {
        self.gpu_texture_bytes
    }
}

/// Complete diagnostic snapshot of a window frame.
#[derive(Debug, Clone)]
pub struct SceneSnapshot {
    viewport: Rect,
    nodes: Vec<NodeSnapshot>,
    paint_order: Vec<PaintOrderEntry>,
    frame_stats: FrameStats,
    frame_durations_ms: Vec<f64>,
    cache: CacheSummary,
    event_log: Vec<String>,
}

impl SceneSnapshot {
    /// Viewport bounds in logical pixels.
    #[must_use]
    pub const fn viewport(&self) -> Rect {
        self.viewport
    }

    /// All mounted UI nodes in pre-order.
    #[must_use]
    pub fn nodes(&self) -> &[NodeSnapshot] {
        &self.nodes
    }

    /// Paint items in painter's order.
    #[must_use]
    pub fn paint_order(&self) -> &[PaintOrderEntry] {
        &self.paint_order
    }

    /// Cumulative frame statistics.
    #[must_use]
    pub const fn frame_stats(&self) -> FrameStats {
        self.frame_stats
    }

    /// Recent sampled frame CPU durations in milliseconds.
    #[must_use]
    pub fn frame_durations_ms(&self) -> &[f64] {
        &self.frame_durations_ms
    }

    /// Cache utilization summary.
    #[must_use]
    pub const fn cache(&self) -> CacheSummary {
        self.cache
    }

    /// Recorded diagnostic event messages.
    #[must_use]
    pub fn event_log(&self) -> &[String] {
        &self.event_log
    }

    /// Exports a self-contained JSON diagnostic bundle suitable for bug reports.
    #[must_use]
    pub fn to_json(&self) -> String {
        let [vl, vt, vr, vb] = self.viewport.edges();
        let mut out = String::with_capacity(256);
        let _ = write!(
            out,
            "{{\"viewport\":[{vl:.1},{vt:.1},{vr:.1},{vb:.1}],\"node_count\":{},\"paint_items\":{},\"frames\":{},\"gpu_submits\":{},\"shaping_hit_rate\":{:.4},\"glyph_hit_rate\":{:.4}}}",
            self.nodes.len(),
            self.paint_order.len(),
            self.frame_stats.frames(),
            self.frame_stats.gpu_submissions(),
            self.cache.shaping_hit_rate(),
            self.cache.glyph_hit_rate(),
        );
        out
    }

    /// Exports a byte-budgeted JSON diagnostic summary guaranteed to stay within `max_bytes`
    /// (`docs/APEX.md` §9.9: prevents oversized scene snapshots from flooding logs or IPC).
    #[must_use]
    pub fn to_json_budgeted(&self, max_bytes: usize) -> String {
        let full = self.to_json();
        if full.len() <= max_bytes {
            return full;
        }
        if max_bytes <= 3 {
            return ".".repeat(max_bytes);
        }
        let mut cutoff = max_bytes - 3;
        while cutoff > 0 && !full.is_char_boundary(cutoff) {
            cutoff -= 1;
        }
        let mut trimmed = full[..cutoff].to_owned();
        trimmed.push_str("...");
        trimmed
    }
}

/// Core contract implemented by inspectable runtime targets (`docs/APEX.md` §11.3).
pub trait Inspect {
    /// Captures a complete [`SceneSnapshot`].
    fn snapshot(&self) -> SceneSnapshot;

    /// Performs a hit test against the inspected UI at logical `point`.
    fn pick(&self, point: Point) -> Option<NodeId>;

    /// Returns cumulative frame counters.
    fn frame_stats(&self) -> FrameStats;
}

/// Stateful Inspector collector recording frame timings, cache metrics, and event traces.
#[derive(Debug, Default)]
pub struct Inspector {
    frame_durations_ms: Vec<f64>,
    event_log: Vec<String>,
    cache: CacheSummary,
}

impl Inspector {
    /// Creates an empty inspector.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends one measured frame CPU duration in milliseconds (bounded ring of 512 samples).
    pub fn record_frame_ms(&mut self, duration_ms: f64) {
        if duration_ms.is_finite() && duration_ms >= 0.0 {
            if self.frame_durations_ms.len() >= 512 {
                self.frame_durations_ms.remove(0);
            }
            self.frame_durations_ms.push(duration_ms);
        }
    }

    /// Appends a diagnostic event line (bounded ring of 256 entries).
    pub fn record_event(&mut self, entry: impl Into<String>) {
        if self.event_log.len() >= 256 {
            self.event_log.remove(0);
        }
        self.event_log.push(entry.into());
    }

    /// Updates the reported cache summary.
    pub fn set_cache_summary(&mut self, cache: CacheSummary) {
        self.cache = cache;
    }

    /// Captures a full [`SceneSnapshot`] from `ui`, `scene`, `stats`, and `viewport`.
    #[must_use]
    pub fn capture(
        &self,
        ui: &Ui,
        scene: &Scene,
        stats: FrameStats,
        viewport: Rect,
    ) -> SceneSnapshot {
        let mut nodes = Vec::new();
        if let Some(root) = ui.view() {
            let mut stack = vec![(root, 0usize)];
            while let Some((id, depth)) = stack.pop() {
                let children = ui.children(id).unwrap_or(&[]);
                nodes.push(NodeSnapshot {
                    id,
                    role: ui.role(id).unwrap_or(Role::Group),
                    label: ui.label(id).map(str::to_owned),
                    bounds: ui.bounds(id),
                    depth,
                    children_count: children.len(),
                });
                for &child in children.iter().rev() {
                    stack.push((child, depth + 1));
                }
            }
        }

        let paint_order: Vec<PaintOrderEntry> = scene
            .paint_items()
            .into_iter()
            .enumerate()
            .map(|(order, item)| {
                let bounds = match item.draw() {
                    Primitive::Quad(q) => q.bounds(),
                    Primitive::Shadow(s) => s.expanded_bounds(),
                    Primitive::Image(img) => img.bounds(),
                    Primitive::Path(p) => p.bounds(),
                    Primitive::Callback(cb) => cb.bounds(),
                };
                PaintOrderEntry {
                    order,
                    node_id: *item.id(),
                    layer: *item.layer(),
                    bounds,
                    clipped: item.clip().is_some(),
                }
            })
            .collect();

        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.inspector",
            nodes = nodes.len(),
            paint_items = paint_order.len(),
            "inspector snapshot captured"
        );

        SceneSnapshot {
            viewport,
            nodes,
            paint_order,
            frame_stats: stats,
            frame_durations_ms: self.frame_durations_ms.clone(),
            cache: self.cache,
            event_log: self.event_log.clone(),
        }
    }
}
