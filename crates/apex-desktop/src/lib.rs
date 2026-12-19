//! Apex 桌面平台适配层：跨平台窗口/事件/剪贴板/无障碍/系统服务，以及 Windows 与 macOS 原生桥。
//!
//! 模块划分：
//! - [`platform`]：winit 窗口、输入路由、剪贴板、无障碍、对话框与系统外壳集成；
//! - [`windows`]：Win32 原生桥（DWM 材质、DPAPI 秘密存储等），逐处 `#[allow(unsafe_code)]`；
//! - [`macos`]：AppKit 原生桥（材质、刘海屏、屏幕探测等），逐处 `#[allow(unsafe_code)]`。

extern crate self as apex_desktop;

pub mod macos;
pub mod platform;
pub mod windows;
