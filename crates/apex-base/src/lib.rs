//! Apex 基础层：几何/色彩/定点数、结构化日志、保留式场景图、Markdown 解析与矢量画布。
//!
//! 本 crate 位于依赖图最底层，不依赖工作区其他引擎 crate，仅被 `apex`、`apex-render`、
//! `apex-desktop` 与 `apex-test` 复用，用于打破渲染/桌面适配层与引擎层之间的循环依赖。
//!
//! 模块划分：
//! - [`core`]：几何、色彩、定点数与基础数据结构；
//! - [`mod@log`]：零依赖结构化日志、跨度追踪与诊断；
//! - [`scene`]：保留式场景图、脏区与合成基元；
//! - [`markdown`]：流式 Markdown 与数学公式解析；
//! - [`canvas`]：矢量画布、图表与路径几何。

extern crate self as apex_base;

pub mod canvas;
pub mod core;
pub mod log;
pub mod markdown;
pub mod scene;
