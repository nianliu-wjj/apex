//! Apex 基础模块：几何/色彩/定点数、结构化日志、保留式场景图、Markdown 解析与矢量画布。
//!
//! 本模块由原 `apex-base` crate 合并而来；对外仍通过 crate 根的 `apex::core`、
//! `apex::log`、`apex::scene`、`apex::markdown`、`apex::canvas` 重导出。

pub mod canvas;
pub mod core;
pub mod log;
pub mod markdown;
pub mod scene;
