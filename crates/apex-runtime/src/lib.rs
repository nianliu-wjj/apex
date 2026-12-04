//! On-demand desktop and headless frame orchestration.

extern crate self as apex_runtime;

mod accessibility;
mod animation;
mod clipboard;
mod desktop;
pub mod dnd;
mod headless;
mod input;
mod keyboard;
mod keymap;
mod pacer;
mod presence;
mod presenter;
mod snapshot;
mod stats;
mod task_scope;
mod transition;
mod view;

pub use accessibility::Accessibility;
pub use animation::{
    AnimationError, Clock, Easing, ManualClock, Player, RealClock, Spring, Timeline, Track,
};
pub use apex_components::{
    AsyncFieldRule, ClickTracker, ColorToken, ColumnResizeState, ComponentFailure, ConfigOverrides,
    ConfigProvider, Cx, Density, DesignTokens, Direction, Element, Event as Emit, FieldRule,
    FieldState, FileDrag, FormModel, FormValidationReport, IntoView, OverlayEntry, OverlayId,
    OverlayKind, OverlayRequest, OverlayRoot, Placement, PointerEvent, PointerInput, Props, Role,
    ScrollStep, ScrollbarGeometry, Slot, SortOrder, SystemPreferences, TableColumn, TableQuery,
    TextCommand, Theme, ThemeMetrics, TouchPhase, TreeEntry, TreeStep, Ui, UiConfig, UiError,
    UiStats, ValidationIssue, ValidationSeverity, ValidationTrigger, VirtualTree, component,
    compute_overlay_rect, form_item, overlay_surface, style, view, widgets,
};
pub use apex_core::{Color, PhysicalSize, Point, Rect, Rgba};
pub use apex_platform::{
    AccessibilityEvent, Backdrop, BackdropMask, Clipboard, ClipboardError, DispatchError,
    Dispatcher, ElementState, Event, Key, ModifiersState, MouseButton, MultiWindowControl,
    NamedKey, PlatformTouchPhase, PollCadence, ScreenInfo, ScrollDelta, SystemClipboard,
    TouchInput, Window, WindowCommand, WindowLevel, WindowOptions, WindowSlotTracker, WindowStyle,
    accesskit, run_multi_dynamic,
};
pub use apex_reactive::{
    Computed, Effect, EffectPriority, Flush, Owner, Reactive, ReactiveError, Signal,
};
pub use apex_render::{
    GpuFrame, GpuRecoveryMachine, GpuRecoveryState, SurfaceAlphaMode, SurfaceOptions,
    TextureResidencyStats,
};
pub use apex_scene::{
    Bitmap, BitmapError, BitmapFormat, DamageTracker, DirtyBoundary, DirtyFlags, Fill, ImageQuad,
    Node, NodeId, PathPrim, PathStroke, Primitive, Quad, Scene, SceneError,
};
pub use desktop::{AppEvent, WindowContext, run, run_with};
pub use headless::HeadlessWindow;
pub use keymap::{ActionId, ActionInfo, KeyChord, KeyContext, Keymap, KeymapError};
pub use pacer::{FramePacer, LayoutCache, LayoutSignatureEntry, RedrawGate, RenderSurface};
pub use presence::{Presence, PresenceList};
pub use presenter::{Backend, RenderError};
pub use snapshot::{AppSnapshot, SnapshotError, WindowSnapshot, parse_hot_theme_overrides};
pub use stats::FrameStats;
pub use task_scope::{CancelToken, TaskError, TaskOutcome, TaskScope};
pub use transition::{FlipAnimator, StyleTransition};
pub use view::{ViewHost, run_view};
