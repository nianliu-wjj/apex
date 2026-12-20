//! Runtime UI Inspector: scene/layout/hit/paint-order snapshots, overdraw heatmaps,
//! frame-drop diagnosis, layout overflow detection, 240-frame [`FrameProfiler`], Chrome Tracing
//! export, event recorder/replayer, byte-budgeted diagnostic bundles, and embeddable panel UI.

mod devtools;
mod diagnose;
mod panel;
mod profiler;
mod snapshot;
mod tooling_v6;

pub use devtools::{
    A11yAuditReport, A11yStopAuditInput, DevToolsTab, DevToolsWorkspace, InspectorReport,
    InspectorTreeNode, TimeTravelMachine, audit_accessibility_stops,
};

pub use diagnose::{
    FrameDropFinding, LayoutOverflowFinding, OverdrawHotspot, diagnose_frame_drops,
    diagnose_layout_overflow, diagnose_overdraw,
};
pub use panel::{inspector_overlay, inspector_panels, inspector_tree, render_inspector_panel};
pub use profiler::{
    DiagnosticBundle, EventRecorder, FrameProfiler, RecordedEvent, TraceSpanRecord,
    export_chrome_trace,
};
pub use snapshot::{
    CacheSummary, Inspect, Inspector, NodeSnapshot, PaintOrderEntry, SceneSnapshot,
};
pub use tooling_v6::{
    ComponentPlaygroundCatalog, DrawCommandRecord, HotPatchSession, IconBrowserModel,
    IconCatalogItem, PlaygroundEntry, RenderRecorder, ViewPatch,
};
