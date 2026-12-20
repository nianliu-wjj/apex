//! Embeddable Inspector UI panels (`render_inspector_panel`, `inspector_overlay`,
//! `inspector_tree`, `inspector_panels`) rendered with standard Apex components
//! (`docs/components.md` & `docs/IMPLEMENTATION.md` §6.10).

use apex::components::{ColorToken, Element};

use crate::inspector::diagnose::{
    diagnose_frame_drops, diagnose_layout_overflow, diagnose_overdraw,
};
use crate::inspector::profiler::FrameProfiler;
use crate::inspector::snapshot::SceneSnapshot;

/// Renders a live Inspector diagnostic summary panel as an [`Element`] tree.
pub fn render_inspector_panel(snapshot: &SceneSnapshot, frame_budget_ms: f64) -> Element {
    let drops = diagnose_frame_drops(snapshot, frame_budget_ms);
    let overflows = diagnose_layout_overflow(snapshot);
    let hotspots = diagnose_overdraw(snapshot, 4);

    let max_overdraw = hotspots.first().map_or(0, |h| h.layers_drawn());
    Element::column([
        Element::text("Apex Inspector")
            .font_size(18.0)
            .foreground_token(ColorToken::Action),
        Element::text(format!(
            "Nodes: {} | Paint items: {} | Frames: {} | GPU submits: {}",
            snapshot.nodes().len(),
            snapshot.paint_order().len(),
            snapshot.frame_stats().frames(),
            snapshot.frame_stats().gpu_submissions(),
        )),
        Element::text(format!(
            "Frame drops (>{frame_budget_ms:.1}ms): {} | Layout overflows: {} | Overdraw hotspots (>=4x): {} (max {}x)",
            drops.len(),
            overflows.len(),
            hotspots.len(),
            max_overdraw,
        )),
        Element::text(format!(
            "Cache hit rates: shaping {:.1}% | glyphs {:.1}%",
            snapshot.cache().shaping_hit_rate() * 100.0,
            snapshot.cache().glyph_hit_rate() * 100.0,
        )),
    ])
    .padding(12.0)
    .gap(6.0)
    .radius(8.0)
    .background_token(ColorToken::Surface)
}

/// Renders a compact floating frame-statistics overlay (`inspector_overlay`) driven by
/// [`SceneSnapshot`] and [`FrameProfiler`].
pub fn inspector_overlay(snapshot: &SceneSnapshot, profiler: &FrameProfiler) -> Element {
    Element::column([
        Element::text("Frame Telemetry")
            .font_size(14.0)
            .foreground_token(ColorToken::Action),
        Element::text(format!(
            "avg {:.2}ms | p95 {:.2}ms | max {:.2}ms | over-budget {}",
            profiler.mean_ms(),
            profiler.p95_ms(),
            profiler.max_ms(),
            profiler.over_budget_count(),
        ))
        .font_size(12.0)
        .foreground_token(ColorToken::Text),
        Element::text(format!(
            "nodes {} | paint {} | gpu submits {}",
            snapshot.nodes().len(),
            snapshot.paint_order().len(),
            snapshot.frame_stats().gpu_submissions(),
        ))
        .font_size(12.0)
        .foreground_token(ColorToken::TextSecondary),
    ])
    .padding(8.0)
    .gap(4.0)
    .radius(6.0)
    .background_token(ColorToken::Surface)
}

/// Renders a bounded semantic/scene node hierarchy panel (`inspector_tree`).
pub fn inspector_tree(snapshot: &SceneSnapshot, max_nodes: usize) -> Element {
    let limit = max_nodes.max(1);
    let mut rows = vec![
        Element::text(format!("Scene Tree ({} nodes)", snapshot.nodes().len()))
            .font_size(14.0)
            .foreground_token(ColorToken::Action),
    ];
    for node in snapshot.nodes().iter().take(limit) {
        let indent = "  ".repeat(node.depth().min(6));
        let [w, h] = node.bounds().map_or([0.0, 0.0], |r| {
            let [rw, rh] = r.size();
            [rw.round(), rh.round()]
        });
        let label = format!("{indent}#{:?} {:?} [{w}x{h}]", node.id(), node.role());
        rows.push(
            Element::text(label)
                .font_size(12.0)
                .foreground_token(ColorToken::Text),
        );
    }
    if snapshot.nodes().len() > limit {
        rows.push(
            Element::text(format!(
                "... +{} more nodes",
                snapshot.nodes().len() - limit
            ))
            .font_size(12.0)
            .foreground_token(ColorToken::TextSecondary),
        );
    }
    Element::column(rows)
        .padding(8.0)
        .gap(3.0)
        .radius(6.0)
        .background_token(ColorToken::Surface)
}

/// Renders the combined stats overlay + diagnostic summary + semantic tree panel (`inspector_panels`).
pub fn inspector_panels(
    snapshot: &SceneSnapshot,
    profiler: &FrameProfiler,
    max_nodes: usize,
) -> Element {
    Element::column([
        inspector_overlay(snapshot, profiler),
        render_inspector_panel(snapshot, profiler.budget_ms()),
        inspector_tree(snapshot, max_nodes),
    ])
    .gap(8.0)
    .padding(8.0)
}
