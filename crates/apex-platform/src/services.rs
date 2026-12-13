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
        Self {
            file_dialogs,
            native_menu: native_shell,
            tray_icon: native_shell,
            global_hotkeys: native_shell,
            notifications: CapabilitySupport::Supported,
            clipboard: CapabilitySupport::Supported,
            accessibility: CapabilitySupport::Supported,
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

/// Desktop user notification payload.
#[derive(
    Debug, Clone, PartialEq, Eq, apex_macros::Builder, apex_macros::Validate, apex_macros::ToString,
)]
pub struct NotificationSpec {
    #[validate(not_empty)]
    title: String,
    body: String,
}

impl NotificationSpec {
    /// Creates a desktop notification with `title` and `body`.
    #[must_use]
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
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
        let title = escape_notification_text(spec.title());
        let body = escape_notification_text(spec.body());
        #[cfg(target_os = "macos")]
        let status = Command::new("osascript")
            .args([
                "-e",
                &format!("display notification \"{body}\" with title \"{title}\""),
            ])
            .status();
        #[cfg(target_os = "linux")]
        let status = Command::new("notify-send").args([&title, &body]).status();
        #[cfg(target_os = "windows")]
        let status = Command::new("cmd")
            .args(["/C", "echo", &format!("{title}: {body}")])
            .status();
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
        apex_log::debug!(
            target: "apex_platform::services",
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
        apex_log::debug!(
            target: "apex_platform::services",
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
        apex_log::debug!(
            target: "apex_platform::services",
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
