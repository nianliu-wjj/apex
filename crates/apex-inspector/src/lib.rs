//! Runtime UI Inspector: scene/layout/hit/paint-order snapshots, overdraw heatmaps,
//! frame-drop diagnosis, layout overflow detection, and embeddable diagnostic panel UI.

mod diagnose;
mod panel;
mod snapshot;

pub use diagnose::{
    FrameDropFinding, LayoutOverflowFinding, OverdrawHotspot, diagnose_frame_drops,
    diagnose_layout_overflow, diagnose_overdraw,
};
pub use panel::render_inspector_panel;
pub use snapshot::{
    CacheSummary, Inspect, Inspector, NodeSnapshot, PaintOrderEntry, SceneSnapshot,
};
