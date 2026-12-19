//! Platform system service contracts, three-state capability probing, native file dialogs,
//! menus/tray/global hotkeys, injection-safe OS notifications, and cross-app multi-MIME drag transfers.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;

use thiserror::Error;

/// Three-state platform capability availability (`docs/APEX.md` FR-P-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilitySupport {
    /// Fully supported natively on the active OS and enabled feature set.
    Supported,
    /// Available through an in-app fallback (e.g. custom-drawn menu on Linux without GTK).
    Degraded,
    /// Not available in the current environment or feature build.
    Unsupported,
}

/// Runtime capability report allowing applications to degrade gracefully without `cfg(target_os)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformCapabilities {
    file_dialogs: CapabilitySupport,
    native_menu: CapabilitySupport,
    tray_icon: CapabilitySupport,
    global_hotkeys: CapabilitySupport,
    notifications: CapabilitySupport,
    clipboard: CapabilitySupport,
    accessibility: CapabilitySupport,
    now_playing: CapabilitySupport,
}

impl PlatformCapabilities {
    /// Probes runtime service availability for the compiled platform and enabled features.
    #[must_use]
    pub const fn detect() -> Self {
        let file_dialogs = if cfg!(feature = "native-dialogs") {
            CapabilitySupport::Supported
        } else {
            CapabilitySupport::Degraded
        };
        let native_shell = if cfg!(all(
            feature = "native-shell",
            any(target_os = "macos", target_os = "windows")
        )) {
            CapabilitySupport::Supported
        } else {
            CapabilitySupport::Degraded
        };
        // 媒体面板：Windows 走 SMTC、macOS 走 MPNowPlayingInfoCenter，二者都依赖
        // `native-shell`；Linux 缺 MPRIS 后端，明确报 Degraded 而不是假装支持。
        let now_playing = if cfg!(all(
            feature = "native-shell",
            any(target_os = "macos", target_os = "windows")
        )) {
            CapabilitySupport::Supported
        } else if cfg!(target_os = "linux") {
            CapabilitySupport::Degraded
        } else {
            CapabilitySupport::Unsupported
        };
        let desktop = cfg!(any(
            target_os = "macos",
            target_os = "linux",
            target_os = "windows"
        ));
        Self {
            file_dialogs,
            native_menu: native_shell,
            tray_icon: native_shell,
            global_hotkeys: native_shell,
            // 当前原生通知通过 osascript / notify-send / cmd 子进程实现，尚未接入
            // UNUserNotificationCenter / WinRT Toast：按诚实能力矩阵上报 Degraded。
            notifications: if desktop {
                CapabilitySupport::Degraded
            } else {
                CapabilitySupport::Unsupported
            },
            clipboard: if desktop {
                CapabilitySupport::Supported
            } else {
                CapabilitySupport::Unsupported
            },
            accessibility: if desktop {
                CapabilitySupport::Supported
            } else {
                CapabilitySupport::Unsupported
            },
            now_playing,
        }
    }

    /// Native open/save/folder dialog availability.
    #[must_use]
    pub const fn file_dialogs(self) -> CapabilitySupport {
        self.file_dialogs
    }

    /// Native menu bar integration availability.
    #[must_use]
    pub const fn native_menu(self) -> CapabilitySupport {
        self.native_menu
    }

    /// System tray / menu-bar status item availability.
    #[must_use]
    pub const fn tray_icon(self) -> CapabilitySupport {
        self.tray_icon
    }

    /// OS-level global hotkey availability.
    #[must_use]
    pub const fn global_hotkeys(self) -> CapabilitySupport {
        self.global_hotkeys
    }

    /// Desktop notification availability.
    #[must_use]
    pub const fn notifications(self) -> CapabilitySupport {
        self.notifications
    }

    /// System clipboard availability.
    #[must_use]
    pub const fn clipboard(self) -> CapabilitySupport {
        self.clipboard
    }

    /// Native AccessKit accessibility tree availability.
    #[must_use]
    pub const fn accessibility(self) -> CapabilitySupport {
        self.accessibility
    }

    /// System media panel (Now Playing / 媒体键) availability.
    #[must_use]
    pub const fn now_playing(self) -> CapabilitySupport {
        self.now_playing
    }
}

/// 探测当前平台的原生窗口背景材质能力。
///
/// - Windows：经 `apex_desktop::windows::detect_capability()` 探测 Win11 SystemBackdrop（Mica/Acrylic）或 Win10 LegacyAcrylic；
/// - macOS：支持 `NSVisualEffectView` Vibrancy；
/// - 其他平台：返回 [`CapabilitySupport::Unsupported`]，调用方回退到纯色背景。
#[must_use]
pub fn backdrop_capability() -> CapabilitySupport {
    #[cfg(target_os = "windows")]
    {
        let cap = crate::windows::detect_capability();
        #[cfg(feature = "logging")]
        apex_base::log::debug!(
            target: "apex.platform",
            capability = ?cap,
            "probed Windows native backdrop capability"
        );
        match cap {
            crate::windows::BackdropCapability::Unsupported => CapabilitySupport::Unsupported,
            crate::windows::BackdropCapability::LegacyAcrylic
            | crate::windows::BackdropCapability::SystemBackdrop => CapabilitySupport::Supported,
        }
    }
    #[cfg(target_os = "macos")]
    {
        CapabilitySupport::Supported
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        CapabilitySupport::Unsupported
    }
}

/// 返回当前平台原生背景材质的可读描述（供启动诊断与跨平台对账使用）。
#[must_use]
pub fn backdrop_backend_label() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        match crate::windows::detect_capability() {
            crate::windows::BackdropCapability::SystemBackdrop => "windows-dwm-system-backdrop",
            crate::windows::BackdropCapability::LegacyAcrylic => "windows-dwm-legacy-acrylic",
            crate::windows::BackdropCapability::Unsupported => "windows-opaque-fallback",
        }
    }
    #[cfg(target_os = "macos")]
    {
        "macos-appkit-vibrancy"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "opaque-fallback"
    }
}

/// Errors raised by OS desktop service integrations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ServiceError {
    /// Capability is unavailable on the active platform or feature configuration.
    #[error("platform service '{0}' is unsupported in this build")]
    Unsupported(&'static str),
    /// Native OS service or helper command failed.
    #[error("platform service '{service}' failed: {detail}")]
    Failed {
        /// Service name.
        service: &'static str,
        /// Context message.
        detail: String,
    },
}

/// Extension filter entry displayed in a native file dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFilter {
    name: String,
    extensions: Vec<String>,
}

impl FileFilter {
    /// Creates a labeled file extension filter (e.g., `FileFilter::new("Markdown", ["md"])`).
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        extensions: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            extensions: extensions.into_iter().map(Into::into).collect(),
        }
    }

    /// Filter display label.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Accepted file extensions without leading dots.
    #[must_use]
    pub fn extensions(&self) -> &[String] {
        &self.extensions
    }
}

/// Declarative parameters for native open/save/folder dialogs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogSpec {
    title: String,
    directory: Option<PathBuf>,
    filters: Vec<FileFilter>,
}

impl FileDialogSpec {
    /// Creates a file dialog specification with `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            directory: None,
            filters: Vec::new(),
        }
    }

    /// Sets the starting directory for the dialog.
    #[must_use]
    pub fn with_directory(mut self, dir: impl Into<PathBuf>) -> Self {
        self.directory = Some(dir.into());
        self
    }

    /// Appends an extension filter.
    #[must_use]
    pub fn with_filter(mut self, filter: FileFilter) -> Self {
        self.filters.push(filter);
        self
    }

    /// Dialog window title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Optional initial directory.
    #[must_use]
    pub fn directory(&self) -> Option<&PathBuf> {
        self.directory.as_ref()
    }

    /// Configured extension filters.
    #[must_use]
    pub fn filters(&self) -> &[FileFilter] {
        &self.filters
    }
}

/// Single entry inside a native menu or tray menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemSpec {
    id: String,
    label: String,
    enabled: bool,
}

impl MenuItemSpec {
    /// Creates an enabled menu item dispatching action `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            enabled: true,
        }
    }

    /// Enables or disables the menu item.
    #[must_use]
    pub const fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Action identifier returned when activated.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// User-visible menu item title.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Returns whether the item is enabled.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Declarative menu group specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSpec {
    title: String,
    items: Vec<MenuItemSpec>,
}

impl MenuSpec {
    /// Creates a menu with `title` and ordered `items`.
    #[must_use]
    pub fn new(title: impl Into<String>, items: impl IntoIterator<Item = MenuItemSpec>) -> Self {
        Self {
            title: title.into(),
            items: items.into_iter().collect(),
        }
    }

    /// Menu title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Ordered menu items.
    #[must_use]
    pub fn items(&self) -> &[MenuItemSpec] {
        &self.items
    }
}

/// Declarative system tray / status-bar icon specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraySpec {
    tooltip: String,
    menu: MenuSpec,
}

impl TraySpec {
    /// Creates a tray icon specification with tooltip and attached context menu.
    #[must_use]
    pub fn new(tooltip: impl Into<String>, menu: MenuSpec) -> Self {
        Self {
            tooltip: tooltip.into(),
            menu,
        }
    }

    /// Hover tooltip text.
    #[must_use]
    pub fn tooltip(&self) -> &str {
        &self.tooltip
    }

    /// Context menu attached to the tray icon.
    #[must_use]
    pub const fn menu(&self) -> &MenuSpec {
        &self.menu
    }
}

/// Declarative global hotkey registration specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutSpec {
    id: String,
    key: String,
    ctrl: bool,
    alt: bool,
    shift: bool,
    super_key: bool,
}

impl ShortcutSpec {
    /// Creates a global shortcut targeting action `id` and key name `key`.
    #[must_use]
    pub fn new(id: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            ctrl: false,
            alt: false,
            shift: false,
            super_key: false,
        }
    }

    /// Requires Control modifier.
    #[must_use]
    pub const fn with_ctrl(mut self, ctrl: bool) -> Self {
        self.ctrl = ctrl;
        self
    }

    /// Requires Alt/Option modifier.
    #[must_use]
    pub const fn with_alt(mut self, alt: bool) -> Self {
        self.alt = alt;
        self
    }

    /// Requires Shift modifier.
    #[must_use]
    pub const fn with_shift(mut self, shift: bool) -> Self {
        self.shift = shift;
        self
    }

    /// Requires Super/Command/Win modifier.
    #[must_use]
    pub const fn with_super(mut self, super_key: bool) -> Self {
        self.super_key = super_key;
        self
    }

    /// Action identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Logical key name.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Control modifier flag.
    #[must_use]
    pub const fn ctrl(&self) -> bool {
        self.ctrl
    }

    /// Alt modifier flag.
    #[must_use]
    pub const fn alt(&self) -> bool {
        self.alt
    }

    /// Shift modifier flag.
    #[must_use]
    pub const fn shift(&self) -> bool {
        self.shift
    }

    /// Super/Command modifier flag.
    #[must_use]
    pub const fn super_key(&self) -> bool {
        self.super_key
    }
}

/// 通知交互动作按钮（#90）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationAction {
    id: String,
    label: String,
}

impl NotificationAction {
    /// 构造通知交互按钮。
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }

    /// 动作唯一标识。
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 动作显示标签。
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
}

/// 通知点击/操作回传事件（#90）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationResponse {
    identifier: String,
    action_id: String,
}

impl NotificationResponse {
    /// 构造通知交互响应。
    #[must_use]
    pub fn new(identifier: impl Into<String>, action_id: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            action_id: action_id.into(),
        }
    }

    /// 通知唯一标识。
    #[must_use]
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// 被点击的动作 ID（主卡片点击为 `"default"`）。
    #[must_use]
    pub fn action_id(&self) -> &str {
        &self.action_id
    }
}

/// Desktop user notification payload (compatible with `NotificationSpec::new(title, body)` plus
/// interactive actions, identifier replacement, grouping, silence, timeout, and progress — #90).
#[derive(Debug, Clone, PartialEq, apex_macros::Builder, apex_macros::Validate)]
pub struct NotificationSpec {
    #[validate(not_empty)]
    title: String,
    body: String,
    #[apex(default)]
    identifier: Option<String>,
    #[apex(default)]
    group: Option<String>,
    #[apex(default)]
    silent: bool,
    #[apex(default)]
    timeout_ms: Option<u32>,
    #[apex(default)]
    actions: Vec<NotificationAction>,
    #[apex(default)]
    progress: Option<f32>,
}

impl std::fmt::Display for NotificationSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "NotificationSpec {{ title: {}, body: {} }}",
            self.title, self.body
        )
    }
}

impl NotificationSpec {
    /// Creates a desktop notification with `title` and `body`.
    #[must_use]
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            identifier: None,
            group: None,
            silent: false,
            timeout_ms: None,
            actions: Vec::new(),
            progress: None,
        }
    }

    /// Notification heading.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Notification message body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// 设置用于同 ID 替换/撤回的稳定通知标识符。
    #[must_use]
    pub fn with_identifier(mut self, id: impl Into<String>) -> Self {
        self.identifier = Some(id.into());
        self
    }

    /// 设置通知折叠分组名。
    #[must_use]
    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// 设置静音投递标志。
    #[must_use]
    pub const fn with_silent(mut self, silent: bool) -> Self {
        self.silent = silent;
        self
    }

    /// 设置超时毫秒（`Some(0)` 表示常驻）。
    #[must_use]
    pub const fn with_timeout_ms(mut self, timeout_ms: u32) -> Self {
        self.timeout_ms = Some(timeout_ms);
        self
    }

    /// 追加交互动作按钮（上限 4 个）。
    #[must_use]
    pub fn with_action(mut self, action: NotificationAction) -> Self {
        if self.actions.len() < 4 {
            self.actions.push(action);
        }
        self
    }

    /// 设置进度值（自动钳制在 `0.0..=1.0`）。
    #[must_use]
    pub fn with_progress(mut self, progress: f32) -> Self {
        if progress.is_finite() {
            self.progress = Some(progress.clamp(0.0, 1.0));
        }
        self
    }

    /// 通知标识符。
    #[must_use]
    pub fn identifier(&self) -> Option<&str> {
        self.identifier.as_deref()
    }

    /// 通知分组。
    #[must_use]
    pub fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// 是否静音。
    #[must_use]
    pub const fn is_silent(&self) -> bool {
        self.silent
    }

    /// 超时毫秒。
    #[must_use]
    pub const fn timeout_ms(&self) -> Option<u32> {
        self.timeout_ms
    }

    /// 交互动作按钮列表。
    #[must_use]
    pub fn actions(&self) -> &[NotificationAction] {
        &self.actions
    }

    /// 进度值。
    #[must_use]
    pub const fn progress(&self) -> Option<f32> {
        self.progress
    }
}

/// 交互式通知服务契约（支持替换、撤回与点击响应轮询，#90）。
pub trait NotificationService: Send {
    /// 发送或替换一条通知，返回生效的稳定标识符。
    ///
    /// # Errors
    /// 参数非法或底层通知服务不可用时返回 [`ServiceError`]。
    fn notify_with(&mut self, spec: NotificationSpec) -> Result<String, ServiceError>;

    /// 轮询最近一次用户点击通知/动作按钮的响应。
    fn poll_notification_response(&mut self) -> Option<NotificationResponse>;

    /// 撤回指定标识符的活跃通知。
    ///
    /// # Errors
    /// 底层服务拒绝或不支持时返回 [`ServiceError`]。
    fn dismiss(&mut self, identifier: &str) -> Result<(), ServiceError>;
}

/// 确定性无头交互通知服务（记录活跃通知、支持同 ID 替换、撤回与点击响应回放）。
#[derive(Debug, Default)]
pub struct HeadlessNotificationService {
    next_id: u64,
    active: std::collections::BTreeMap<String, NotificationSpec>,
    responses: std::collections::VecDeque<NotificationResponse>,
}

impl HeadlessNotificationService {
    /// 模拟用户点击某条通知的指定动作并入队待应用轮询。
    pub fn simulate_response(
        &mut self,
        identifier: impl Into<String>,
        action_id: impl Into<String>,
    ) {
        self.responses
            .push_back(NotificationResponse::new(identifier, action_id));
    }

    /// 查询当前未撤回的活跃通知数。
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.active.len()
    }
}

impl NotificationService for HeadlessNotificationService {
    fn notify_with(&mut self, spec: NotificationSpec) -> Result<String, ServiceError> {
        if spec.title().trim().is_empty() {
            return Err(ServiceError::Failed {
                service: "notify_with",
                detail: String::from("notification title must not be empty"),
            });
        }
        let id = spec.identifier().map_or_else(
            || {
                self.next_id += 1;
                format!("notif-{}", self.next_id)
            },
            str::to_owned,
        );
        self.active.insert(id.clone(), spec);
        Ok(id)
    }

    fn poll_notification_response(&mut self) -> Option<NotificationResponse> {
        self.responses.pop_front()
    }

    fn dismiss(&mut self, identifier: &str) -> Result<(), ServiceError> {
        self.active.remove(identifier);
        Ok(())
    }
}

/// Escapes backslashes, quotes, and strips control characters from OS notification strings so
/// 桌面通知权限四态模型（CPUI `cpui.notify.permission` 对标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationPermission {
    /// 用户已明确授权通知展示。
    Granted,
    /// 用户已明确拒绝通知展示。
    Denied,
    /// 尚未请求或由系统按策略决定。
    NotDetermined,
    /// 当前运行环境不支持原生通知。
    Unsupported,
}

/// 跨线程共享通知状态与响应队列（CPUI `cpui.notify.shared-state` 对标）。
#[derive(Debug, Clone)]
pub struct SharedNotificationState {
    inner: std::sync::Arc<std::sync::Mutex<SharedNotificationInner>>,
}

#[derive(Debug)]
struct SharedNotificationInner {
    permission: NotificationPermission,
    delivered: Vec<NotificationSpec>,
    responses: VecDeque<NotificationResponse>,
}

impl Default for SharedNotificationState {
    fn default() -> Self {
        Self::new(NotificationPermission::NotDetermined)
    }
}

impl SharedNotificationState {
    /// 以指定初始权限构造跨线程共享通知状态。
    #[must_use]
    pub fn new(permission: NotificationPermission) -> Self {
        Self {
            inner: std::sync::Arc::new(std::sync::Mutex::new(SharedNotificationInner {
                permission,
                delivered: Vec::new(),
                responses: VecDeque::new(),
            })),
        }
    }

    /// 读取当前通知权限状态。
    #[must_use]
    pub fn permission(&self) -> NotificationPermission {
        self.inner
            .lock()
            .map_or(NotificationPermission::Unsupported, |g| g.permission)
    }

    /// 更新通知权限状态。
    pub fn set_permission(&self, permission: NotificationPermission) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.permission = permission;
        }
    }

    /// 记录一条已投递通知（权限为 `Denied` / `Unsupported` 时显式拒绝）。
    ///
    /// # Errors
    /// 权限为 `Denied` 或 `Unsupported` 时返回 [`ServiceError::Unsupported`]。
    pub fn record_delivery(&self, spec: NotificationSpec) -> Result<(), ServiceError> {
        let mut guard = self.inner.lock().map_err(|_| ServiceError::Failed {
            service: "notification",
            detail: String::from("shared notification lock poisoned"),
        })?;
        if matches!(
            guard.permission,
            NotificationPermission::Denied | NotificationPermission::Unsupported
        ) {
            return Err(ServiceError::Unsupported("notifications-denied"));
        }
        guard.delivered.push(spec);
        Ok(())
    }

    /// 推入一条用户交互回调响应。
    pub fn push_response(&self, response: NotificationResponse) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.responses.push_back(response);
        }
    }

    /// 拉取全部待处理的用户交互响应。
    #[must_use]
    pub fn drain_responses(&self) -> Vec<NotificationResponse> {
        self.inner
            .lock()
            .map_or_else(|_| Vec::new(), |mut g| g.responses.drain(..).collect())
    }

    /// 返回累计投递通知数量。
    #[must_use]
    pub fn delivered_count(&self) -> usize {
        self.inner.lock().map_or(0, |g| g.delivered.len())
    }
}

/// 零重依赖的本地日历日期快照（CPUI `cpui.platform.local-date` 对标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDateSnapshot {
    year: i32,
    month: u8,
    day: u8,
    weekday_sun0: u8,
}

impl LocalDateSnapshot {
    /// 公历年份（如 `2026`）。
    #[must_use]
    pub const fn year(self) -> i32 {
        self.year
    }

    /// 月份（`1..=12`）。
    #[must_use]
    pub const fn month(self) -> u8 {
        self.month
    }

    /// 日（`1..=31`）。
    #[must_use]
    pub const fn day(self) -> u8 {
        self.day
    }

    /// 星期（`0 = Sunday ..= 6 = Saturday`）。
    #[must_use]
    pub const fn weekday_sun0(self) -> u8 {
        self.weekday_sun0
    }
}

/// 从 `SystemTime` 计算当前 UTC 日历日期（Howard Hinnant 确定性历法算法，无外部时区库依赖）。
#[must_use]
pub fn local_date_snapshot() -> LocalDateSnapshot {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let weekday_sun0 = ((days + 4).rem_euclid(7)) as u8;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    let year = (y + i64::from(m <= 2)) as i32;
    LocalDateSnapshot {
        year,
        month: m,
        day: d,
        weekday_sun0,
    }
}

/// 读取当前进程所属用户名/标识（优先 `USER` / `USERNAME`，空时回退 `"unknown"`）。
#[must_use]
pub fn current_user_id() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| String::from("unknown"))
}

/// 为 Windows WinRT `ToastGeneric` 构造带完整 XML 实体转义的通知载荷（防注入，替代 `cmd /C echo`）。
#[must_use]
pub fn build_windows_toast_xml(spec: &NotificationSpec) -> String {
    fn escape_xml(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        for ch in raw.chars() {
            match ch {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\'' => out.push_str("&apos;"),
                c if c.is_control() && c != '\n' && c != '\t' => {}
                c => out.push(c),
            }
        }
        out
    }
    let title = escape_xml(spec.title());
    let body = escape_xml(spec.body());
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{title}</text><text>{body}</text></binding></visual></toast>"
    )
}

/// Sanitizes plain notification strings for direct argv delivery (e.g. Linux `notify-send --`)
/// by stripping control characters without adding shell/AppleScript backslash escapes.
#[must_use]
pub fn sanitize_plain_notification_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\n' | '\r' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Escapes backslashes, quotes, and strips control characters from OS notification strings so
/// shell/AppleScript/PowerShell launchers cannot be injected (`docs/IMPLEMENTATION.md` §5.9).
#[must_use]
pub fn escape_notification_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Negotiated cross-application drag-and-drop operation effect (`#73`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DragEffect {
    /// Target refuses the drop.
    #[default]
    None,
    /// Copy data into target.
    Copy,
    /// Move data from source to target.
    Move,
    /// Link/reference source in target.
    Link,
}

/// Cross-application multi-MIME drag-and-drop transfer payload carrying plain text, HTML,
/// file URIs, and custom MIME buffers with target effect negotiation (`#73`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DragDataTransfer {
    plain_text: Option<String>,
    html: Option<String>,
    files: Vec<PathBuf>,
    custom_mimes: BTreeMap<String, Vec<u8>>,
}

impl DragDataTransfer {
    /// Creates an empty cross-app drag transfer container.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `text/plain` representation.
    #[must_use]
    pub fn with_plain_text(mut self, text: impl Into<String>) -> Self {
        self.plain_text = Some(text.into());
        self
    }

    /// Sets `text/html` representation.
    #[must_use]
    pub fn with_html(mut self, html: impl Into<String>) -> Self {
        self.html = Some(html.into());
        self
    }

    /// Appends a file path (`text/uri-list`).
    #[must_use]
    pub fn with_file(mut self, path: PathBuf) -> Self {
        self.files.push(path);
        self
    }

    /// Stores an arbitrary custom MIME payload (e.g., `"application/x-apex-node"`).
    pub fn insert_mime(&mut self, mime: impl Into<String>, bytes: Vec<u8>) {
        self.custom_mimes.insert(mime.into(), bytes);
    }

    /// Returns `text/plain` payload if present.
    #[must_use]
    pub fn plain_text(&self) -> Option<&str> {
        self.plain_text.as_deref()
    }

    /// Returns `text/html` payload if present.
    #[must_use]
    pub fn html(&self) -> Option<&str> {
        self.html.as_deref()
    }

    /// Returns dropped/dragged file paths.
    #[must_use]
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Reads a custom MIME payload by media type.
    #[must_use]
    pub fn mime(&self, mime: &str) -> Option<&[u8]> {
        self.custom_mimes.get(mime).map(Vec::as_slice)
    }

    /// Negotiates the agreed [`DragEffect`] between the source preference and target allowed list.
    #[must_use]
    pub fn negotiate_effect(
        &self,
        preferred: DragEffect,
        target_allowed: &[DragEffect],
    ) -> DragEffect {
        if preferred != DragEffect::None && target_allowed.contains(&preferred) {
            preferred
        } else {
            DragEffect::None
        }
    }
}

/// Narrow testable abstraction over native OS desktop services (dialogs & notifications).
pub trait SystemServices {
    /// Returns platform capability availability.
    fn capabilities(&self) -> PlatformCapabilities;

    /// Opens a native single-file chooser dialog.
    ///
    /// # Errors
    /// Returns [`ServiceError`] when unsupported or OS dialog invocation fails.
    fn pick_file(&mut self, spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError>;

    /// Opens a native save-file dialog.
    ///
    /// # Errors
    /// Returns [`ServiceError`] when unsupported or OS dialog invocation fails.
    fn save_file(&mut self, spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError>;

    /// Opens a native folder picker dialog.
    ///
    /// # Errors
    /// Returns [`ServiceError`] when unsupported or OS dialog invocation fails.
    fn pick_folder(&mut self, spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError>;

    /// Sends a desktop notification.
    ///
    /// # Errors
    /// Returns [`ServiceError`] when delivery fails.
    fn notify(&mut self, spec: &NotificationSpec) -> Result<(), ServiceError>;
}

/// Real OS implementation of [`SystemServices`] backed by optional `rfd` dialogs and safe OS notification launchers.
#[derive(Debug, Default)]
pub struct NativeServices;

impl SystemServices for NativeServices {
    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities::detect()
    }

    fn pick_file(&mut self, spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError> {
        #[cfg(feature = "native-dialogs")]
        {
            Ok(build_rfd_dialog(spec).pick_file())
        }
        #[cfg(not(feature = "native-dialogs"))]
        {
            let _ = spec;
            Err(ServiceError::Unsupported("native-dialogs"))
        }
    }

    fn save_file(&mut self, spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError> {
        #[cfg(feature = "native-dialogs")]
        {
            Ok(build_rfd_dialog(spec).save_file())
        }
        #[cfg(not(feature = "native-dialogs"))]
        {
            let _ = spec;
            Err(ServiceError::Unsupported("native-dialogs"))
        }
    }

    fn pick_folder(&mut self, spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError> {
        #[cfg(feature = "native-dialogs")]
        {
            Ok(build_rfd_dialog(spec).pick_folder())
        }
        #[cfg(not(feature = "native-dialogs"))]
        {
            let _ = spec;
            Err(ServiceError::Unsupported("native-dialogs"))
        }
    }

    fn notify(&mut self, spec: &NotificationSpec) -> Result<(), ServiceError> {
        #[cfg(target_os = "macos")]
        let status = {
            let title = escape_notification_text(spec.title());
            let body = escape_notification_text(spec.body());
            Command::new("osascript")
                .args([
                    "-e",
                    &format!("display notification \"{body}\" with title \"{title}\""),
                ])
                .status()
        };
        #[cfg(target_os = "linux")]
        let status = {
            // `notify-send` 通过 argv 直接传参且用 `--` 终止选项解析，无需反斜杠转义双引号。
            let title = sanitize_plain_notification_text(spec.title());
            let body = sanitize_plain_notification_text(spec.body());
            Command::new("notify-send")
                .args(["--", &title, &body])
                .status()
        };
        #[cfg(target_os = "windows")]
        let status = {
            let xml = build_windows_toast_xml(spec);
            let script = format!(
                "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
                 [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null; \
                 $xml = New-Object Windows.Data.Xml.Dom.XmlDocument; \
                 $xml.LoadXml('{}'); \
                 $toast = [Windows.UI.Notifications.ToastNotification]::new($xml); \
                 [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Apex.Desktop.App').Show($toast)",
                xml.replace('\'', "''")
            );
            Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .status()
        };
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            let _ = spec;
            return Err(ServiceError::Unsupported("notification"));
        }
        #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
        match status {
            Ok(code) if code.success() => Ok(()),
            Ok(code) => Err(ServiceError::Failed {
                service: "notification",
                detail: format!("exit status {code}"),
            }),
            Err(err) => Err(ServiceError::Failed {
                service: "notification",
                detail: err.to_string(),
            }),
        }
    }
}

#[cfg(feature = "native-dialogs")]
fn build_rfd_dialog(spec: &FileDialogSpec) -> rfd::FileDialog {
    let mut dialog = rfd::FileDialog::new().set_title(spec.title());
    if let Some(dir) = spec.directory() {
        dialog = dialog.set_directory(dir);
    }
    for filter in spec.filters() {
        let exts: Vec<&str> = filter.extensions().iter().map(String::as_str).collect();
        dialog = dialog.add_filter(filter.name(), &exts);
    }
    dialog
}

/// 任务栏/Dock 进度状态（`SUPPLEMENT_AND_OPTIMIZATION.md` §3.3 / #80）。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum TaskbarProgressState {
    /// 清除进度指示。
    #[default]
    None,
    /// 不确定进度（脉冲动画）。
    Indeterminate,
    /// 正常进度（`0.0..=1.0`）。
    Normal(f32),
    /// 暂停进度（`0.0..=1.0`）。
    Paused(f32),
    /// 错误状态进度（`0.0..=1.0`）。
    Error(f32),
}

/// 三平台桌面壳层集成契约：Dock 徽章、任务栏进度、登录自启与文件/协议关联（§3.3 / #80）。
pub trait DesktopIntegrationService {
    /// 设置或清除应用图标徽章（传 `None` 清除）。
    ///
    /// # Errors
    /// 平台不支持时返回 [`ServiceError::Unsupported`]。
    fn set_dock_badge(
        &mut self,
        badge: Option<&crate::platform::DockBadgeSpec>,
    ) -> Result<(), ServiceError>;

    /// 更新任务栏进度条状态（Windows `ITaskbarList3`，macOS/Linux 显式降级）。
    ///
    /// # Errors
    /// 平台不支持时返回 [`ServiceError::Unsupported`]。
    fn set_taskbar_progress(&mut self, state: TaskbarProgressState) -> Result<(), ServiceError>;

    /// 启用或撤销系统登录自启（可撤销开关）。
    ///
    /// # Errors
    /// 平台不支持或写入失败时返回 [`ServiceError`]。
    fn set_auto_launch(
        &mut self,
        policy: &crate::platform::AutoLaunchPolicy,
    ) -> Result<(), ServiceError>;

    /// 注册文件扩展名关联与自定义 URL Scheme（如 `apex://`）。
    ///
    /// # Errors
    /// 参数非法或平台不支持时返回 [`ServiceError`]。
    fn register_shell_integrations(
        &mut self,
        associations: &[crate::platform::FileAssociationSpec],
        schemes: &[crate::platform::UrlSchemeSpec],
    ) -> Result<(), ServiceError>;
}

/// 无头确定性桌面集成服务（供自动化测试验证徽章、任务栏进度、登录自启与深链注册）。
#[derive(Debug, Default, Clone)]
pub struct HeadlessDesktopIntegration {
    badge: Option<String>,
    progress: TaskbarProgressState,
    auto_launch_enabled: bool,
    associations: Vec<String>,
    schemes: Vec<String>,
}

impl HeadlessDesktopIntegration {
    /// 当前徽章文本。
    #[must_use]
    pub fn badge(&self) -> Option<&str> {
        self.badge.as_deref()
    }

    /// 当前任务栏进度状态。
    #[must_use]
    pub const fn progress(&self) -> TaskbarProgressState {
        self.progress
    }

    /// 当前是否开启登录自启。
    #[must_use]
    pub const fn auto_launch_enabled(&self) -> bool {
        self.auto_launch_enabled
    }

    /// 已注册的文件扩展名关联列表。
    #[must_use]
    pub fn associations(&self) -> &[String] {
        &self.associations
    }

    /// 已注册的自定义 URL Scheme 列表。
    #[must_use]
    pub fn schemes(&self) -> &[String] {
        &self.schemes
    }
}

impl DesktopIntegrationService for HeadlessDesktopIntegration {
    fn set_dock_badge(
        &mut self,
        badge: Option<&crate::platform::DockBadgeSpec>,
    ) -> Result<(), ServiceError> {
        self.badge = badge.map(|b| b.label().to_owned());
        Ok(())
    }

    fn set_taskbar_progress(&mut self, state: TaskbarProgressState) -> Result<(), ServiceError> {
        self.progress = state;
        Ok(())
    }

    fn set_auto_launch(
        &mut self,
        policy: &crate::platform::AutoLaunchPolicy,
    ) -> Result<(), ServiceError> {
        self.auto_launch_enabled = policy.is_enabled();
        Ok(())
    }

    fn register_shell_integrations(
        &mut self,
        associations: &[crate::platform::FileAssociationSpec],
        schemes: &[crate::platform::UrlSchemeSpec],
    ) -> Result<(), ServiceError> {
        self.associations = associations
            .iter()
            .map(|a| a.extension().to_owned())
            .collect();
        self.schemes = schemes.iter().map(|s| s.scheme().to_owned()).collect();
        Ok(())
    }
}

/// 原生桌面壳层集成实现：严格按平台能力边界返回明确结果（Linux 诚实返回 `Unsupported`）。
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeDesktopIntegration;

impl DesktopIntegrationService for NativeDesktopIntegration {
    fn set_dock_badge(
        &mut self,
        _badge: Option<&crate::platform::DockBadgeSpec>,
    ) -> Result<(), ServiceError> {
        Err(ServiceError::Unsupported("desktop_integration.dock_badge"))
    }

    fn set_taskbar_progress(&mut self, _state: TaskbarProgressState) -> Result<(), ServiceError> {
        Err(ServiceError::Unsupported(
            "desktop_integration.taskbar_progress",
        ))
    }

    fn set_auto_launch(
        &mut self,
        _policy: &crate::platform::AutoLaunchPolicy,
    ) -> Result<(), ServiceError> {
        Err(ServiceError::Unsupported("desktop_integration.auto_launch"))
    }

    fn register_shell_integrations(
        &mut self,
        _associations: &[crate::platform::FileAssociationSpec],
        _schemes: &[crate::platform::UrlSchemeSpec],
    ) -> Result<(), ServiceError> {
        Err(ServiceError::Unsupported(
            "desktop_integration.shell_integrations",
        ))
    }
}

/// Native shell integration handle holding OS menu bar, tray icon, and global hotkeys
/// (activated under `native-shell` on macOS/Windows; degrades cleanly on Linux).
#[derive(Default)]
pub struct NativeShell {
    #[cfg(all(
        feature = "native-shell",
        any(target_os = "macos", target_os = "windows")
    ))]
    menus: Vec<muda::Menu>,
    #[cfg(all(
        feature = "native-shell",
        any(target_os = "macos", target_os = "windows")
    ))]
    trays: Vec<tray_icon::TrayIcon>,
    #[cfg(all(
        feature = "native-shell",
        any(target_os = "macos", target_os = "windows")
    ))]
    hotkey_manager: Option<global_hotkey::GlobalHotKeyManager>,
    #[cfg(all(
        feature = "native-shell",
        any(target_os = "macos", target_os = "windows")
    ))]
    hotkey_ids: BTreeMap<u32, String>,
    registered_menus: Vec<MenuSpec>,
    registered_trays: Vec<TraySpec>,
    registered_shortcuts: Vec<ShortcutSpec>,
}

impl NativeShell {
    /// Creates an empty native shell integration manager.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a native menu specification (backed by `muda` on macOS/Windows under `native-shell`).
    ///
    /// # Errors
    /// Returns [`ServiceError`] if native menu construction fails.
    pub fn install_menu(&mut self, spec: MenuSpec) -> Result<(), ServiceError> {
        #[cfg(feature = "logging")]
        apex_base::log::debug!(
            target: "crate::platform::services",
            title = spec.title(),
            items = spec.items().len(),
            "installing native menu"
        );
        #[cfg(all(
            feature = "native-shell",
            any(target_os = "macos", target_os = "windows")
        ))]
        {
            let menu = build_muda_menu(&spec)?;
            self.menus.push(menu);
        }
        self.registered_menus.push(spec);
        Ok(())
    }

    /// Registers a system tray icon and its context menu (backed by `tray-icon` on macOS/Windows
    /// under `native-shell`; degrades cleanly on Linux where tray specs are stored for fallback UI).
    ///
    /// # Errors
    /// Returns [`ServiceError`] if native tray creation fails.
    pub fn install_tray(&mut self, spec: TraySpec) -> Result<(), ServiceError> {
        #[cfg(feature = "logging")]
        apex_base::log::debug!(
            target: "crate::platform::services",
            tooltip = spec.tooltip(),
            items = spec.menu().items().len(),
            "installing system tray"
        );
        #[cfg(all(
            feature = "native-shell",
            any(target_os = "macos", target_os = "windows")
        ))]
        {
            let menu = build_muda_menu(spec.menu())?;
            let tray = tray_icon::TrayIconBuilder::new()
                .with_tooltip(spec.tooltip())
                .with_menu(Box::new(menu))
                .build()
                .map_err(|err| ServiceError::Failed {
                    service: "system-tray",
                    detail: err.to_string(),
                })?;
            self.trays.push(tray);
        }
        self.registered_trays.push(spec);
        Ok(())
    }

    /// Registers a global hotkey specification (`global-hotkey` on macOS/Windows under `native-shell`).
    ///
    /// # Errors
    /// Returns [`ServiceError`] when hotkey registration fails.
    pub fn register_shortcut(&mut self, spec: ShortcutSpec) -> Result<(), ServiceError> {
        #[cfg(feature = "logging")]
        apex_base::log::debug!(
            target: "crate::platform::services",
            id = spec.id(),
            key = spec.key(),
            "registering global shortcut"
        );
        #[cfg(all(
            feature = "native-shell",
            any(target_os = "macos", target_os = "windows")
        ))]
        {
            use global_hotkey::hotkey::{HotKey, Modifiers};
            let mut mods = Modifiers::empty();
            if spec.ctrl() {
                mods |= Modifiers::CONTROL;
            }
            if spec.alt() {
                mods |= Modifiers::ALT;
            }
            if spec.shift() {
                mods |= Modifiers::SHIFT;
            }
            if spec.super_key() {
                mods |= Modifiers::META;
            }
            let code = parse_hotkey_code(spec.key()).ok_or_else(|| ServiceError::Failed {
                service: "global-hotkey",
                detail: format!("unsupported global hotkey '{}'", spec.key()),
            })?;
            let hotkey = HotKey::new(Some(mods), code);
            if self.hotkey_manager.is_none() {
                let mgr = global_hotkey::GlobalHotKeyManager::new().map_err(|err| {
                    ServiceError::Failed {
                        service: "global-hotkey",
                        detail: err.to_string(),
                    }
                })?;
                self.hotkey_manager = Some(mgr);
            }
            if let Some(mgr) = &self.hotkey_manager {
                mgr.register(hotkey).map_err(|err| ServiceError::Failed {
                    service: "global-hotkey",
                    detail: err.to_string(),
                })?;
                self.hotkey_ids.insert(hotkey.id(), spec.id().to_owned());
            }
        }
        self.registered_shortcuts.push(spec);
        Ok(())
    }

    /// Polls any pending native menu or global hotkey action IDs triggered since the last poll.
    #[must_use]
    pub fn poll_actions(&self) -> Vec<String> {
        #[cfg(all(
            feature = "native-shell",
            any(target_os = "macos", target_os = "windows")
        ))]
        {
            let mut actions = Vec::new();
            while let Ok(ev) = muda::MenuEvent::receiver().try_recv() {
                actions.push(ev.id.0);
            }
            while let Ok(ev) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
                if let Some(action_id) = self.hotkey_ids.get(&ev.id) {
                    actions.push(action_id.clone());
                }
            }
            actions
        }
        #[cfg(not(all(
            feature = "native-shell",
            any(target_os = "macos", target_os = "windows")
        )))]
        {
            Vec::new()
        }
    }

    /// Registered menu specifications (available for custom-drawn fallback menus on Linux).
    #[must_use]
    pub fn menus(&self) -> &[MenuSpec] {
        &self.registered_menus
    }

    /// Registered system tray specifications.
    #[must_use]
    pub fn trays(&self) -> &[TraySpec] {
        &self.registered_trays
    }

    /// Registered global shortcut specifications.
    #[must_use]
    pub fn shortcuts(&self) -> &[ShortcutSpec] {
        &self.registered_shortcuts
    }
}

#[cfg(all(
    feature = "native-shell",
    any(target_os = "macos", target_os = "windows")
))]
fn build_muda_menu(spec: &MenuSpec) -> Result<muda::Menu, ServiceError> {
    // macOS AppKit `muda::Menu::new()` 内部会断言主线程，提前安全守卫避免非主线程 panic。
    #[cfg(target_os = "macos")]
    if objc2::MainThreadMarker::new().is_none() {
        return Err(ServiceError::Failed {
            service: "native-menu",
            detail: String::from("macOS AppKit menu requires the main thread"),
        });
    }
    let menu = muda::Menu::new();
    let submenu = muda::Submenu::new(spec.title(), true);
    for item in spec.items() {
        let entry = muda::MenuItem::with_id(item.id(), item.label(), item.is_enabled(), None);
        submenu.append(&entry).map_err(|err| ServiceError::Failed {
            service: "native-menu",
            detail: err.to_string(),
        })?;
    }
    menu.append(&submenu).map_err(|err| ServiceError::Failed {
        service: "native-menu",
        detail: err.to_string(),
    })?;
    Ok(menu)
}

#[cfg(all(
    feature = "native-shell",
    any(target_os = "macos", target_os = "windows")
))]
fn parse_hotkey_code(raw: &str) -> Option<global_hotkey::hotkey::Code> {
    use global_hotkey::hotkey::Code;
    match raw.trim().to_ascii_lowercase().as_str() {
        "a" => Some(Code::KeyA),
        "b" => Some(Code::KeyB),
        "c" => Some(Code::KeyC),
        "d" => Some(Code::KeyD),
        "e" => Some(Code::KeyE),
        "f" => Some(Code::KeyF),
        "g" => Some(Code::KeyG),
        "h" => Some(Code::KeyH),
        "k" => Some(Code::KeyK),
        "n" => Some(Code::KeyN),
        "o" => Some(Code::KeyO),
        "p" => Some(Code::KeyP),
        "q" => Some(Code::KeyQ),
        "r" => Some(Code::KeyR),
        "s" => Some(Code::KeyS),
        "t" => Some(Code::KeyT),
        "w" => Some(Code::KeyW),
        "space" => Some(Code::Space),
        _ => None,
    }
}

/// Deterministic headless [`SystemServices`] double for automated tests without OS dialogs.
#[derive(Debug, Default)]
pub struct HeadlessServices {
    picked_files: VecDeque<Option<PathBuf>>,
    saved_files: VecDeque<Option<PathBuf>>,
    picked_folders: VecDeque<Option<PathBuf>>,
    notifications: Vec<NotificationSpec>,
}

impl HeadlessServices {
    /// Creates an empty headless services double.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues the next result returned by [`Self::pick_file`].
    pub fn queue_picked_file(&mut self, path: Option<PathBuf>) {
        self.picked_files.push_back(path);
    }

    /// Queues the next result returned by [`Self::save_file`].
    pub fn queue_saved_file(&mut self, path: Option<PathBuf>) {
        self.saved_files.push_back(path);
    }

    /// Queues the next result returned by [`Self::pick_folder`].
    pub fn queue_picked_folder(&mut self, path: Option<PathBuf>) {
        self.picked_folders.push_back(path);
    }

    /// Returns all notifications recorded through [`Self::notify`].
    #[must_use]
    pub fn sent_notifications(&self) -> &[NotificationSpec] {
        &self.notifications
    }
}

impl SystemServices for HeadlessServices {
    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities::detect()
    }

    fn pick_file(&mut self, _spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError> {
        Ok(self.picked_files.pop_front().flatten())
    }

    fn save_file(&mut self, _spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError> {
        Ok(self.saved_files.pop_front().flatten())
    }

    fn pick_folder(&mut self, _spec: &FileDialogSpec) -> Result<Option<PathBuf>, ServiceError> {
        Ok(self.picked_folders.pop_front().flatten())
    }

    fn notify(&mut self, spec: &NotificationSpec) -> Result<(), ServiceError> {
        self.notifications.push(spec.clone());
        Ok(())
    }
}

#[cfg(test)]
#[path = "services_tests.rs"]
mod tests;
