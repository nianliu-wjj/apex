//! NSH `nsh-cli/src/run.rs` 对标：开发宿主目标模型与交付契约。
//!
//! 上游 `Target`（`run.rs:18`）描述的是 **`nsh dev` / `nsh run` 把应用跑在哪里**，而不是
//! 分发打包格式：
//!
//! - `Catalyst`：Mac Catalyst 开发宿主（iPhone 尺寸窗口）；
//! - `Ios` / `Android`：模拟器或真机上的开发宿主；
//! - `Linux`（GTK）/ `Macos`（AppKit）/ `Windows`（Win32）：本机桌面宿主；
//! - `Web`：浏览器宿主，开发服务器提供页面；
//! - `Gpui`：以 GPUI 宿主嵌入应用；
//! - `Tui`：终端宿主。
//!
//! 上游还有一条易被忽略的契约：**只有 `Ios`/`Android`/`Web` 需要监听全网卡**，其余目标
//! 只连回环地址（`uses_network`）。这条差异直接决定开发服务器是否暴露到局域网，属于安全
//! 相关行为，不能一律按「允许联网」处理。
//!
//! Apex 的 `TargetPlatform` 是分发打包格式（`.app` / NSIS / AppDir），与这里的开发宿主目标
//! **不是同一概念**；本模块补上后者的契约，两者并不互相替代。

/// 开发宿主目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DevTarget {
    /// Mac Catalyst 开发宿主（iPhone 尺寸窗口）。
    Catalyst,
    /// iOS 模拟器或真机宿主。
    Ios,
    /// Android 模拟器或真机宿主。
    Android,
    /// Linux GTK 桌面宿主。
    Linux,
    /// macOS AppKit 桌面宿主。
    Macos,
    /// Windows Win32 桌面宿主。
    Windows,
    /// 浏览器宿主。
    Web,
    /// GPUI 宿主嵌入。
    Gpui,
    /// 终端宿主。
    Tui,
}

impl DevTarget {
    /// 全部目标，顺序与上游 CLI 枚举一致。
    pub const ALL: [Self; 9] = [
        Self::Catalyst,
        Self::Ios,
        Self::Android,
        Self::Linux,
        Self::Macos,
        Self::Windows,
        Self::Web,
        Self::Gpui,
        Self::Tui,
    ];

    /// CLI 名称（`nsh dev --target <name>`）。
    #[must_use]
    pub const fn cli_name(self) -> &'static str {
        match self {
            Self::Catalyst => "catalyst",
            Self::Ios => "ios",
            Self::Android => "android",
            Self::Linux => "linux",
            Self::Macos => "macos",
            Self::Windows => "windows",
            Self::Web => "web",
            Self::Gpui => "gpui",
            Self::Tui => "tui",
        }
    }

    /// 解析 CLI 名称。
    #[must_use]
    pub fn from_cli_name(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|target| target.cli_name() == lower)
    }

    /// 该目标的开发服务器是否需要监听全网卡。
    ///
    /// 上游只对 `Ios`/`Android`/`Web` 返回 `true`：手机通过局域网地址打开页面，或设备宿主
    /// 可能在网络上。桌面窗口、Catalyst 与终端只连本机，保持回环可避免把开发服务器暴露到
    /// 局域网。
    #[must_use]
    pub const fn uses_network(self) -> bool {
        matches!(self, Self::Ios | Self::Android | Self::Web)
    }

    /// 当前系统上的默认目标。
    ///
    /// 与上游一致：macOS/macOS、Linux/Linux、Windows/Windows，其余退回 Web。
    #[must_use]
    pub const fn native() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Web
        }
    }

    /// 该目标是否可在**当前主机**上直接运行（无需模拟器或设备）。
    ///
    /// `Catalyst` 与 `Ios` 需要 Xcode/macOS；`Android` 需要 adb 与设备。这里只表达
    /// 「本机原生」，跨主机目标一律 `false`，调用方据此给出明确的前置条件错误而不是静默失败。
    #[must_use]
    pub const fn runs_on_host(self) -> bool {
        match self {
            Self::Macos => cfg!(target_os = "macos"),
            Self::Linux => cfg!(target_os = "linux"),
            Self::Windows => cfg!(target_os = "windows"),
            // 浏览器、终端与 GPUI 宿主在任何桌面主机上都可运行（GPUI 依赖具体后端）。
            Self::Web | Self::Tui | Self::Gpui => true,
            Self::Catalyst | Self::Ios | Self::Android => false,
        }
    }

    /// 该目标在主机不可用时的明确原因。
    ///
    /// 返回 `None` 表示当前主机可直接运行。
    #[must_use]
    pub const fn host_requirement(self) -> Option<&'static str> {
        match self {
            Self::Catalyst | Self::Ios => {
                if cfg!(target_os = "macos") {
                    None
                } else {
                    Some("需要 macOS 主机与 Xcode 工具链")
                }
            }
            Self::Android => Some("需要 adb 与已连接的 Android 设备或模拟器"),
            Self::Macos => {
                if cfg!(target_os = "macos") {
                    None
                } else {
                    Some("需要 macOS 主机")
                }
            }
            Self::Linux => {
                if cfg!(target_os = "linux") {
                    None
                } else {
                    Some("需要 Linux 主机与 GTK 运行时")
                }
            }
            Self::Windows => {
                if cfg!(target_os = "windows") {
                    None
                } else {
                    Some("需要 Windows 主机")
                }
            }
            Self::Web | Self::Tui | Self::Gpui => None,
        }
    }
}

/// 开发服务器应当绑定的主机地址。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindAddress {
    /// 仅回环地址 `127.0.0.1`。
    Loopback,
    /// 全网卡 `0.0.0.0`。
    AnyInterface,
}

impl BindAddress {
    /// 对应的套接字主机字符串。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Loopback => "127.0.0.1",
            Self::AnyInterface => "0.0.0.0",
        }
    }

    /// 是否会被同网段的其它主机访问到。
    #[must_use]
    pub const fn is_network_visible(self) -> bool {
        matches!(self, Self::AnyInterface)
    }
}

/// 为一个目标解析开发服务器绑定地址。
#[must_use]
pub fn resolve_bind_address(target: DevTarget) -> BindAddress {
    if target.uses_network() {
        BindAddress::AnyInterface
    } else {
        BindAddress::Loopback
    }
}

/// 目标就绪性检查结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetReadiness {
    /// 当前主机可直接运行。
    Ready,
    /// 当前主机不可运行，附带明确原因。
    Unavailable {
        /// 缺失的前置条件。
        reason: String,
    },
}

/// 检查目标是否就绪。`force` 为 `true` 时允许跨主机目标（调用方自担风险）。
#[must_use]
pub fn check_readiness(target: DevTarget, force: bool) -> TargetReadiness {
    if force || target.runs_on_host() {
        return TargetReadiness::Ready;
    }
    TargetReadiness::Unavailable {
        reason: target
            .host_requirement()
            .unwrap_or("该目标当前不可用")
            .to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_round_trips_through_its_cli_name() {
        for target in DevTarget::ALL {
            assert_eq!(
                DevTarget::from_cli_name(target.cli_name()),
                Some(target),
                "{}",
                target.cli_name()
            );
        }
        // 大小写与空白不敏感。
        assert_eq!(DevTarget::from_cli_name("  MACOS "), Some(DevTarget::Macos));
        assert_eq!(DevTarget::from_cli_name("unknown"), None);
        // 九个目标无重复。
        let unique: std::collections::BTreeSet<&str> =
            DevTarget::ALL.iter().map(|t| t.cli_name()).collect();
        assert_eq!(unique.len(), 9);
    }

    #[test]
    fn only_phone_and_web_targets_listen_on_every_interface() {
        for target in DevTarget::ALL {
            let expected = matches!(target, DevTarget::Ios | DevTarget::Android | DevTarget::Web);
            assert_eq!(target.uses_network(), expected, "{:?}", target);
            assert_eq!(resolve_bind_address(target).is_network_visible(), expected);
        }
        // 桌面与终端目标必须保持回环，避免把开发服务器暴露到局域网。
        for target in [DevTarget::Macos, DevTarget::Linux, DevTarget::Windows] {
            assert_eq!(resolve_bind_address(target), BindAddress::Loopback);
            assert_eq!(resolve_bind_address(target).as_str(), "127.0.0.1");
        }
        assert_eq!(resolve_bind_address(DevTarget::Web).as_str(), "0.0.0.0");
    }

    #[test]
    fn native_target_matches_the_host_platform() {
        let native = DevTarget::native();
        let expected = if cfg!(target_os = "macos") {
            DevTarget::Macos
        } else if cfg!(target_os = "linux") {
            DevTarget::Linux
        } else if cfg!(target_os = "windows") {
            DevTarget::Windows
        } else {
            DevTarget::Web
        };
        assert_eq!(native, expected);
        // 默认目标必须可在本机直接运行。
        assert!(native.runs_on_host());
    }

    #[test]
    fn readiness_reports_explicit_reasons_instead_of_silent_failure() -> Result<(), String> {
        // 跨主机目标在未加 `force` 时给出明确原因。
        for target in [DevTarget::Catalyst, DevTarget::Ios, DevTarget::Android] {
            assert!(!target.runs_on_host(), "{target:?}");
            match check_readiness(target, false) {
                TargetReadiness::Unavailable { reason } => {
                    assert!(!reason.is_empty(), "{target:?} must explain why");
                }
                TargetReadiness::Ready => {
                    return Err(format!("{target:?} must not report ready"));
                }
            }
            // `force` 允许跨主机目标。
            assert_eq!(check_readiness(target, true), TargetReadiness::Ready);
        }
        // 本机目标直接就绪。
        assert_eq!(
            check_readiness(DevTarget::native(), false),
            TargetReadiness::Ready
        );
        for target in [DevTarget::Web, DevTarget::Tui, DevTarget::Gpui] {
            assert_eq!(check_readiness(target, false), TargetReadiness::Ready);
        }
        Ok(())
    }

    #[test]
    fn host_requirements_are_stable_and_non_empty_for_unavailable_targets() {
        for target in DevTarget::ALL {
            match target.host_requirement() {
                Some(reason) => assert!(!reason.is_empty(), "{target:?}"),
                None => assert!(target.runs_on_host(), "{target:?}"),
            }
        }
    }
}
