//! 系统权限与隐私授权状态机（`SUPPLEMENT_AND_OPTIMIZATION.md` §3.2 / 路线图 #66）。
//!
//! 统一覆盖 Windows / macOS / Linux 三平台对通知、输入监控（全局热键）、辅助功能/读屏、
//! 文件访问与屏幕录制五类权限的状态查询、用户主动请求与系统设置深链降级。

use std::collections::BTreeMap;

use crate::platform::ServiceError;

/// 系统隐私与敏感能力权限类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PermissionKind {
    /// 桌面通知权限。
    Notifications,
    /// 输入监控 / 全局热键权限（macOS Input Monitoring）。
    InputMonitoring,
    /// 辅助功能 / 读屏树权限（macOS Accessibility / UIA / AT-SPI）。
    Accessibility,
    /// 受保护目录或广域文件访问权限。
    FileAccess,
    /// 屏幕录制 / 截屏权限。
    ScreenRecording,
}

/// 权限授权五态状态机。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionStatus {
    /// 尚未请求（用户未做决定，只能在用户显式操作时触发请求）。
    NotDetermined,
    /// 用户已授权。
    Granted,
    /// 用户已明确拒绝（UI 应提供降级方案并引导打开系统设置）。
    Denied,
    /// 受企业策略或家长控制限制，应用无法自行申请。
    Restricted,
    /// 当前操作系统不存在该权限门控或不支持查询。
    Unsupported,
}

impl PermissionStatus {
    /// 是否处于已授权可执行态。
    #[must_use]
    pub const fn is_granted(self) -> bool {
        matches!(self, Self::Granted)
    }

    /// 被拒绝或受限时建议引导用户前往系统设置。
    #[must_use]
    pub const fn needs_settings_guidance(self) -> bool {
        matches!(self, Self::Denied | Self::Restricted)
    }
}

/// 返回指定操作系统下引导用户手动授权的系统设置深链（供三端同步降级提示使用）。
#[must_use]
pub fn system_settings_url(kind: PermissionKind, os: &str) -> Option<&'static str> {
    match os {
        "macos" => Some(match kind {
            PermissionKind::Notifications => {
                "x-apple.systempreferences:com.apple.Notifications-Settings.extension"
            }
            PermissionKind::InputMonitoring => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
            }
            PermissionKind::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            PermissionKind::FileAccess => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
            }
            PermissionKind::ScreenRecording => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
        }),
        "windows" => Some(match kind {
            PermissionKind::Notifications => "ms-settings:notifications",
            PermissionKind::InputMonitoring => "ms-settings:privacy",
            PermissionKind::Accessibility => "ms-settings:easeofaccess",
            PermissionKind::FileAccess => "ms-settings:privacy-broadfilesystemaccess",
            PermissionKind::ScreenRecording => "ms-settings:privacy-graphicscaptureprogrammatic",
        }),
        "linux" => match kind {
            // Linux 桌面无统一系统设置 URI，明确返回 None 触发应用内降级提示（XDG Desktop Portal）。
            PermissionKind::Notifications
            | PermissionKind::InputMonitoring
            | PermissionKind::Accessibility
            | PermissionKind::FileAccess
            | PermissionKind::ScreenRecording => None,
        },
        _ => None,
    }
}

/// 跨平台权限查询、按需请求与系统设置跳转抽象契约。
pub trait PermissionService {
    /// 查询指定权限的当前状态（绝不弹窗）。
    fn status(&self, kind: PermissionKind) -> PermissionStatus;

    /// 在用户显式触发某功能时请求授权，返回最新权限状态。
    ///
    /// # Errors
    /// 平台不支持交互式请求或请求失败时返回 [`ServiceError`]。
    fn request(&mut self, kind: PermissionKind) -> Result<PermissionStatus, ServiceError>;

    /// 返回当前平台对应的系统设置深链（若平台无深链则返回 `None`）。
    fn settings_url(&self, kind: PermissionKind) -> Option<&'static str> {
        system_settings_url(kind, std::env::consts::OS)
    }

    /// 尝试打开系统设置页；无深链或环境不允许时显式返回错误而非静默成功。
    ///
    /// # Errors
    /// 当平台不支持或命令启动失败时返回 [`ServiceError`]。
    fn open_system_settings(&mut self, kind: PermissionKind) -> Result<(), ServiceError>;
}

/// 无头确定性权限状态机（供测试与无头验收验证授权、拒绝与设置跳转路径）。
#[derive(Debug, Default, Clone)]
pub struct HeadlessPermissionService {
    states: BTreeMap<PermissionKind, PermissionStatus>,
    target_os: String,
    request_outcome: Option<PermissionStatus>,
    opened_urls: Vec<String>,
}

impl HeadlessPermissionService {
    /// 以指定目标操作系统名称（`"windows"` / `"macos"` / `"linux"`）构造无头权限服务。
    #[must_use]
    pub fn for_os(os: impl Into<String>) -> Self {
        Self {
            states: BTreeMap::new(),
            target_os: os.into(),
            request_outcome: Some(PermissionStatus::Granted),
            opened_urls: Vec::new(),
        }
    }

    /// 预设某类权限的初始状态。
    pub fn set_status(&mut self, kind: PermissionKind, status: PermissionStatus) {
        self.states.insert(kind, status);
    }

    /// 配置后续 `request()` 模拟返回的用户选择结果。
    pub fn set_request_outcome(&mut self, outcome: PermissionStatus) {
        self.request_outcome = Some(outcome);
    }

    /// 返回测试期间打开过的系统设置深链历史。
    #[must_use]
    pub fn opened_urls(&self) -> &[String] {
        &self.opened_urls
    }
}

impl PermissionService for HeadlessPermissionService {
    fn status(&self, kind: PermissionKind) -> PermissionStatus {
        self.states
            .get(&kind)
            .copied()
            .unwrap_or(PermissionStatus::NotDetermined)
    }

    fn request(&mut self, kind: PermissionKind) -> Result<PermissionStatus, ServiceError> {
        let current = self.status(kind);
        if matches!(
            current,
            PermissionStatus::Granted
                | PermissionStatus::Restricted
                | PermissionStatus::Unsupported
        ) {
            return Ok(current);
        }
        let next = self.request_outcome.unwrap_or(PermissionStatus::Denied);
        self.states.insert(kind, next);
        Ok(next)
    }

    fn settings_url(&self, kind: PermissionKind) -> Option<&'static str> {
        let os = if self.target_os.is_empty() {
            std::env::consts::OS
        } else {
            self.target_os.as_str()
        };
        system_settings_url(kind, os)
    }

    fn open_system_settings(&mut self, kind: PermissionKind) -> Result<(), ServiceError> {
        let Some(url) = self.settings_url(kind) else {
            return Err(ServiceError::Unsupported(
                "permissions.open_system_settings",
            ));
        };
        self.opened_urls.push(url.to_owned());
        Ok(())
    }
}

/// 三平台原生权限服务：默认遵循最小权限原则，拒绝静默假装已授权。
#[derive(Debug, Default, Clone, Copy)]
pub struct NativePermissionService;

impl PermissionService for NativePermissionService {
    fn status(&self, kind: PermissionKind) -> PermissionStatus {
        match (std::env::consts::OS, kind) {
            ("windows", PermissionKind::FileAccess | PermissionKind::Accessibility) => {
                PermissionStatus::Granted
            }
            ("linux", PermissionKind::InputMonitoring | PermissionKind::ScreenRecording) => {
                PermissionStatus::NotDetermined
            }
            ("macos" | "windows" | "linux", _) => PermissionStatus::NotDetermined,
            _ => PermissionStatus::Unsupported,
        }
    }

    fn request(&mut self, kind: PermissionKind) -> Result<PermissionStatus, ServiceError> {
        let status = self.status(kind);
        if status == PermissionStatus::Unsupported {
            return Err(ServiceError::Unsupported("permissions.request"));
        }
        Ok(status)
    }

    fn open_system_settings(&mut self, kind: PermissionKind) -> Result<(), ServiceError> {
        let Some(url) = self.settings_url(kind) else {
            return Err(ServiceError::Unsupported(
                "permissions.open_system_settings",
            ));
        };
        #[cfg(target_os = "macos")]
        let res = std::process::Command::new("open").arg(url).status();
        #[cfg(target_os = "windows")]
        let res = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .status();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = url;
            return Err(ServiceError::Unsupported(
                "permissions.open_system_settings",
            ));
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        match res {
            Ok(code) if code.success() => Ok(()),
            Ok(code) => Err(ServiceError::Failed {
                service: "permissions.open_system_settings",
                detail: format!("exit status {code}"),
            }),
            Err(err) => Err(ServiceError::Failed {
                service: "permissions.open_system_settings",
                detail: err.to_string(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_platform_permission_state_machine_and_settings_urls_work()
    -> Result<(), Box<dyn std::error::Error>> {
        assert!(system_settings_url(PermissionKind::Accessibility, "macos").is_some());
        assert!(system_settings_url(PermissionKind::Notifications, "windows").is_some());
        assert_eq!(
            system_settings_url(PermissionKind::Notifications, "linux"),
            None
        );

        let mut mac = HeadlessPermissionService::for_os("macos");
        assert_eq!(
            mac.status(PermissionKind::ScreenRecording),
            PermissionStatus::NotDetermined
        );
        mac.set_request_outcome(PermissionStatus::Denied);
        let after = mac.request(PermissionKind::ScreenRecording)?;
        assert!(after.needs_settings_guidance());
        mac.open_system_settings(PermissionKind::ScreenRecording)?;
        assert_eq!(mac.opened_urls().len(), 1);
        assert!(mac.opened_urls()[0].contains("Privacy_ScreenCapture"));

        let mut linux = HeadlessPermissionService::for_os("linux");
        assert!(
            linux
                .open_system_settings(PermissionKind::Accessibility)
                .is_err()
        );
        Ok(())
    }
}
