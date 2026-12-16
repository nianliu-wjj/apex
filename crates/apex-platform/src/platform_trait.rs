//! 平台扩展性分层 trait（见 `docs/apex-optimization-requirements.md` §7.1–§7.3）。
//!
//! 当前优先支持桌面三端（Windows / macOS / Linux），同时通过统一分层 trait 显式预留
//! 未来移动端（Android / iOS）与鸿蒙（HarmonyOS ArkUI XComponent）的扩展点：
//! - 生命周期（前台/后台/低内存）
//! - 安全区（刘海/挖孔/手势条 `PlatformSafeArea`）
//! - 软键盘与输入法几何
//! - 刷新率 / 屏幕密度 / 帧时钟
//! - 严格保持核心 crate `#![forbid(unsafe_code)]`，任何平台 FFI 隔离在白名单独立 crate 中。

use std::time::{Duration, Instant};

/// 目标运行平台枚举（桌面优先 + 移动/鸿蒙预留）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlatformTarget {
    /// Windows（DX12 + DirectWrite + UIA）。
    Windows,
    /// macOS（Metal + CoreText + AX API）。
    MacOs,
    /// Linux（Vulkan/GL + Pango + AT-SPI）。
    Linux,
    /// Android（预留：GLES/Vulkan + Android Text + TalkBack）。
    Android,
    /// iOS（预留：Metal + CoreText + UIAccessibility）。
    Ios,
    /// HarmonyOS（预留：ArkUI XComponent + Vulkan/GLES + ArkUI Accessibility）。
    HarmonyOs,
}

impl PlatformTarget {
    /// 当前编译目标平台。
    #[must_use]
    pub const fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "android")]
        {
            Self::Android
        }
        #[cfg(target_os = "ios")]
        {
            Self::Ios
        }
        #[cfg(not(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "android",
            target_os = "ios"
        )))]
        {
            Self::Linux
        }
    }

    /// 是否为当前一等支持的桌面端目标。
    #[must_use]
    pub const fn is_desktop(self) -> bool {
        matches!(self, Self::Windows | Self::MacOs | Self::Linux)
    }
}

/// 跨桌面与移动/鸿蒙的统一应用生命周期事件（见 §7.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformLifecycle {
    /// 应用进入前台可交互。
    Foreground,
    /// 应用退入后台（暂停动画/动图/非必要定时器）。
    Background,
    /// 系统发出低内存警告（触发图片/图层 LRU 激进回收）。
    LowMemory,
    /// 应用即将终止。
    WillTerminate,
}

/// 屏幕安全区留白（刘海、灵动岛、系统手势条，逻辑像素）。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PlatformSafeArea {
    top: f32,
    right: f32,
    bottom: f32,
    left: f32,
}

impl PlatformSafeArea {
    /// 构造安全区留白。
    #[must_use]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// 顶部安全区。
    #[must_use]
    pub const fn top(&self) -> f32 {
        self.top
    }

    /// 右侧安全区。
    #[must_use]
    pub const fn right(&self) -> f32 {
        self.right
    }

    /// 底部安全区。
    #[must_use]
    pub const fn bottom(&self) -> f32 {
        self.bottom
    }

    /// 左侧安全区。
    #[must_use]
    pub const fn left(&self) -> f32 {
        self.left
    }
}

/// 软键盘可见状态与高度（移动/平板/触控桌面预留）。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct SoftKeyboardMetrics {
    visible: bool,
    height_logical: f32,
}

impl SoftKeyboardMetrics {
    /// 构造软键盘度量。
    #[must_use]
    pub const fn new(visible: bool, height_logical: f32) -> Self {
        Self {
            visible,
            height_logical,
        }
    }

    /// 是否弹出可见。
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// 遮挡视口底部的逻辑高度。
    #[must_use]
    pub const fn height_logical(&self) -> f32 {
        self.height_logical
    }
}

/// 窗口后端子 trait（见 §7.1 类图）。
pub trait WindowBackend {
    /// 当前目标平台类型。
    fn target(&self) -> PlatformTarget;
    /// 当前安全区留白。
    fn safe_area(&self) -> PlatformSafeArea {
        PlatformSafeArea::default()
    }
    /// 当前软键盘度量。
    fn soft_keyboard(&self) -> SoftKeyboardMetrics {
        SoftKeyboardMetrics::default()
    }
}

/// GPU 表面提供者子 trait（见 §7.1 类图）。
pub trait GpuProvider {
    /// 当前平台是否可用硬件 GPU 表面。
    fn has_gpu_surface(&self) -> bool;
    /// 首选原生图形 API 名称（`"dx12"` / `"metal"` / `"vulkan"` / `"gles"`）。
    fn preferred_api(&self) -> &'static str;
}

/// 文本服务提供者子 trait（见 §7.1 类图）。
pub trait TextProvider {
    /// 平台原生文本引擎名称（`"directwrite"` / `"coretext"` / `"pango"` / `"parley"`）。
    fn native_text_engine(&self) -> &'static str;
}

/// 输入后端子 trait（见 §7.1 类图）。
pub trait InputBackend {
    /// 是否支持硬件触摸与多点手势。
    fn supports_touch(&self) -> bool;
    /// 是否支持原生 IME 组合输入。
    fn supports_ime(&self) -> bool;
}

/// 无障碍后端子 trait（见 §7.1 类图）。
pub trait AccessibilityBackend {
    /// 底层辅助技术桥名称（`"uia"` / `"ax"` / `"at-spi"` / `"talkback"` / `"arkui-a11y"`）。
    fn bridge_name(&self) -> &'static str;
}

/// 帧时钟子 trait（见 §7.1 类图）。
pub trait FrameClock {
    /// 当前单调时钟时刻。
    fn now(&self) -> Instant;
    /// 当前显示器标称刷新率（Hz）。
    fn refresh_rate_hz(&self) -> f32;
    /// 推荐帧预算时长。
    fn frame_budget(&self) -> Duration {
        let hz = self.refresh_rate_hz().max(30.0);
        Duration::from_secs_f64(1.0 / f64::from(hz))
    }
}

/// 顶层平台组合 trait：汇总七大子域抽象，允许桌面/移动/鸿蒙零侵入接入核心运行时。
pub trait Platform {
    /// 窗口子域。
    type Window: WindowBackend;
    /// GPU 子域。
    type Gpu: GpuProvider;
    /// 文本子域。
    type Text: TextProvider;
    /// 输入子域。
    type Input: InputBackend;
    /// 无障碍子域。
    type A11y: AccessibilityBackend;
    /// 帧时钟子域。
    type Clock: FrameClock;

    /// 访问窗口子域。
    fn window(&self) -> &Self::Window;
    /// 访问 GPU 子域。
    fn gpu(&self) -> &Self::Gpu;
    /// 访问文本子域。
    fn text(&self) -> &Self::Text;
    /// 访问输入子域。
    fn input(&self) -> &Self::Input;
    /// 访问无障碍子域。
    fn accessibility(&self) -> &Self::A11y;
    /// 访问帧时钟子域。
    fn clock(&self) -> &Self::Clock;
}

/// 当前桌面平台的默认轻量描述实现（纯安全 Rust，0 unsafe）。
#[derive(Debug, Clone, Copy)]
pub struct DesktopPlatformProfile {
    target: PlatformTarget,
    refresh_hz: f32,
}

impl Default for DesktopPlatformProfile {
    fn default() -> Self {
        Self {
            target: PlatformTarget::current(),
            refresh_hz: 60.0,
        }
    }
}

impl DesktopPlatformProfile {
    /// 以指定刷新率构造桌面平台档案。
    #[must_use]
    pub const fn with_refresh_hz(target: PlatformTarget, refresh_hz: f32) -> Self {
        Self { target, refresh_hz }
    }
}

impl WindowBackend for DesktopPlatformProfile {
    fn target(&self) -> PlatformTarget {
        self.target
    }
}

impl GpuProvider for DesktopPlatformProfile {
    fn has_gpu_surface(&self) -> bool {
        true
    }

    fn preferred_api(&self) -> &'static str {
        match self.target {
            PlatformTarget::Windows => "dx12",
            PlatformTarget::MacOs | PlatformTarget::Ios => "metal",
            PlatformTarget::Linux | PlatformTarget::Android | PlatformTarget::HarmonyOs => "vulkan",
        }
    }
}

impl TextProvider for DesktopPlatformProfile {
    fn native_text_engine(&self) -> &'static str {
        match self.target {
            PlatformTarget::Windows => "directwrite",
            PlatformTarget::MacOs | PlatformTarget::Ios => "coretext",
            PlatformTarget::Linux => "pango",
            PlatformTarget::Android | PlatformTarget::HarmonyOs => "parley",
        }
    }
}

impl InputBackend for DesktopPlatformProfile {
    fn supports_touch(&self) -> bool {
        !self.target.is_desktop() || self.target == PlatformTarget::Windows
    }

    fn supports_ime(&self) -> bool {
        true
    }
}

impl AccessibilityBackend for DesktopPlatformProfile {
    fn bridge_name(&self) -> &'static str {
        match self.target {
            PlatformTarget::Windows => "uia",
            PlatformTarget::MacOs | PlatformTarget::Ios => "ax",
            PlatformTarget::Linux => "at-spi",
            PlatformTarget::Android => "talkback",
            PlatformTarget::HarmonyOs => "arkui-a11y",
        }
    }
}

impl FrameClock for DesktopPlatformProfile {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn refresh_rate_hz(&self) -> f32 {
        self.refresh_hz
    }
}

impl Platform for DesktopPlatformProfile {
    type Window = Self;
    type Gpu = Self;
    type Text = Self;
    type Input = Self;
    type A11y = Self;
    type Clock = Self;

    fn window(&self) -> &Self::Window {
        self
    }
    fn gpu(&self) -> &Self::Gpu {
        self
    }
    fn text(&self) -> &Self::Text {
        self
    }
    fn input(&self) -> &Self::Input {
        self
    }
    fn accessibility(&self) -> &Self::A11y {
        self
    }
    fn clock(&self) -> &Self::Clock {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_trait_hierarchy_covers_desktop_and_reserved_mobile_harmony_targets() {
        let win = DesktopPlatformProfile::with_refresh_hz(PlatformTarget::Windows, 180.0);
        assert!(win.window().target().is_desktop());
        assert_eq!(win.gpu().preferred_api(), "dx12");
        assert_eq!(win.text().native_text_engine(), "directwrite");
        assert_eq!(win.accessibility().bridge_name(), "uia");
        assert!(win.clock().frame_budget() <= Duration::from_micros(5_600));

        let harmony = DesktopPlatformProfile::with_refresh_hz(PlatformTarget::HarmonyOs, 120.0);
        assert!(!harmony.window().target().is_desktop());
        assert_eq!(harmony.gpu().preferred_api(), "vulkan");
        assert_eq!(harmony.accessibility().bridge_name(), "arkui-a11y");
        assert!(harmony.input().supports_touch());
        assert!(harmony.input().supports_ime());
    }
}
