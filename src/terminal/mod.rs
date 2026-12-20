//! High-density terminal emulator kernel: 12-byte [`Cell`] + sparse extended side table,
//! stable [`BufferLineId`] tracking, bounded [`CircularList`] scrollback, alt-screen buffer,
//! table-driven VT/ANSI [`TerminalModel`] (OSC 0/8/52 + image anchors + search), bounded
//! [`TerminalPump`] / [`PipeSession`], dirty-row coalescing, input encoders, and IME overlay.

mod cell;
mod circular;
mod grid;
mod host;
mod input;
mod parser;
mod pty_session;
mod pump;
mod sixel;
mod terminal_v3;
#[cfg(feature = "ui-host")]
mod tui_host;
mod workspace;

pub use cell::{Cell, CellFlags, ExtendedCell};
pub use circular::CircularList;
pub use grid::{BufferLineId, DirtyRows, Grid, ImageAnchor, SearchMatch, TerminalImeOverlay};
pub use host::{ColorDepth, HostInput, HostKey, TerminalCanvas, TerminalHost, render_to_grid};
pub use input::{MouseButtonCode, TerminalKey, encode_key, encode_mouse_sgr};
pub use parser::{ShellPromptMarker, TerminalModel};
pub use pty_session::PtySession;
pub use pump::{PipeSession, PumpStats, TerminalPump};
pub use sixel::{DecodedSixel, MAX_SIXEL_DIMENSION, decode_sixel_rgba};
pub use terminal_v3::{
    BroadcastInputGroup, LigatureDetector, LigatureRun, MockPtySession, PtySize, PtyTransport,
    SixelImageHeader, SshSessionModel, SshState, TerminalLiveFeed, TerminalSearchUi,
    decode_sixel_header, ensure_minimum_contrast,
};
#[cfg(feature = "ui-host")]
pub use tui_host::{CellMetrics, TuiPaintStats, paint_ui};
pub use workspace::{
    AgentDetection, AgentState, AgentStateDetector, ControlGate, ControlRequest,
    KittyGraphicsStore, KittyImageLayer, MAX_TERMINAL_PANES, OverviewRulerMarker, PaneSplitDir,
    PaneTree, RecordingTerminalRenderer, SmoothScrollViewport, TerminalAccessibilityBridge,
    TerminalRenderer, TerminalSession, reflow_lines,
};
