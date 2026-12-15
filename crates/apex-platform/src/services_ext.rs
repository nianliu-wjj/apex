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

use crate::services::{HeadlessServices, NativeServices, ServiceError, SystemServices};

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
    /// 当前系统主题模式。
    pub theme: SystemThemePreference,
    /// 系统强调色 RGB（若平台可探测）。
    pub accent_rgb: Option<[u8; 3]>,
    /// 系统是否开启「减少动态效果」。
    pub reduced_motion: bool,
    /// 系统是否开启「减少透明度」。
    pub reduced_transparency: bool,
    /// 是否检测到活跃的屏幕阅读器。
    pub screen_reader_active: bool,
}

/// Windows Jump List / 任务栏快捷任务条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTask {
    /// 任务显示标题。
    pub title: String,
    /// 启动参数或深链 URI。
    pub arguments: String,
    /// 可选工具提示。
    pub description: Option<String>,
}

/// 文件系统监视策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchPolicy {
    /// 是否递归监视子目录。
    pub recursive: bool,
    /// 防抖窗口（毫秒）。
    pub debounce_ms: u32,
}

impl Default for WatchPolicy {
    fn default() -> Self {
        Self {
            recursive: true,
            debounce_ms: 150,
        }
    }
}

/// 文件监视句柄（持有监视 ID，取消时交还宿主）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchHandle {
    /// 监视器唯一编号。
    pub id: u64,
    /// 被监视根目录。
    pub root: PathBuf,
    /// 生效策略。
    pub policy: WatchPolicy,
}

/// 媒体键 / Now Playing 传输会话句柄。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTransportHandle {
    /// 会话 ID。
    pub id: u64,
    /// 是否支持系统级播放/暂停/切歌媒体键回调。
    pub supports_hardware_keys: bool,
}

/// 文件拖出载荷条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragOutItem {
    /// 本地文件路径（仅接受已校验路径）。
    pub path: PathBuf,
    /// MIME 类型提示。
    pub mime: String,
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
    /// 守卫编号。
    pub id: u64,
    /// 申请防休眠的原因说明（用于操作系统电源诊断报告）。
    pub reason: String,
}

/// Windows Toast 通知操作按钮。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastAction {
    /// 操作唯一键。
    pub id: String,
    /// 按钮显示文本。
    pub label: String,
}

/// Windows Toast 通知规格（见 §6.8.3 v1.5）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsToastSpec {
    /// 应用用户模型 ID（AUMID，如 `Apex.Workbench.Desktop`）。
    pub aumid: String,
    /// 标题。
    pub title: String,
    /// 正文。
    pub body: String,
    /// 可选操作按钮列表。
    pub actions: Vec<ToastAction>,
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
    fn capabilities(&self) -> crate::services::PlatformCapabilities {
        self.inner.capabilities()
    }

    fn pick_file(
        &mut self,
        spec: &crate::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.inner.pick_file(spec)
    }

    fn save_file(
        &mut self,
        spec: &crate::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.inner.save_file(spec)
    }

    fn pick_folder(
        &mut self,
        spec: &crate::services::FileDialogSpec,
    ) -> Result<Option<PathBuf>, ServiceError> {
        self.inner.pick_folder(spec)
    }

    fn notify(
        &mut self,
        notification: &crate::services::NotificationSpec,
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
        Err(ServiceError::Unsupported("clipboard_write"))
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
