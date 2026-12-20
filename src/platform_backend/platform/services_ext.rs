//! 扩展桌面平台服务契约（`SystemServicesExt`）与 Windows Toast 通知回退（见 §6.9.1(4) & §9.6）。
//!
//! 补齐剩余 11 项桌面系统服务：
//! - 最近文档（`recent_docs` / `add_recent_doc`）
//! - 深链注册（`register_deep_link`）
//! - 文件类型关联（`associate_file_type`）
//! - 媒体键 / Now Playing 传输句柄（`media_transport`）
//! - Windows Jump List / macOS Dock 任务（`jump_list`）
//! - 文件目录监视（`watch`）
//! - 系统偏好查询（`preferences`：强调色/主题/减少动效/无障碍标志）
//! - 文件拖出（`drag_out`）
//! - 剪贴板富格式写入（`clipboard_write`：HTML / 文件列表 / 图像）
//! - 防休眠守卫（`prevent_sleep`）
//! - Windows Toast 通知（AUMID 关联 + 能力探测 + 应用内 Toast 回退）
//!
//! 严守 §6.9.1(4) 硬规则：**任何平台不支持的能力必须显式返回 `ServiceError::Unsupported`，禁止静默成功**。

use std::path::{Path, PathBuf};

use crate::platform::services::{HeadlessServices, NativeServices, ServiceError, SystemServices};

/// 系统外观主题偏好。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SystemThemePreference {
    /// 浅色主题。
    #[default]
    Light,
    /// 深色主题。
    Dark,
    /// 高对比度主题。
    HighContrast,
}

/// 平台级系统偏好快照（强调色 / 主题 / 减少动效 / 读屏无障碍标志）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PlatformPreferences {
    theme: SystemThemePreference,
    accent_rgb: Option<[u8; 3]>,
    reduced_motion: bool,
    reduced_transparency: bool,
    screen_reader_active: bool,
}

impl PlatformPreferences {
    /// 构造平台系统偏好快照。
    #[must_use]
    pub const fn new(
        theme: SystemThemePreference,
        accent_rgb: Option<[u8; 3]>,
        reduced_motion: bool,
        reduced_transparency: bool,
        screen_reader_active: bool,
    ) -> Self {
        Self {
            theme,
            accent_rgb,
            reduced_motion,
            reduced_transparency,
            screen_reader_active,
        }
    }

    /// 当前系统主题模式。
    #[must_use]
    pub const fn theme(&self) -> SystemThemePreference {
        self.theme
    }

    /// 系统强调色 RGB。
    #[must_use]
    pub const fn accent_rgb(&self) -> Option<[u8; 3]> {
        self.accent_rgb
    }

    /// 是否开启减少动效。
    #[must_use]
    pub const fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// 是否开启减少透明度。
    #[must_use]
    pub const fn reduced_transparency(&self) -> bool {
        self.reduced_transparency
    }

    /// 是否检测到活跃的屏幕阅读器。
    #[must_use]
    pub const fn screen_reader_active(&self) -> bool {
        self.screen_reader_active
    }
}

/// Windows Jump List / 任务栏快捷任务条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTask {
    title: String,
    arguments: String,
    description: Option<String>,
}

impl JumpTask {
    /// 构造 Jump List 任务条目。
    #[must_use]
    pub fn new(
        title: impl Into<String>,
        arguments: impl Into<String>,
        description: Option<String>,
    ) -> Self {
        Self {
            title: title.into(),
            arguments: arguments.into(),
            description,
        }
    }

    /// 任务显示标题。
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// 启动参数或深链 URI。
    #[must_use]
    pub fn arguments(&self) -> &str {
        &self.arguments
    }

    /// 可选工具提示。
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
}

/// 文件系统监视策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchPolicy {
    recursive: bool,
    debounce_ms: u32,
}

impl Default for WatchPolicy {
    fn default() -> Self {
        Self {
            recursive: true,
            debounce_ms: 150,
        }
    }
}

impl WatchPolicy {
    /// 构造文件监视策略。
    #[must_use]
    pub const fn new(recursive: bool, debounce_ms: u32) -> Self {
        Self {
            recursive,
            debounce_ms,
        }
    }

    /// 是否递归监视子目录。
    #[must_use]
    pub const fn recursive(&self) -> bool {
        self.recursive
    }

    /// 防抖窗口（毫秒）。
    #[must_use]
    pub const fn debounce_ms(&self) -> u32 {
        self.debounce_ms
    }
}

/// 文件监视句柄（持有监视 ID，取消时交还宿主）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchHandle {
    id: u64,
    root: PathBuf,
    policy: WatchPolicy,
}

impl WatchHandle {
    /// 构造文件监视句柄。
    #[must_use]
    pub fn new(id: u64, root: impl Into<PathBuf>, policy: WatchPolicy) -> Self {
        Self {
            id,
            root: root.into(),
            policy,
        }
    }

    /// 监视器唯一编号。
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// 被监视根目录。
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 生效策略。
    #[must_use]
    pub const fn policy(&self) -> WatchPolicy {
        self.policy
    }
}

/// 媒体键 / Now Playing 传输会话句柄。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTransportHandle {
    id: u64,
    supports_hardware_keys: bool,
}

impl MediaTransportHandle {
    /// 构造媒体传输会话句柄。
    #[must_use]
    pub const fn new(id: u64, supports_hardware_keys: bool) -> Self {
        Self {
            id,
            supports_hardware_keys,
        }
    }

    /// 会话 ID。
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// 是否支持系统级硬件媒体键。
    #[must_use]
    pub const fn supports_hardware_keys(&self) -> bool {
        self.supports_hardware_keys
    }
}

/// 文件拖出载荷条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragOutItem {
    path: PathBuf,
    mime: String,
}

impl DragOutItem {
    /// 构造拖出文件条目。
    #[must_use]
    pub fn new(path: impl Into<PathBuf>, mime: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            mime: mime.into(),
        }
    }

    /// 本地文件路径。
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// MIME 类型提示。
    #[must_use]
    pub fn mime(&self) -> &str {
        &self.mime
    }
}

/// 剪贴板富格式写入载荷（HTML / 文件列表 / RGBA 图像）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardPayload {
    /// HTML 片段及纯文本回退。
    Html {
        /// HTML 片段。
        html: String,
        /// 纯文本回退。
        alt_text: String,
    },
    /// 本地文件路径列表。
    Files(Vec<PathBuf>),
    /// RGBA8 图像数据。
    Image {
        /// 像素宽。
        width: u32,
        /// 像素高。
        height: u32,
        /// 紧密 RGBA8 字节（`width * height * 4`）。
        rgba: Vec<u8>,
    },
}

/// 防休眠守卫（持有期间阻止屏幕/系统休眠，Drop 自动释放）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SleepGuard {
    id: u64,
    reason: String,
}

impl SleepGuard {
    /// 构造防休眠守卫。
    #[must_use]
    pub fn new(id: u64, reason: impl Into<String>) -> Self {
        Self {
            id,
            reason: reason.into(),
        }
    }

    /// 守卫编号。
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// 申请防休眠的原因说明。
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

/// Windows Toast 通知操作按钮。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastAction {
    id: String,
    label: String,
}

impl ToastAction {
    /// 构造 Toast 操作按钮。
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }

    /// 操作唯一键。
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 按钮显示文本。
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
}

/// Windows Toast 通知规格（见 §6.8.3 v1.5）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsToastSpec {
    aumid: String,
    title: String,
    body: String,
    actions: Vec<ToastAction>,
}

impl WindowsToastSpec {
    /// 构造 Windows Toast 通知规格。
    #[must_use]
    pub fn new(
        aumid: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
        actions: Vec<ToastAction>,
    ) -> Self {
        Self {
            aumid: aumid.into(),
            title: title.into(),
            body: body.into(),
            actions,
        }
    }

    /// 应用用户模型 ID（AUMID）。
    #[must_use]
    pub fn aumid(&self) -> &str {
        &self.aumid
    }

    /// 标题。
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// 正文。
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// 操作按钮列表。
    #[must_use]
    pub fn actions(&self) -> &[ToastAction] {
        &self.actions
    }
}

/// Windows Toast 投递结果：原生成功或显式降级为应用内 Toast（绝不静默丢弃）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastDelivery {
    /// 已通过原生系统 Toast 通道发送。
    NativeDispatched,
    /// 当前环境不支持原生 Toast（如非 Windows、无头或缺少 AUMID），已请求降级应用内 Toast。
    FallbackInApp {
        /// 降级原因说明。
        reason: String,
    },
}

/// 扩展桌面平台服务 trait（继承 [`SystemServices`]，见 §6.9.1(4)）。
pub trait SystemServicesExt: SystemServices {
    /// 读取操作系统最近文档列表。
    ///
    /// # Errors
    /// 平台不支持时返回 [`ServiceError::Unsupported`]。
    fn recent_docs(&mut self) -> Result<Vec<PathBuf>, ServiceError>;

    /// 向系统最近文档列表登记路径。
    ///
    /// # Errors
    /// 路径非法或平台不支持时返回 [`ServiceError`]。
    fn add_recent_doc(&mut self, path: &Path) -> Result<(), ServiceError>;

    /// 注册自定义 URL scheme 深链（例如 `apex`）。
    ///
    /// # Errors
    /// scheme 非法或平台不支持时返回 [`ServiceError`]。
    fn register_deep_link(&mut self, scheme: &str) -> Result<(), ServiceError>;

    /// 注册文件扩展名关联（例如 `.md`, `editor`）。
    ///
    /// # Errors
    /// 扩展名非法或平台不支持时返回 [`ServiceError`]。
    fn associate_file_type(&mut self, ext: &str, role: &str) -> Result<(), ServiceError>;

    /// 获取系统媒体传输控制句柄（SMTC / MPRIS）。
    ///
    /// # Errors
    /// 平台不支持时返回 [`ServiceError::Unsupported`]。
    fn media_transport(&mut self) -> Result<MediaTransportHandle, ServiceError>;

    /// 更新任务栏 Jump List / Dock 快捷菜单。
    ///
    /// # Errors
    /// 平台不支持时返回 [`ServiceError::Unsupported`]。
    fn jump_list(&mut self, tasks: &[JumpTask]) -> Result<(), ServiceError>;

    /// 启动目录变更监视。
    ///
    /// # Errors
    /// 根目录非法或平台不支持时返回 [`ServiceError`]。
    fn watch(&mut self, root: &Path, policy: WatchPolicy) -> Result<WatchHandle, ServiceError>;

    /// 查询系统外观、强调色、减少动效与无障碍偏好。
    fn preferences(&self) -> PlatformPreferences;

    /// 启动跨应用文件拖出会话。
    ///
    /// # Errors
    /// 条目为空或平台不支持时返回 [`ServiceError`]。
    fn drag_out(&mut self, items: &[DragOutItem]) -> Result<(), ServiceError>;

    /// 写入富格式剪贴板内容（HTML / 文件 / 图像）。
    ///
    /// # Errors
    /// 载荷非法或平台不支持时返回 [`ServiceError`]。
    fn clipboard_write(&mut self, payload: ClipboardPayload) -> Result<(), ServiceError>;

    /// 申请防休眠守卫。
    ///
    /// # Errors
    /// 原因字符串为空或平台不支持时返回 [`ServiceError`]。
    fn prevent_sleep(&mut self, reason: &str) -> Result<SleepGuard, ServiceError>;

    /// 发送带 AUMID 与操作按钮的 Windows Toast（支持显式降级应用内 Toast）。
    ///
    /// # Errors
    /// 仅当通知文本完全非法时返回错误；平台不支持原生 Toast 时返回 [`ToastDelivery::FallbackInApp`]。
    fn send_windows_toast(
        &mut self,
        spec: &WindowsToastSpec,
    ) -> Result<ToastDelivery, ServiceError>;
}

/// 校验 URL scheme 仅含安全 RFC 3986 字符（字母起头，后接字母/数字/`+`/`-`/`.`）。
fn is_valid_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// 校验 AUMID 仅含安全字符（杜绝命令/XML 注入）。
#[must_use]
pub fn is_valid_aumid(aumid: &str) -> bool {
    !aumid.is_empty()
        && aumid.len() <= 128
        && aumid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '!'))
}

fn invalid_input(service: &'static str, detail: impl Into<String>) -> ServiceError {
    ServiceError::Failed {
        service,
        detail: detail.into(),
    }
}

/// 校验剪贴板富格式载荷合法性。
fn validate_clipboard_payload(payload: &ClipboardPayload) -> Result<(), ServiceError> {
    match payload {
        ClipboardPayload::Html { html, .. } if html.is_empty() => Err(invalid_input(
            "clipboard_write",
            "clipboard HTML payload cannot be empty",
        )),
        ClipboardPayload::Files(files) if files.is_empty() => Err(invalid_input(
            "clipboard_write",
            "clipboard file list cannot be empty",
        )),
        ClipboardPayload::Image {
            width,
            height,
            rgba,
        } => {
            let expected = (*width as usize)
                .saturating_mul(*height as usize)
                .saturating_mul(4);
            if *width == 0 || *height == 0 || rgba.len() != expected {
                Err(invalid_input(
                    "clipboard_write",
                    "clipboard RGBA image byte length does not match dimensions",
                ))
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

/// 确定性内存扩展服务宿主（供无头自动化测试与三平台契约验证使用）。
#[derive(Debug, Default)]
pub struct HeadlessServicesExt {
    inner: HeadlessServices,
    recent: Vec<PathBuf>,
    schemes: Vec<String>,
    associations: Vec<(String, String)>,
    jump_tasks: Vec<JumpTask>,
    watches: Vec<WatchHandle>,
    dragged: Vec<DragOutItem>,
    last_clipboard: Option<ClipboardPayload>,
    sleep_guards: Vec<SleepGuard>,
    preferences: PlatformPreferences,
    native_toast_supported: bool,
    next_id: u64,
}

impl HeadlessServicesExt {
    /// 创建带自定义系统偏好与 Toast 能力模拟的测试宿主。
    #[must_use]
    pub fn with_preferences(
        preferences: PlatformPreferences,
        native_toast_supported: bool,
    ) -> Self {
        Self {
            preferences,
            native_toast_supported,
            ..Self::default()
        }
    }

    /// 已登记的深链 scheme 列表。
    #[must_use]
    pub fn registered_schemes(&self) -> &[String] {
        &self.schemes
    }

    /// 最近一次写入的富格式剪贴板载荷。
    #[must_use]
    pub const fn last_clipboard(&self) -> Option<&ClipboardPayload> {
        self.last_clipboard.as_ref()
    }
}

impl SystemServices for HeadlessServicesExt {
    fn capabilities(&self) -> crate::platform::services::PlatformCapabilities {
        self.inner.capabilities()
    }

    fn pick_file(
        &mut self,
        spec: &crate::platform::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.inner.pick_file(spec)
    }

    fn save_file(
        &mut self,
        spec: &crate::platform::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.inner.save_file(spec)
    }

    fn pick_folder(
        &mut self,
        spec: &crate::platform::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.inner.pick_folder(spec)
    }

    fn notify(
        &mut self,
        notification: &crate::platform::services::NotificationSpec,
    ) -> Result<(), ServiceError> {
        self.inner.notify(notification)
    }
}

impl SystemServicesExt for HeadlessServicesExt {
    fn recent_docs(&mut self) -> Result<Vec<PathBuf>, ServiceError> {
        Ok(self.recent.clone())
    }

    fn add_recent_doc(&mut self, path: &Path) -> Result<(), ServiceError> {
        if path.as_os_str().is_empty() {
            return Err(invalid_input("add_recent_doc", "empty recent doc path"));
        }
        self.recent.push(path.to_path_buf());
        Ok(())
    }

    fn register_deep_link(&mut self, scheme: &str) -> Result<(), ServiceError> {
        if !is_valid_scheme(scheme) {
            return Err(invalid_input(
                "register_deep_link",
                format!("invalid URL scheme `{scheme}`"),
            ));
        }
        self.schemes.push(scheme.to_owned());
        Ok(())
    }

    fn associate_file_type(&mut self, ext: &str, role: &str) -> Result<(), ServiceError> {
        if !ext.starts_with('.') || ext.len() < 2 || role.trim().is_empty() {
            return Err(invalid_input(
                "associate_file_type",
                format!("invalid file association `{ext}` -> `{role}`"),
            ));
        }
        self.associations.push((ext.to_owned(), role.to_owned()));
        Ok(())
    }

    fn media_transport(&mut self) -> Result<MediaTransportHandle, ServiceError> {
        self.next_id += 1;
        Ok(MediaTransportHandle {
            id: self.next_id,
            supports_hardware_keys: true,
        })
    }

    fn jump_list(&mut self, tasks: &[JumpTask]) -> Result<(), ServiceError> {
        self.jump_tasks = tasks.to_vec();
        Ok(())
    }

    fn watch(&mut self, root: &Path, policy: WatchPolicy) -> Result<WatchHandle, ServiceError> {
        if root.as_os_str().is_empty() {
            return Err(invalid_input("watch", "empty watch root"));
        }
        self.next_id += 1;
        let handle = WatchHandle {
            id: self.next_id,
            root: root.to_path_buf(),
            policy,
        };
        self.watches.push(handle.clone());
        Ok(handle)
    }

    fn preferences(&self) -> PlatformPreferences {
        self.preferences.clone()
    }

    fn drag_out(&mut self, items: &[DragOutItem]) -> Result<(), ServiceError> {
        if items.is_empty() {
            return Err(invalid_input("drag_out", "drag_out items cannot be empty"));
        }
        self.dragged = items.to_vec();
        Ok(())
    }

    fn clipboard_write(&mut self, payload: ClipboardPayload) -> Result<(), ServiceError> {
        validate_clipboard_payload(&payload)?;
        self.last_clipboard = Some(payload);
        Ok(())
    }

    fn prevent_sleep(&mut self, reason: &str) -> Result<SleepGuard, ServiceError> {
        if reason.trim().is_empty() {
            return Err(invalid_input(
                "prevent_sleep",
                "sleep guard reason required",
            ));
        }
        self.next_id += 1;
        let guard = SleepGuard {
            id: self.next_id,
            reason: reason.to_owned(),
        };
        self.sleep_guards.push(guard.clone());
        Ok(guard)
    }

    fn send_windows_toast(
        &mut self,
        spec: &WindowsToastSpec,
    ) -> Result<ToastDelivery, ServiceError> {
        if spec.title.trim().is_empty() {
            return Err(invalid_input("send_windows_toast", "toast title required"));
        }
        if !is_valid_aumid(&spec.aumid) {
            return Ok(ToastDelivery::FallbackInApp {
                reason: String::from("invalid or missing Windows AUMID"),
            });
        }
        if self.native_toast_supported {
            Ok(ToastDelivery::NativeDispatched)
        } else {
            Ok(ToastDelivery::FallbackInApp {
                reason: String::from("native Windows Toast unavailable in current session"),
            })
        }
    }
}

impl SystemServicesExt for NativeServices {
    fn recent_docs(&mut self) -> Result<Vec<PathBuf>, ServiceError> {
        Err(ServiceError::Unsupported("recent_docs"))
    }

    fn add_recent_doc(&mut self, path: &Path) -> Result<(), ServiceError> {
        if path.as_os_str().is_empty() {
            return Err(invalid_input("add_recent_doc", "empty recent doc path"));
        }
        Err(ServiceError::Unsupported("add_recent_doc"))
    }

    fn register_deep_link(&mut self, scheme: &str) -> Result<(), ServiceError> {
        if !is_valid_scheme(scheme) {
            return Err(invalid_input(
                "register_deep_link",
                format!("invalid URL scheme `{scheme}`"),
            ));
        }
        Err(ServiceError::Unsupported("register_deep_link"))
    }

    fn associate_file_type(&mut self, ext: &str, role: &str) -> Result<(), ServiceError> {
        if !ext.starts_with('.') || ext.len() < 2 || role.trim().is_empty() {
            return Err(invalid_input(
                "associate_file_type",
                format!("invalid file association `{ext}` -> `{role}`"),
            ));
        }
        Err(ServiceError::Unsupported("associate_file_type"))
    }

    fn media_transport(&mut self) -> Result<MediaTransportHandle, ServiceError> {
        Err(ServiceError::Unsupported("media_transport"))
    }

    fn jump_list(&mut self, _tasks: &[JumpTask]) -> Result<(), ServiceError> {
        Err(ServiceError::Unsupported("jump_list"))
    }

    fn watch(&mut self, root: &Path, _policy: WatchPolicy) -> Result<WatchHandle, ServiceError> {
        if root.as_os_str().is_empty() {
            return Err(invalid_input("watch", "empty watch root"));
        }
        Err(ServiceError::Unsupported("watch"))
    }

    fn preferences(&self) -> PlatformPreferences {
        PlatformPreferences::default()
    }

    fn drag_out(&mut self, items: &[DragOutItem]) -> Result<(), ServiceError> {
        if items.is_empty() {
            return Err(invalid_input("drag_out", "drag_out items cannot be empty"));
        }
        Err(ServiceError::Unsupported("drag_out"))
    }

    fn clipboard_write(&mut self, payload: ClipboardPayload) -> Result<(), ServiceError> {
        validate_clipboard_payload(&payload)?;
        use crate::platform::Clipboard as _;
        let result = match payload {
            ClipboardPayload::Html { html, alt_text } => {
                let mut cb = crate::platform::SystemClipboard::new().map_err(|err| {
                    ServiceError::Failed {
                        service: "clipboard_write",
                        detail: err.to_string(),
                    }
                })?;
                cb.write_html(&html, Some(&alt_text))
            }
            ClipboardPayload::Image {
                width,
                height,
                rgba,
            } => {
                let mut cb = crate::platform::SystemClipboard::new().map_err(|err| {
                    ServiceError::Failed {
                        service: "clipboard_write",
                        detail: err.to_string(),
                    }
                })?;
                cb.write_image(crate::platform::ClipboardImage {
                    width: width as usize,
                    height: height as usize,
                    bytes: std::borrow::Cow::Owned(rgba),
                })
            }
            ClipboardPayload::Files(_) => {
                return Err(ServiceError::Unsupported("clipboard_write_files"));
            }
        };
        result.map_err(|err| ServiceError::Failed {
            service: "clipboard_write",
            detail: err.to_string(),
        })
    }

    fn prevent_sleep(&mut self, reason: &str) -> Result<SleepGuard, ServiceError> {
        if reason.trim().is_empty() {
            return Err(invalid_input(
                "prevent_sleep",
                "sleep guard reason required",
            ));
        }
        Err(ServiceError::Unsupported("prevent_sleep"))
    }

    fn send_windows_toast(
        &mut self,
        spec: &WindowsToastSpec,
    ) -> Result<ToastDelivery, ServiceError> {
        if spec.title.trim().is_empty() {
            return Err(invalid_input("send_windows_toast", "toast title required"));
        }
        if !is_valid_aumid(&spec.aumid) {
            return Ok(ToastDelivery::FallbackInApp {
                reason: String::from("invalid or missing Windows AUMID"),
            });
        }
        // 非 Windows 或未注册桌面 AUMID 快捷方式时安全降级为应用内 Toast，不静默丢弃。
        Ok(ToastDelivery::FallbackInApp {
            reason: String::from("using deterministic in-app Toast fallback"),
        })
    }
}

/// 可注入平台扩展服务后端包装器（对齐路线图 §8.3，取代硬编码 `Unsupported`）。
///
/// 业务层可按目标操作系统注入自定义原生实现或测试替身，并附带真实能力矩阵。
#[derive(Debug)]
pub struct NativeServicesExt<B: SystemServicesExt> {
    backend: B,
}

impl<B: SystemServicesExt> NativeServicesExt<B> {
    /// 使用给定扩展后端构造服务包装器。
    #[must_use]
    pub const fn new(backend: B) -> Self {
        Self { backend }
    }

    /// 只读访问底层扩展后端。
    #[must_use]
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    /// 可变访问底层扩展后端。
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }
}

impl<B: SystemServicesExt> SystemServices for NativeServicesExt<B> {
    fn capabilities(&self) -> crate::platform::services::PlatformCapabilities {
        self.backend.capabilities()
    }
    fn pick_file(
        &mut self,
        spec: &crate::platform::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.backend.pick_file(spec)
    }
    fn save_file(
        &mut self,
        spec: &crate::platform::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.backend.save_file(spec)
    }
    fn pick_folder(
        &mut self,
        spec: &crate::platform::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.backend.pick_folder(spec)
    }
    fn notify(
        &mut self,
        spec: &crate::platform::services::NotificationSpec,
    ) -> Result<(), ServiceError> {
        self.backend.notify(spec)
    }
}

impl<B: SystemServicesExt> SystemServicesExt for NativeServicesExt<B> {
    fn recent_docs(&mut self) -> Result<Vec<PathBuf>, ServiceError> {
        self.backend.recent_docs()
    }
    fn add_recent_doc(&mut self, path: &Path) -> Result<(), ServiceError> {
        self.backend.add_recent_doc(path)
    }
    fn register_deep_link(&mut self, scheme: &str) -> Result<(), ServiceError> {
        self.backend.register_deep_link(scheme)
    }
    fn associate_file_type(&mut self, ext: &str, role: &str) -> Result<(), ServiceError> {
        self.backend.associate_file_type(ext, role)
    }
    fn media_transport(&mut self) -> Result<MediaTransportHandle, ServiceError> {
        self.backend.media_transport()
    }
    fn jump_list(&mut self, tasks: &[JumpTask]) -> Result<(), ServiceError> {
        self.backend.jump_list(tasks)
    }
    fn watch(&mut self, root: &Path, policy: WatchPolicy) -> Result<WatchHandle, ServiceError> {
        self.backend.watch(root, policy)
    }
    fn preferences(&self) -> PlatformPreferences {
        self.backend.preferences()
    }
    fn drag_out(&mut self, items: &[DragOutItem]) -> Result<(), ServiceError> {
        self.backend.drag_out(items)
    }
    fn clipboard_write(&mut self, payload: ClipboardPayload) -> Result<(), ServiceError> {
        self.backend.clipboard_write(payload)
    }
    fn prevent_sleep(&mut self, reason: &str) -> Result<SleepGuard, ServiceError> {
        self.backend.prevent_sleep(reason)
    }
    fn send_windows_toast(
        &mut self,
        spec: &WindowsToastSpec,
    ) -> Result<ToastDelivery, ServiceError> {
        self.backend.send_windows_toast(spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_services_ext_supports_all_11_extended_desktop_contracts() -> Result<(), ServiceError>
    {
        let mut svc = HeadlessServicesExt::with_preferences(
            PlatformPreferences {
                theme: SystemThemePreference::Dark,
                accent_rgb: Some([37, 99, 235]),
                reduced_motion: true,
                reduced_transparency: false,
                screen_reader_active: false,
            },
            true,
        );
        svc.add_recent_doc(Path::new("notes.md"))?;
        assert_eq!(svc.recent_docs()?.len(), 1);
        svc.register_deep_link("apex-app")?;
        assert_eq!(svc.registered_schemes(), &[String::from("apex-app")]);
        svc.associate_file_type(".md", "editor")?;
        let media = svc.media_transport()?;
        assert!(media.supports_hardware_keys);
        svc.jump_list(&[JumpTask {
            title: String::from("New Window"),
            arguments: String::from("--new"),
            description: None,
        }])?;
        let watch = svc.watch(Path::new("."), WatchPolicy::default())?;
        assert!(watch.policy.recursive);
        assert_eq!(svc.preferences().theme, SystemThemePreference::Dark);
        svc.drag_out(&[DragOutItem {
            path: PathBuf::from("report.pdf"),
            mime: String::from("application/pdf"),
        }])?;
        svc.clipboard_write(ClipboardPayload::Html {
            html: String::from("<b>Apex</b>"),
            alt_text: String::from("Apex"),
        })?;
        assert!(svc.last_clipboard().is_some());
        let guard = svc.prevent_sleep("exporting video")?;
        assert_eq!(guard.reason, "exporting video");

        // Windows Toast：合法 AUMID 走原生，非法 AUMID 回退应用内 Toast。
        let native = svc.send_windows_toast(&WindowsToastSpec {
            aumid: String::from("Apex.Workbench.Desktop"),
            title: String::from("Build Complete"),
            body: String::from("All checks passed"),
            actions: vec![ToastAction {
                id: String::from("open"),
                label: String::from("Open"),
            }],
        })?;
        assert_eq!(native, ToastDelivery::NativeDispatched);

        let fallback = svc.send_windows_toast(&WindowsToastSpec {
            aumid: String::from("bad aumid;rm -rf"),
            title: String::from("Alert"),
            body: String::from("Fallback"),
            actions: Vec::new(),
        })?;
        assert!(matches!(fallback, ToastDelivery::FallbackInApp { .. }));
        Ok(())
    }

    #[test]
    fn native_services_never_silently_succeeds_for_unsupported_capabilities() {
        let mut native = NativeServices;
        assert!(matches!(
            native.recent_docs(),
            Err(ServiceError::Unsupported("recent_docs"))
        ));
        assert!(matches!(
            native.prevent_sleep("render"),
            Err(ServiceError::Unsupported("prevent_sleep"))
        ));
        assert!(matches!(
            native.register_deep_link("bad scheme!"),
            Err(ServiceError::Failed {
                service: "register_deep_link",
                ..
            })
        ));
    }
}
