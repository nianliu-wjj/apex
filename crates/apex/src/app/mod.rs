//! Application-layer framework for Apex: guarded [`Navigator`], reactive [`Store`],
//! typed [`AppBus`], unified [`CommandRegistry`] / Command Palette, multi-window
//! [`WorkspaceManager`], strict runtime [`I18n`] with RTL `U+200F` protection,
//! atomic & ChaCha20-Poly1305 encrypted [`SettingsStore`], binary IPC framing,
//! crash-recovery [`DocumentHost`], single-instance launch handoff, plugins, and host drivers.

mod audio_host;
mod bus;
mod bus_v2;
mod commands;
#[cfg(feature = "i18n-fluent")]
mod fluent_i18n;
mod host_driver;
mod i18n;
mod instance;
mod ipc;
#[cfg(feature = "js-runtime")]
mod js_host;
mod js_limits;
mod mitt;
mod mobile_web;
mod navigator;
mod persist;
mod platform_runtime;
mod plugin;
mod recovery;
mod resource;
mod router_v2;
mod shell_ext;
mod store;
mod store_v2;
mod updater;
mod web_bridge;
#[cfg(feature = "web-host")]
mod web_host_bridge;
mod web_runner;
mod webview_ext;
mod window_state;
mod workspace;

pub use audio_host::AudioPlaybackHost;
pub use bus::{AppBus, BusHandler, BusRegistry, Subscription};
pub use bus_v2::{AnyBusHandler, BackpressurePolicy, BusEvent, WildcardBus, WildcardSubscription};
pub use commands::{CommandEntry, CommandError, CommandRegistry};
#[cfg(feature = "i18n-fluent")]
pub use fluent_i18n::{
    FluentArgs, FluentBinding, FluentBoundMessage, FluentCatalog, FluentComponentTextProvider,
    FluentDiagnostic, FluentDiagnosticKind, FluentFormat, FluentI18n, FluentObserver, FluentValue,
    Message, Translations,
};
pub use host_driver::{HostDriver, HostEvent, HostSurfaceKind, HostTickResult};
pub use i18n::{
    I18n, I18nParityError, I18nTextProvider, LocaleCatalog, MissingKeyError, PluralForms,
    format_compact_number, format_currency,
};
pub use instance::{
    InstanceError, InstanceRole, PrimaryInstance, SingleInstanceGate, StartupFlags,
};
pub use ipc::{
    IpcFrame, IpcStatus, MAX_FRAME, StderrRelay, UNASKED, check_reply, read_frame_capped,
    write_frame,
};
#[cfg(feature = "js-runtime")]
pub use js_host::JsAppHost;
pub use js_limits::{HostJsLimits, JsLimits, SandboxLevel};
pub use mitt::{Mitt, MittHandler, MittListeners, MittRegistry, MittTopic};
pub use mobile_web::{
    AndroidHostBridge, IosHostBridge, MobileGesture, SafeAreaInsets, SoftKeyboardState,
    TouchContact, TouchGestureRecognizer, WebCanvasBridge,
};
pub use navigator::{GuardOutcome, NavNode, NavSnapshot, NavTarget, NavToken, Navigator};
pub use persist::{PersistError, SettingsSchema, SettingsStore};
pub use platform_runtime::{PlatformRuntime, PlatformRuntimeReport};
pub use plugin::{Plugin, PluginCapability, PluginContext, PluginError, PluginHost};
pub use recovery::{
    DocumentEngine, DocumentHost, DocumentRisk, RecoveryError, RecoveryPoint, RecoveryStore,
    SavedLayout,
};
pub use resource::{Resource, ResourceCancelToken, ResourceState};
pub use router_v2::{
    LazyComponentLoader, NavigationFailureKind, OutletContext, ParamConstraint, PathPattern, Query,
    RouteLoader, RouteMatch, RouteMatchOptions, RoutePropsMode, RouteRecord, RouteRecordInfo,
    RouteRegistration, RouteRegistrationError, RouterState, RouterV2, RouterV2GuardOutcome,
    Segment, TypedRoute, router_link_view,
};
pub use shell_ext::{
    AppPluginShell, BoundedWatcherPolicy, HydrationPolicy, LockedSettingsFile,
    ManagedStoreRegistry, NamespacedI18n, PatchKind, PreferencesCenter, RbacMode, RbacRoute,
    RbacRouter, RouteLinkState, ScrollBehavior, ShellLayoutPreset, StoreDiagnosticCode,
    StreamingRpcChannel, SubscribeFlush, TabStripItem, TabStripManager, TestingStoreHarness,
    TileEngineProtocol,
};
pub use store::{Store, StorePlugin, StoreRegistry};
pub use store_v2::{
    ActionContext, ActionLifecycleListener, ActionPhase, ActionSubscriber, LazyStoreRegistry,
    ReactiveStore, ReactiveStoreSubscriber, StoreRefs, StoreTimelineEntry, StoreValue,
};
pub use updater::{ReleaseInfo, UpdateController, UpdateState, update_banner_view};
pub use web_bridge::{
    Binding, BindingCall, BindingRegistry, BridgeError, NavigationDecision, NavigationPolicy,
    PageBridge, PageId, ParamType,
};
#[cfg(feature = "web-host")]
pub use web_host_bridge::WebAppBridge;
pub use web_runner::{
    A11yMirrorNode, CanvasMetrics, ResizeSource, RunnerState, TextAgentFocus, WebRunner,
};
pub use webview_ext::{
    BridgeExtError, CallerWindow, DevServerOpts, PluginPermission, PluginPermissionSet,
    StoragePartition, UriHandler, UriResponse, WebViewBridgeHub, is_plugin_version_compatible,
    is_safe_custom_scheme, pseudo_localize, should_mirror_icon_in_rtl,
};
pub use window_state::{WindowStateStore, clamp_window_options_to_screens};
pub use workspace::{WindowRecord, WorkspaceManager, WorkspaceTab};
