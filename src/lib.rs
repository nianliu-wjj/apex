//! Apex 引擎层：原生优先、零 WebView 的跨平台 Rust 桌面 UI 框架。
//!
//! 本 crate 聚合框架的全部引擎模块（响应式、布局、文本、虚拟化、资源、控件库、运行时、
//! 应用框架、编辑器、Markdown、终端、音频、脚本、Web 宿主、调试器与 CLI），并统一重导出
//! 底层基础层、渲染层、桌面适配层与图标/通知模块，使调用方只需依赖 `apex` 一个 crate。
//!
//! 模块划分：
//! - 引擎模块：[`reactive`] · [`layout`] · [`text`] · `r#virtual` · [`assets`] · [`components`] ·
//!   [`runtime`] · [`app`] · [`editor`] · [`terminal`] · [`audio`] · [`js`] · [`web`] ·
//!   [`inspector`] · [`cli`]；
//! - 重导出底层 crate：`apex_base`（[`core`] / [`mod@log`] / [`scene`] / [`markdown`] / [`canvas`]）、
//!   `apex_render`（[`render`] / [`software`]）、`apex_desktop`（[`platform`] / [`windows`] /
//!   [`macos`]）、`apex_icons`（[`icons`]）与 `apex_notify`（[`notify`]）。

extern crate alloc;
extern crate self as apex;

pub mod app;
pub mod assets;
pub mod audio;
pub mod base;
pub mod cli;
pub mod components;
pub mod editor;
mod fast_hash;
pub mod icons;
pub mod inspector;
pub mod js;
pub mod layout;
pub mod notify;
pub mod platform_backend;
pub mod reactive;
pub mod render_backend;
pub mod runtime;
pub mod terminal;
pub mod text;
pub mod r#virtual;
pub mod web;

// 兼容原拆包路径：合并后的内部模块仍可用 `apex_base::…`、`apex_render::…` 等路径访问，
// 外部也可通过 `apex::apex_base::…` 使用同一套模块。
pub extern crate self as apex_base;
pub extern crate self as apex_desktop;
pub extern crate self as apex_icons;
pub extern crate self as apex_notify;
pub extern crate self as apex_render;

pub use base::{canvas, core, log, markdown, scene};
pub use components::{Element, Props};
pub use notify as notifications;
pub use platform_backend::{macos, platform, windows};
pub use render_backend::{render, software};

/// 由 Cargo features 选择的目标平台开关，供构建脚本与运行时能力探测使用。
pub mod platform_features {
    /// 是否启用 `windows` feature。
    pub const WINDOWS: bool = cfg!(feature = "windows");
    /// 是否启用 `macos` feature。
    pub const MACOS: bool = cfg!(feature = "macos");
    /// 是否启用 `linux` feature。
    pub const LINUX: bool = cfg!(feature = "linux");
}
