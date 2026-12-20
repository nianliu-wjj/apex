//! Apex 桌面平台适配：跨平台窗口/事件/无障碍与 Windows/macOS 原生桥。
//!
//! 本模块由原 `apex-desktop` crate 合并而来；对外通过 crate 根的 `apex::platform`、
//! `apex::windows`、`apex::macos` 重导出。
//!
//! Cargo features `windows` / `macos` / `linux` 用于声明目标平台，平台专属代码仍由
//! `target_os` cfg 门控；显式启用对应 feature 时会在当前平台暴露额外的桥接导出。

pub mod macos;
pub mod platform;
pub mod windows;
