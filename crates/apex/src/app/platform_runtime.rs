//! 跨平台应用宿主运行期桥接（U1/U2 主链路接线）。
//!
//! 统一封装桌面三平台的：
//! - 诚实能力探测（[`PlatformCapabilities`] + [`backdrop_capability`]）；
//! - 屏幕几何探测（macOS 经 `apex::macos::screens_or_fallback()`，Windows/Linux 统一工作区模型）；
//! - 窗口状态安全裁剪恢复（[`WindowStateStore::restore_options_clamped`]）；
//! - 原生壳层服务（[`NativeShell`]：仅在对应能力为 `Supported` 时安装菜单、托盘与全局热键）。

use apex::platform::{
    AlertSoundKind, Backdrop, CapabilitySupport, MenuSpec, NativeShell, PlatformCapabilities,
    ScreenInfo, ServiceError, ShortcutSpec, TraySpec, WindowOptions, backdrop_capability,
};

use crate::app::window_state::{WindowStateStore, clamp_window_options_to_screens};

/// 当前运行环境的平台宿主探测摘要，用于诊断日志与无头自检报告。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformRuntimeReport {
    capabilities: PlatformCapabilities,
    backdrop_support: CapabilitySupport,
    macos_backdrop: apex::macos::ResolvedBackdrop,
    screen_count: usize,
    native_menu_installed: bool,
    tray_installed: bool,
    shortcuts_registered: usize,
}

impl PlatformRuntimeReport {
    /// 平台三态能力矩阵。
    #[must_use]
    pub const fn capabilities(&self) -> PlatformCapabilities {
        self.capabilities
    }

    /// 窗口原生背景材质支持等级。
    #[must_use]
    pub const fn backdrop_support(&self) -> CapabilitySupport {
        self.backdrop_support
    }

    /// macOS 背景降级链解析结果（非 macOS 恒为 `SolidFallback`）。
    #[must_use]
    pub const fn macos_backdrop(&self) -> apex::macos::ResolvedBackdrop {
        self.macos_backdrop
    }

    /// 已探测的可用屏幕数量。
    #[must_use]
    pub const fn screen_count(&self) -> usize {
        self.screen_count
    }

    /// 是否已按能力安装原生菜单。
    #[must_use]
    pub const fn native_menu_installed(&self) -> bool {
        self.native_menu_installed
    }

    /// 是否已按能力安装系统托盘。
    #[must_use]
    pub const fn tray_installed(&self) -> bool {
        self.tray_installed
    }

    /// 已注册的全局热键数量。
    #[must_use]
    pub const fn shortcuts_registered(&self) -> usize {
        self.shortcuts_registered
    }
}

/// 跨平台主窗口运行期集成器，消除 `apex-macos` / `apex-windows` / `NativeShell` 主链路孤岛。
pub struct PlatformRuntime {
    capabilities: PlatformCapabilities,
    backdrop_support: CapabilitySupport,
    macos_caps: apex::macos::MacCapabilities,
    screens: Vec<ScreenInfo>,
    shell: NativeShell,
    native_menu_installed: bool,
    tray_installed: bool,
}

impl std::fmt::Debug for PlatformRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlatformRuntime")
            .field("capabilities", &self.capabilities)
            .field("backdrop_support", &self.backdrop_support)
            .field("macos_caps", &self.macos_caps)
            .field("screens", &self.screens.len())
            .field("native_menu_installed", &self.native_menu_installed)
            .field("tray_installed", &self.tray_installed)
            .finish()
    }
}

impl Default for PlatformRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformRuntime {
    /// 初始化跨平台运行期：探测平台能力、背景材质与可用屏幕集合。
    #[must_use]
    pub fn new() -> Self {
        let capabilities = PlatformCapabilities::detect();
        let backdrop_support = backdrop_capability();
        let macos_caps = apex::macos::detect_capabilities();
        let screens = apex::macos::screens_or_fallback();

        #[cfg(target_os = "windows")]
        let windows_backdrop_cap = apex::windows::detect_capability();
        #[cfg(all(feature = "logging", target_os = "windows"))]
        apex::log::info!(
            target: "apex.app.platform",
            windows_backdrop = ?windows_backdrop_cap,
            screens = screens.len(),
            "initialized Windows PlatformRuntime"
        );
        #[cfg(all(not(feature = "logging"), target_os = "windows"))]
        let _ = windows_backdrop_cap;

        #[cfg(all(feature = "logging", not(target_os = "windows")))]
        apex::log::info!(
            target: "apex.app.platform",
            is_macos = macos_caps.is_macos(),
            backdrop = ?backdrop_support,
            screens = screens.len(),
            "initialized PlatformRuntime"
        );

        Self {
            capabilities,
            backdrop_support,
            macos_caps,
            screens,
            shell: NativeShell::new(),
            native_menu_installed: false,
            tray_installed: false,
        }
    }

    /// 以显式屏幕列表构造运行期（便于跨平台确定性单元测试多屏裁剪）。
    #[must_use]
    pub fn with_screens(mut self, screens: Vec<ScreenInfo>) -> Self {
        self.screens = screens;
        self
    }

    /// 返回平台能力矩阵。
    #[must_use]
    pub const fn capabilities(&self) -> PlatformCapabilities {
        self.capabilities
    }

    /// 返回当前背景材质支持等级。
    #[must_use]
    pub const fn backdrop_support(&self) -> CapabilitySupport {
        self.backdrop_support
    }

    /// 返回探测到的可用屏幕集合。
    #[must_use]
    pub fn screens(&self) -> &[ScreenInfo] {
        &self.screens
    }

    /// 按 macOS 能力链解析请求的背景材质（非 macOS 安全降级为 `SolidFallback`）。
    #[must_use]
    pub fn resolve_macos_backdrop(&self, requested: Backdrop) -> apex::macos::ResolvedBackdrop {
        apex::macos::resolve_backdrop(requested, self.macos_caps)
    }

    /// 准备主窗口启动选项：从 [`WindowStateStore`] 恢复并裁剪到当前可用屏幕工作区。
    #[must_use]
    pub fn prepare_window_options(
        &self,
        window_id: &str,
        base: WindowOptions,
        store: Option<&WindowStateStore>,
    ) -> WindowOptions {
        match store {
            Some(saved) => saved.restore_options_clamped(window_id, base, &self.screens),
            None => clamp_window_options_to_screens(base, &self.screens),
        }
    }

    /// 若当前构建支持原生菜单，则安装菜单；否则安全降级返回 `Ok(false)`。
    ///
    /// # Errors
    /// 原生菜单后端返回错误时透传 [`ServiceError`]。
    pub fn install_menu_if_supported(&mut self, spec: MenuSpec) -> Result<bool, ServiceError> {
        if self.capabilities.native_menu() != CapabilitySupport::Supported {
            return Ok(false);
        }
        self.shell.install_menu(spec)?;
        self.native_menu_installed = true;
        Ok(true)
    }

    /// 若当前构建支持系统托盘，则安装托盘；否则安全降级返回 `Ok(false)`。
    ///
    /// # Errors
    /// 原生托盘后端返回错误时透传 [`ServiceError`]。
    pub fn install_tray_if_supported(&mut self, spec: TraySpec) -> Result<bool, ServiceError> {
        if self.capabilities.tray_icon() != CapabilitySupport::Supported {
            return Ok(false);
        }
        self.shell.install_tray(spec)?;
        self.tray_installed = true;
        Ok(true)
    }

    /// 若当前构建支持全局热键，则注册热键；否则安全降级返回 `Ok(false)`。
    ///
    /// # Errors
    /// 原生热键后端返回错误时透传 [`ServiceError`]。
    pub fn register_shortcut_if_supported(
        &mut self,
        spec: ShortcutSpec,
    ) -> Result<bool, ServiceError> {
        if self.capabilities.global_hotkeys() != CapabilitySupport::Supported {
            return Ok(false);
        }
        self.shell.register_shortcut(spec)?;
        Ok(true)
    }

    /// 拉取原生菜单、托盘或全局热键触发的待处理动作 ID 列表。
    #[must_use]
    pub fn poll_shell_actions(&self) -> Vec<String> {
        self.shell.poll_actions()
    }

    /// 播放当前平台的原生系统提示音：macOS 零子进程调用 `NSBeep()`、Windows 走 `MessageBeep`、
    /// Linux 走 `canberra-gtk-play` / `paplay`；`muted = true` 时安全跳过。
    ///
    /// # Errors
    /// 平台音频后端不可用或调用失败时返回 [`ServiceError`]。
    pub fn play_alert_sound(&self, kind: AlertSoundKind, muted: bool) -> Result<(), ServiceError> {
        if muted {
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            let _ = kind;
            if apex::macos::play_alert_beep() {
                Ok(())
            } else {
                Err(ServiceError::Unsupported("alert_sound.macos_nsbeep"))
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            use apex::platform::{AlertSoundService as _, NativeAlertSound};
            let mut sound = NativeAlertSound::new();
            sound.play_alert(kind)
        }
    }

    /// 设置原生应用图标徽章：macOS 主线程直连 AppKit `NSDockTile`，其余平台诚实返回 `Unsupported`。
    ///
    /// # Errors
    /// 非 macOS 或非主线程环境返回 [`ServiceError::Unsupported`]。
    pub fn set_dock_badge(&self, label: Option<&str>) -> Result<(), ServiceError> {
        #[cfg(target_os = "macos")]
        {
            apex::macos::set_dock_badge(label)
                .map_err(|_| ServiceError::Unsupported("desktop_integration.macos_dock_badge"))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = label;
            Err(ServiceError::Unsupported("desktop_integration.dock_badge"))
        }
    }

    /// 生成当前平台运行期状态摘要快照。
    #[must_use]
    pub fn report(&self, requested_backdrop: Backdrop) -> PlatformRuntimeReport {
        PlatformRuntimeReport {
            capabilities: self.capabilities,
            backdrop_support: self.backdrop_support,
            macos_backdrop: self.resolve_macos_backdrop(requested_backdrop),
            screen_count: self.screens.len(),
            native_menu_installed: self.native_menu_installed,
            tray_installed: self.tray_installed,
            shortcuts_registered: self.shell.shortcuts().len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apex::core::Rect;
    use apex::platform::{MenuItemSpec, WindowStateSnapshot};

    #[test]
    fn platform_runtime_probes_capabilities_clamps_window_and_degrades_shell_cleanly() {
        let Some(frame) = Rect::from_xywh(0.0, 0.0, 1280.0, 800.0) else {
            return;
        };
        let Some(work) = Rect::from_xywh(0.0, 30.0, 1280.0, 770.0) else {
            return;
        };
        let mut runtime = PlatformRuntime::new().with_screens(vec![ScreenInfo::new(
            0, "Primary", frame, work, 2.0, 30.0, None, None,
        )]);

        let path = std::env::temp_dir().join(format!("apex-pr-state-{}.tsv", std::process::id()));
        let mut store = WindowStateStore::load(&path);
        store.record(
            "main",
            WindowStateSnapshot::new((1920, 1080), Some((-500.0, -50.0)), false, false, 2.0),
        );
        let opts = runtime.prepare_window_options(
            "main",
            WindowOptions::new("Demo", 800, 600),
            Some(&store),
        );
        let (w, h) = opts.logical_size();
        assert!(w <= 1280);
        assert!(h <= 770);
        assert_eq!(opts.position(), Some((0.0, 30.0)));

        let menu = MenuSpec::new("File", [MenuItemSpec::new("quit", "Quit")]);
        let installed = runtime.install_menu_if_supported(menu);
        // macOS 在开启 native-shell 时 `muda::Menu` 强制要求主线程；测试框架运行于工作线程时会诚实返回错误而不 panic。
        if cfg!(all(target_os = "macos", feature = "native-shell")) {
            assert!(installed.is_ok() || matches!(installed, Err(ServiceError::Failed { .. })));
        } else {
            assert!(installed.is_ok());
        }
        assert!(runtime.poll_shell_actions().is_empty());

        let report = runtime.report(Backdrop::Vibrancy { dark: true });
        assert_eq!(report.screen_count(), 1);
        assert_eq!(
            report.capabilities().notifications(),
            CapabilitySupport::Degraded
        );
    }
}
