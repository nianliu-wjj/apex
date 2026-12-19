//! Desktop window lifecycle, dynamic multi-window control, native system services,
//! logical input, and cross-thread dispatch.

mod backdrop;
mod chrome;
mod clipboard;
mod desktop;
mod dispatcher;
mod event;
mod media_service;
mod multi_window;
mod now_playing;
mod permissions;
mod platform_trait;
mod proxy;
mod services;
mod services_ext;
mod surface_ext;
mod text_services;
mod webview;
mod window;

pub use backdrop::{
    BackdropBackend, BackdropFidelity, BackdropRequest, BackdropResolved,
    resolve_backdrop_for_platform,
};

pub use accesskit;
pub use accesskit_winit::WindowEvent as AccessibilityEvent;
pub use arboard::{Error as ClipboardError, ImageData as ClipboardImage};
pub use chrome::{
    AutoLaunchPolicy, ChromeHitResult, CutoutWindowMask, DockBadgeSpec, FileAssociationSpec,
    HiddenWindowHeartbeat, ImeReplaceRequest, MAX_SURROUNDING_RUNES, MenuReservedRole,
    NotificationCategory, OsColorScheme, SurfaceBackend, SurfaceContract, SurfaceFidelity,
    SurfaceMode, SurroundingTextReply, SystemAppearance, TitleBarHitRegion, UrlSchemeSpec,
    resolve_surface_contract,
};
pub use clipboard::{Clipboard, SystemClipboard};
pub use desktop::{DesktopApp, DesktopError, run_window};
pub use dispatcher::{DispatchError, Dispatcher};
pub use event::{Event, PlatformTouchPhase, ScrollDelta, TouchInput, caps_lock_observation};
pub use media_service::{
    AudioDeviceInfo, AudioOutputService, FrameSurface, HeadlessAudioOutput, HeadlessVideoService,
    MediaError, MediaSource, VideoHandle, VideoService,
};
pub use multi_window::{
    MultiWindowControl, WindowCommand, WindowSlotTracker, run_multi_dynamic,
    run_multi_dynamic_with_options,
};
pub use now_playing::{MediaControl, NowPlayingSession, PlaybackState, TrackMetadata};
pub use permissions::{
    HeadlessPermissionService, NativePermissionService, PermissionKind, PermissionService,
    PermissionStatus, system_settings_url,
};
pub use platform_trait::{
    AccessibilityBackend, DesktopPlatformProfile, FrameClock, GpuProvider, InputBackend, Platform,
    PlatformLifecycle, PlatformSafeArea, PlatformTarget, SoftKeyboardMetrics, TextProvider,
    WindowBackend,
};
pub use proxy::{ProxyConfig, parse_proxy_from_env, read_system_proxy, redact_proxy_url};
pub use services::{
    CapabilitySupport, DesktopIntegrationService, DragDataTransfer, DragEffect, FileDialogSpec,
    FileFilter, HeadlessDesktopIntegration, HeadlessNotificationService, HeadlessServices,
    LocalDateSnapshot, MenuItemSpec, MenuSpec, NativeDesktopIntegration, NativeServices,
    NativeShell, NotificationAction, NotificationPermission, NotificationResponse,
    NotificationService, NotificationSpec, PlatformCapabilities, ServiceError,
    SharedNotificationState, ShortcutSpec, SystemServices, TaskbarProgressState, TraySpec,
    backdrop_backend_label, backdrop_capability, build_windows_toast_xml, current_user_id,
    escape_notification_text, local_date_snapshot, sanitize_plain_notification_text,
};
pub use services_ext::{
    ClipboardPayload, DragOutItem, HeadlessServicesExt, JumpTask, MediaTransportHandle,
    NativeServicesExt, PlatformPreferences, SleepGuard, SystemServicesExt, SystemThemePreference,
    ToastAction, ToastDelivery, WatchHandle, WatchPolicy, WindowsToastSpec, is_valid_aumid,
};
pub use surface_ext::{Backdrop, BackdropMask, PollCadence, ScreenInfo, WindowLevel, WindowStyle};
pub use text_services::{
    AlertSoundKind, AlertSoundService, HeadlessAlertSound, HeadlessTextServices, NativeAlertSound,
    NativeTextServices, SpellIssue, TextServices,
};
pub use webview::{
    HeadlessWebViewService, NativeWebViewService, WebViewHandle, WebViewOptions, WebViewService,
};
pub use window::{
    AttentionKind, SnapRegion, Window, WindowOptions, WindowStateSnapshot, compute_snap_rect,
};
pub use winit::event::{ElementState, Ime, KeyEvent, MouseButton};
pub use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
