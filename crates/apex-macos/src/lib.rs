//! macOS native bridge and pure-function Notch surface geometry, single-topology Bezier contour,
//! progressive blur geometry, spring state controller, and graceful backdrop material fallback.
//!
//! All pure geometry and state-machine logic runs identically across macOS, Windows, and Linux
//! so headless verification works in any CI environment. Native AppKit / Cocoa queries are
//! isolated inside `bridge` under `#[cfg(target_os = "macos")]`.

mod appkit;
mod blur;
mod bridge;
mod controller;
mod geometry;

pub use appkit::{
    apply_vibrancy_to_view_ptr, is_frontmost_application, play_alert_beep,
    screens as screens_native, set_dock_badge,
};
pub use blur::{ProgressiveBlurGeometry, compute_progressive_blur};
pub use bridge::{
    BridgeError, MacCapabilities, ResolvedBackdrop, detect_capabilities, resolve_backdrop,
    screens_or_fallback,
};
pub use controller::{NotchController, NotchFrame, NotchState};
pub use geometry::{NotchContour, NotchGeometry, NotchMetrics, NotchMode, compute_notch_geometry};
