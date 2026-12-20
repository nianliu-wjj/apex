//! Apex 渲染后端：wgpu GPU 渲染与确定性 CPU 软件光栅。
//!
//! 本模块由原 `apex-render` crate 合并而来；对外通过 crate 根的 `apex::render`、
//! `apex::software` 重导出。

pub mod render;
pub mod software;
