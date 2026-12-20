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

extern crate self as apex;

pub mod app;
pub mod assets;
pub mod audio;
pub mod cli;
pub mod components;
pub mod editor;
mod fast_hash;
pub mod inspector;
pub mod js;
pub mod layout;
pub mod reactive;
pub mod runtime;
pub mod terminal;
pub mod text;
pub mod r#virtual;
pub mod web;

pub use apex_base::{canvas, core, log, markdown, scene};
pub use apex_desktop::{macos, platform, windows};
pub use apex_icons as icons;
pub use apex_notify as notify;
pub use apex_render::{render, software};
pub use components::{Element, Props};
