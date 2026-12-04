//! Embeddable Inspector UI panel rendered with standard Apex components.

use apex_components::{ColorToken, Element};

use crate::diagnose::{diagnose_frame_drops, diagnose_layout_overflow, diagnose_overdraw};
use crate::snapshot::SceneSnapshot;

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
