//! 应用内运行时更新状态机与 UI 横幅组件（#102，对齐 MyGo / Viva 检查→下载→校验→重启/回滚体验）。

use apex::components::widgets::{
    BaseState, ProgressRing, Variant, WidgetSize, button_view, progress_ring_view,
};
use apex::components::{ColorToken, Element, TailwindStyle, UiConfig};

/// 发现的可用版本元数据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    version: String,
    download_url: String,
    notes_url: Option<String>,
    size_bytes: u64,
}

impl ReleaseInfo {
    /// 构造发布元数据（强制校验 HTTPS 协议，拒绝不安全明文下载）。
    ///
    /// # Errors
    /// 当 `download_url` 非 `https://` 或版本为空时返回错误。
    pub fn new(
        version: impl Into<String>,
        download_url: impl Into<String>,
        notes_url: Option<String>,
        size_bytes: u64,
    ) -> Result<Self, String> {
        let version = version.into();
        let download_url = download_url.into();
        if version.trim().is_empty() {
            return Err(String::from("release version must not be empty"));
        }
        if !download_url.starts_with("https://") {
            return Err(String::from("update download URL must use https://"));
        }
        Ok(Self {
            version,
            download_url,
            notes_url,
            size_bytes,
        })
    }

    /// 目标语义版本号。
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// 受信任的 HTTPS 下载地址。
    #[must_use]
    pub fn download_url(&self) -> &str {
        &self.download_url
    }

    /// 可选更新说明 URL。
    #[must_use]
    pub fn notes_url(&self) -> Option<&str> {
        self.notes_url.as_deref()
    }

    /// 预估下载字节数。
    #[must_use]
    pub const fn size_bytes(&self) -> u64 {
        self.size_bytes
    }
}

/// 运行时更新状态机（覆盖检查、下载进度、签名校验、待重启、应用与失败重试）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum UpdateState {
    /// 空闲。
    #[default]
    Idle,
    /// 正在检查远端更新。
    Checking,
    /// 检测到新版本，等待用户确认下载。
    Available {
        /// 新版本号。
        version: String,
        /// 发布说明链接。
        notes_url: Option<String>,
        /// 文件大小（字节）。
        size: u64,
    },
    /// 正在流式下载更新包。
    Downloading {
        /// 已接收字节。
        received: u64,
        /// 总字节。
        total: u64,
    },
    /// 正在校验 Ed25519 签名与 SHA-256 摘要。
    Verifying,
    /// 更新已验证就绪，等待用户点击「立即重启」或「稍后」。
    Ready {
        /// 就绪版本号。
        version: String,
    },
    /// 正在原子替换并重启。
    Applying,
    /// 更新失败（保留旧版本不破坏现有安装）。
    Failed {
        /// 失败原因。
        reason: String,
        /// 是否可重试。
        can_retry: bool,
    },
}

/// 运行时更新控制器（管理状态转移、取消与延迟重启）。
#[derive(Debug, Default, Clone)]
pub struct UpdateController {
    state: UpdateState,
    deferred_version: Option<String>,
}

impl UpdateController {
    /// 当前更新状态。
    #[must_use]
    pub const fn state(&self) -> &UpdateState {
        &self.state
    }

    /// 开始检查更新。
    pub fn begin_check(&mut self) {
        self.state = UpdateState::Checking;
    }

    /// 收到远端可用版本。
    pub fn on_available(&mut self, release: &ReleaseInfo) {
        self.state = UpdateState::Available {
            version: release.version.clone(),
            notes_url: release.notes_url.clone(),
            size: release.size_bytes,
        };
    }

    /// 更新下载进度。
    pub fn on_progress(&mut self, received: u64, total: u64) {
        self.state = UpdateState::Downloading {
            received: received.min(total),
            total,
        };
    }

    /// 进入 Ed25519 签名与完整性校验阶段。
    pub fn begin_verify(&mut self) {
        self.state = UpdateState::Verifying;
    }

    /// 校验通过，进入待重启状态。
    pub fn on_verified(&mut self, version: impl Into<String>) {
        self.state = UpdateState::Ready {
            version: version.into(),
        };
    }

    /// 用户选择「稍后重启」：不阻塞当前工作，记录待重启版本并退回空闲显示。
    pub fn defer_restart(&mut self) {
        if let UpdateState::Ready { version } = &self.state {
            self.deferred_version = Some(version.clone());
            self.state = UpdateState::Idle;
        }
    }

    /// 用户取消下载或发生异常回滚。
    pub fn on_failed(&mut self, reason: impl Into<String>, can_retry: bool) {
        self.state = UpdateState::Failed {
            reason: reason.into(),
            can_retry,
        };
    }

    /// 取消进行中的检查/下载。
    pub fn cancel(&mut self) {
        self.state = UpdateState::Idle;
    }

    /// 被推迟的就绪版本号。
    #[must_use]
    pub fn deferred_version(&self) -> Option<&str> {
        self.deferred_version.as_deref()
    }
}

/// 渲染应用内更新横幅组件（复用 `ProgressRing` 与 `button_view`）。
pub fn update_banner_view(
    state: &UpdateState,
    config: &UiConfig,
    on_primary: impl Fn() + 'static,
    on_later: impl Fn() + 'static,
) -> Element {
    match state {
        UpdateState::Idle => Element::row([]),
        UpdateState::Checking | UpdateState::Verifying | UpdateState::Applying => Element::row([
            progress_ring_view(
                ProgressRing::with_all(None, 16.0, 2.0, config.reduced_motion()),
                config,
            ),
            Element::text(match state {
                UpdateState::Checking => "Checking for updates...",
                UpdateState::Verifying => "Verifying Ed25519 signature...",
                _ => "Applying update...",
            })
            .text_sm()
            .text_color(ColorToken::Text),
        ])
        .gap_2()
        .p_2()
        .bg(ColorToken::Layer)
        .rounded_md()
        .theme(config.theme()),
        UpdateState::Available { version, .. } => Element::row([
            Element::text(format!("Update {version} available"))
                .text_sm()
                .text_color(ColorToken::Text),
            button_view(
                "Download",
                Variant::Primary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_primary,
            ),
            button_view(
                "Later",
                Variant::Ghost,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_later,
            ),
        ])
        .gap_2()
        .p_2()
        .bg(ColorToken::Layer)
        .rounded_md()
        .theme(config.theme()),
        UpdateState::Downloading { received, total } => {
            let ratio = if *total == 0 {
                0.0
            } else {
                (*received as f32 / *total as f32).clamp(0.0, 1.0)
            };
            Element::row([
                progress_ring_view(
                    ProgressRing::with_all(Some(ratio), 16.0, 2.0, config.reduced_motion()),
                    config,
                ),
                Element::text(format!("Downloading {:.0}%", ratio * 100.0))
                    .text_sm()
                    .text_color(ColorToken::Text),
                button_view(
                    "Cancel",
                    Variant::Ghost,
                    WidgetSize::Sm,
                    BaseState::new(),
                    config,
                    on_later,
                ),
            ])
            .gap_2()
            .p_2()
            .bg(ColorToken::Layer)
            .rounded_md()
            .theme(config.theme())
        }
        UpdateState::Ready { version } => Element::row([
            Element::text(format!("Update {version} ready"))
                .text_sm()
                .text_color(ColorToken::Text),
            button_view(
                "Restart Now",
                Variant::Primary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_primary,
            ),
            button_view(
                "Later",
                Variant::Ghost,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_later,
            ),
        ])
        .gap_2()
        .p_2()
        .bg(ColorToken::Layer)
        .rounded_md()
        .theme(config.theme()),
        UpdateState::Failed { reason, can_retry } => {
            let mut items = vec![
                Element::text(format!("Update failed: {reason}"))
                    .text_sm()
                    .text_color(ColorToken::Danger),
            ];
            if *can_retry {
                items.push(button_view(
                    "Retry",
                    Variant::Secondary,
                    WidgetSize::Sm,
                    BaseState::new(),
                    config,
                    on_primary,
                ));
            }
            Element::row(items)
                .gap_2()
                .p_2()
                .bg(ColorToken::Layer)
                .rounded_md()
                .theme(config.theme())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updater_enforces_https_transitions_defer_and_retry() -> Result<(), String> {
        assert!(ReleaseInfo::new("1.2.0", "http://insecure.example/app", None, 1024).is_err());
        let rel = ReleaseInfo::new("1.2.0", "https://releases.apex.dev/1.2.0", None, 4096)?;
        let mut ctrl = UpdateController::default();
        ctrl.begin_check();
        ctrl.on_available(&rel);
        ctrl.on_progress(2048, 4096);
        ctrl.begin_verify();
        ctrl.on_verified("1.2.0");
        let _banner = update_banner_view(ctrl.state(), &UiConfig::default(), || {}, || {});
        ctrl.defer_restart();
        assert_eq!(ctrl.deferred_version(), Some("1.2.0"));
        assert_eq!(ctrl.state(), &UpdateState::Idle);
        ctrl.on_failed("signature mismatch", true);
        assert!(matches!(
            ctrl.state(),
            UpdateState::Failed {
                can_retry: true,
                ..
            }
        ));
        Ok(())
    }
}
