//! Automated anomaly locators for frame drops, layout overflows, and overdraw hotspots.

use apex::core::NodeId;

use crate::inspector::snapshot::SceneSnapshot;

/// Diagnosis of a frame exceeding the target CPU time budget.
#[derive(Debug, Clone, PartialEq, apex_macros::AllArgsConstructor, apex_macros::ToString)]
pub struct FrameDropFinding {
    frame_index: usize,
    duration_ms: f64,
    budget_ms: f64,
}

impl FrameDropFinding {
    /// Sample index in the recorded ring buffer.
    #[must_use]
    pub const fn frame_index(&self) -> usize {
        self.frame_index
    }

    /// Measured CPU time in milliseconds.
    #[must_use]
    pub const fn duration_ms(&self) -> f64 {
        self.duration_ms
    }

    /// Violated budget threshold in milliseconds.
    #[must_use]
    pub const fn budget_ms(&self) -> f64 {
        self.budget_ms
    }
}

/// Diagnosis of a mounted node overflowing outside the logical viewport bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutOverflowFinding {
    node_id: NodeId,
    overflow_right: f32,
    overflow_bottom: f32,
}

impl LayoutOverflowFinding {
    /// Offending node id.
    #[must_use]
    pub const fn node_id(&self) -> NodeId {
        self.node_id
    }

    /// Horizontal overflow beyond viewport right edge (`0.0` if within bounds).
    #[must_use]
    pub const fn overflow_right(&self) -> f32 {
        self.overflow_right
    }

    /// Vertical overflow beyond viewport bottom edge (`0.0` if within bounds).
    #[must_use]
    pub const fn overflow_bottom(&self) -> f32 {
        self.overflow_bottom
    }
}

/// Tile-level overdraw hotspot where overlapping draws exceed the acceptable threshold.
#[derive(Debug, Clone, PartialEq, apex_macros::AllArgsConstructor, apex_macros::ToString)]
pub struct OverdrawHotspot {
    tile_x: usize,
    tile_y: usize,
    layers_drawn: u32,
    logical_x: f32,
    logical_y: f32,
}

impl OverdrawHotspot {
    /// Grid tile X index.
    #[must_use]
    pub const fn tile_x(&self) -> usize {
        self.tile_x
    }

    /// Grid tile Y index.
    #[must_use]
    pub const fn tile_y(&self) -> usize {
        self.tile_y
    }

    /// Number of paint items covering this tile.
    #[must_use]
    pub const fn layers_drawn(&self) -> u32 {
        self.layers_drawn
    }

    /// Approximate logical X coordinate of the hotspot center.
    #[must_use]
    pub const fn logical_x(&self) -> f32 {
        self.logical_x
    }

    /// Approximate logical Y coordinate of the hotspot center.
    #[must_use]
    pub const fn logical_y(&self) -> f32 {
        self.logical_y
    }
}

/// Locates every sampled frame whose CPU duration exceeded `budget_ms`.
#[must_use]
pub fn diagnose_frame_drops(snapshot: &SceneSnapshot, budget_ms: f64) -> Vec<FrameDropFinding> {
    snapshot
        .frame_durations_ms()
        .iter()
        .enumerate()
        .filter(|(_, d)| **d > budget_ms)
        .map(|(frame_index, &duration_ms)| FrameDropFinding {
            frame_index,
            duration_ms,
            budget_ms,
        })
        .collect()
}

/// Locates mounted nodes whose layout boxes protrude beyond `snapshot.viewport()`.
#[must_use]
pub fn diagnose_layout_overflow(snapshot: &SceneSnapshot) -> Vec<LayoutOverflowFinding> {
    let [_, _, vr, vb] = snapshot.viewport().edges();
    let mut findings = Vec::new();
    for node in snapshot.nodes() {
        let Some(bounds) = node.bounds() else {
            continue;
        };
        let [_, _, nr, nb] = bounds.edges();
        let over_r = (nr - vr).max(0.0);
        let over_b = (nb - vb).max(0.0);
        if over_r > 0.5 || over_b > 0.5 {
            findings.push(LayoutOverflowFinding {
                node_id: node.id(),
                overflow_right: over_r,
                overflow_bottom: over_b,
            });
        }
    }
    findings
}

/// Samples a `16 x 16` logical tile heatmap across all paint items to locate overdraw hotspots
/// with `layers_drawn >= threshold`.
#[must_use]
pub fn diagnose_overdraw(snapshot: &SceneSnapshot, threshold: u32) -> Vec<OverdrawHotspot> {
    const TILE: f32 = 16.0;
    let [vl, vt, vr, vb] = snapshot.viewport().edges();
    let cols = (((vr - vl) / TILE).ceil() as usize).clamp(1, 256);
    let rows = (((vb - vt) / TILE).ceil() as usize).clamp(1, 256);
    let mut counts = vec![0u32; cols * rows];

    for entry in snapshot.paint_order() {
        let [l, t, r, b] = entry.bounds().edges();
        let x0 = (((l - vl) / TILE).floor().max(0.0) as usize).min(cols);
        let x1 = (((r - vl) / TILE).ceil().max(0.0) as usize).min(cols);
        let y0 = (((t - vt) / TILE).floor().max(0.0) as usize).min(rows);
        let y1 = (((b - vt) / TILE).ceil().max(0.0) as usize).min(rows);
        for ty in y0..y1 {
            for tx in x0..x1 {
                counts[ty * cols + tx] = counts[ty * cols + tx].saturating_add(1);
            }
        }
    }

    let mut hotspots = Vec::new();
    for ty in 0..rows {
        for tx in 0..cols {
            let layers = counts[ty * cols + tx];
            if layers >= threshold {
                hotspots.push(OverdrawHotspot {
                    tile_x: tx,
                    tile_y: ty,
                    layers_drawn: layers,
                    logical_x: vl + (tx as f32 + 0.5) * TILE,
                    logical_y: vt + (ty as f32 + 0.5) * TILE,
                });
            }
        }
    }
    hotspots.sort_by_key(|h| std::cmp::Reverse(h.layers_drawn));
    hotspots
}
