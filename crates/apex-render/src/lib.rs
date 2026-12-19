//! Apex 渲染层：wgpu（DX12 / Metal / Vulkan）GPU 渲染后端与确定性 CPU 软件光栅后端。
//!
//! 模块划分：
//! - [`render`]：场景合成、批处理、着色器、驻留缓存与 GPU 恢复状态机；
//! - [`software`]：逐像素软件光栅器、帧缓冲、损伤区域与材质合成。

extern crate self as apex_render;

pub mod render;
pub mod software;
