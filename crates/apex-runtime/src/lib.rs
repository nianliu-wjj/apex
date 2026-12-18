//! On-demand desktop and headless frame orchestration.

extern crate self as apex_runtime;

mod a11y_peer;
mod accessibility;
mod animation;
mod animation_v2;
mod benchmark_sample;
mod clipboard;
mod desktop;
pub mod dnd;
mod embedded_view;
mod ext_event;
mod headless;
mod hotswap;
mod input;
mod input_router;
mod keyboard;
mod keymap;
mod keymap_spec;
mod modifier_tap;
mod motion;
mod native_view;
mod orchestrator;
mod pacer;
mod presence;
mod presenter;
mod render_env;
mod render_policy;
mod scroll_observer;
mod snapshot;
mod stats;
mod task_scope;
mod timer;
mod transition;
mod view;
mod view_transition;
mod web_lifecycle;

pub use a11y_peer::{
    AccessibleNameOwner, AutomationPeer, ExternalEngineTextStream, LiveAnnouncement,
    LiveRegionQueue, Politeness, RangeValuePattern, ScrollPattern, SelectionPattern, TogglePattern,
};
pub use accessibility::Accessibility;
pub use animation::{
    AnimationError, Clock, Easing, ManualClock, Player, RealClock, Spring, Timeline, Track, stagger,
};
pub use animation_v2::{
    Animatable, AnimationScope, BaseWave, CollapseTransition, CompletionHandle, CompositionV2,
    CursorDot, CursorDotFrame, Gesture, GestureRecognizer, IconSwitchFrame, IconSwitchTransition,
    KnobRing, KnobRingFrame, LayoutTransition, MotionPath, NumberAnimation, PositionSpec,
    SplitMode, SplitTextItem, StaggerAxis, StaggerFrom, SvgDrawable, SvgMorph, TextScramble,
    TimeUnit, TimelineDsl, WaveFrame, compose_property_values, split_text,
};
pub use apex_components::widgets::SharedElement;
pub use apex_components::{
    AccessibilityState, AsyncFieldRule, Binding, ClickOutsideDirective, ClickTracker, ColorToken,
    ColumnResizeState, ComponentFailure, ConfigOverrides, ConfigProvider, ContentPresenter,
    ControlTemplate, CubicBezier, Cx, Density, DesignTokens, Direction, Element, Event as Emit,
    FieldRule, FieldState, FileDrag, FocusRingSpec, FormModel, FormValidationReport, IntoView,
    ListSection, Log, LogEntry, LogEvent, LogLevel, Material, MaterialBackend, MaterialFidelity,
    MaterialTreatment, MousewheelDirective, NormalizedWheel, OverlayEntry, OverlayId, OverlayKind,
    OverlayRequest, OverlayRoot, Placement, PointerEvent, PointerInput, PressOutcome,
    PressableState, Property, PropertyKey, PropertySlot, Props, RepeatClickDirective,
    ResourceDictionary, ResourceKey, ResourceValue, Role, RovingFocus, RovingOrientation,
    ScrollStep, ScrollbarGeometry, SectionList, SectionListEvent, Slot, SortOrder,
    SystemPreferences, TableColumn, TableQuery, TailwindStyle, TemplatePart, TextCommand,
    TextDecoration, TextLineHeight, Theme, ThemeMetrics, TouchPhase, TrapFocusDirective, TreeEntry,
    TreeStep, TreeView, TreeViewEvent, TwColor, Ui, UiConfig, UiError, UiStats, ValidationIssue,
    ValidationSeverity, ValidationTrigger, VirtualTree, WidgetSize, component,
    compute_overlay_rect, contrast_ratio, css, form_item, meets_wcag_aa, meets_wcag_aaa,
    overlay_surface, style, tw_scale, view, widgets,
};
pub use apex_core::{Color, CursorStyle, PhysicalSize, Point, Rect, Rgba};
pub use apex_platform::{
    AccessibilityEvent, AttentionKind, Backdrop, BackdropMask, CapabilitySupport, Clipboard,
    ClipboardError, ClipboardImage, DispatchError, Dispatcher, DragDataTransfer, DragEffect,
    ElementState, Event, FileDialogSpec, FileFilter, HeadlessServices, Key, KeyCode,
    LocalDateSnapshot, MenuItemSpec, MenuSpec, ModifiersState, MouseButton, MultiWindowControl,
    NamedKey, NativeServices, NativeShell, NotificationPermission, NotificationSpec, PhysicalKey,
    PlatformCapabilities, PlatformTouchPhase, PollCadence, ScreenInfo, ScrollDelta, ServiceError,
    SharedNotificationState, ShortcutSpec, SystemClipboard, SystemServices, TouchInput, TraySpec,
    Window, WindowCommand, WindowLevel, WindowOptions, WindowSlotTracker, WindowStateSnapshot,
    WindowStyle, accesskit, build_windows_toast_xml, current_user_id, escape_notification_text,
    local_date_snapshot, run_multi_dynamic, run_multi_dynamic_with_options,
};
pub use apex_reactive::{
    Computed, Effect, EffectPriority, Flush, Owner, Reactive, ReactiveError, Signal,
};
pub use apex_render::{
    CustomPassContext, GpuBackendCapabilities, GpuBackendKind, GpuCallbackRegistry,
};
#[cfg(feature = "gpu")]
pub use apex_render::{
    GpuFrame, GpuRasterBackend, GpuRecoveryMachine, GpuRecoveryState, SharedGpuContext,
    SurfaceAlphaMode, SurfaceOptions, TextureResidencyStats,
};
pub use apex_scene::{
    AaVertex, Bitmap, BitmapError, BitmapFormat, DamageTracker, DirtyBoundary, DirtyFlags, Fill,
    ImageQuad, LineCap, LineJoin, Node, NodeId, PathPrim, PathStroke, Primitive, Quad, Scene,
    SceneError,
};
pub use benchmark_sample::{BenchmarkFrameSample, benchmark_frame_sample};
pub use clipboard::{ClipboardContent, read_rich_clipboard};
pub use desktop::{AppEvent, FrameRequester, WindowContext, run, run_with};
pub use dnd::{DndManager, FrameCommitBarrier};
pub use embedded_view::{EmbeddedViewPlan, InputOwner, occlusion_regions, resolve_input_owner};
pub use headless::{HeadlessWindow, encode_rgb32_png};
pub use hotswap::{HotSwapAbi, HotSwapCoordinator, HotSwapError, HotSwapModule, HotSwapRecord};
pub use input::PointerCoalescer;
pub use input_router::{FocusStop, FocusStopKind, ImeSession, InputRouter, PointerRouteTarget};
pub use keyboard::HeldKeyTracker;
pub use keymap::{ActionId, ActionInfo, KeyChord, KeyContext, Keymap, KeymapError};
pub use keymap_spec::{
    ContextualKeymap, KeyBindingConflict, KeyBindingSpec, KeyContextStack, normalize_chord,
};
pub use modifier_tap::{ModifierTap, ModifierTapTracker};
pub use motion::{
    AnimTrackId, AnimationScheduler, CompositionMode, DraggableInertia, MotionMode, MotionPolicy,
    ScrollSyncAnimation, SpringState,
};
#[cfg(all(windows, feature = "native-webview"))]
pub use native_view::WindowsWebView;
pub use native_view::{NativeChild, NativePlacement, NativeView, NativeViewStatus};
pub use orchestrator::{
    BlockingPool, CompositorBridge, KeepAliveCache, MultiWindowOrchestrator,
    PresentPropertyChannel, RecordedFrame, SuspenseBoundary, SuspenseState, TeleportRegistry,
    VisibilityFairScheduler,
};
pub use pacer::{FramePacer, LayoutCache, LayoutSignatureEntry, RedrawGate, RenderSurface};
pub use presence::{Presence, PresenceList};
pub use presenter::{Backend, RenderError};
pub use render_env::RenderOverrides;
pub use render_policy::{
    BackendChoice, BackendDecision, DecisionReason, GpuBackend, GpuProbe, RenderPolicy,
    WindowProfile, decide, decide_device_lost,
};
pub use scroll_observer::{ScrollObserver, ScrollProgressSample};
pub use snapshot::{AppSnapshot, SnapshotError, WindowSnapshot, parse_hot_theme_overrides};
pub use stats::{FrameStats, ViewSyncTiming};
pub use task_scope::{CancelToken, TaskError, TaskOutcome, TaskScope};
pub use timer::{TimerId, TimerSet};
pub use transition::{FlipAnimator, StyleTransition};
pub use view::{ViewHost, ViewObserver, run_view, run_view_with_observer, run_views_with_observer};
pub use view_transition::{NamedFrame, TransitionKind, ViewTransition};
pub use web_lifecycle::{
    HistoryEntry, LoadState, NavigationDecision, NavigationPolicy, PageId, ProcessStatus,
    WebViewCommand, WebViewError, WebViewLifecycle,
};
