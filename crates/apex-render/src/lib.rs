//! Window-system-independent GPU surface rendering with SDF quads, GPU triangulated vector
//! paths, byte-budgeted LRU texture residency, GPU timestamp timing, and recovery state machine.
//!
//! 只有 `gpu` feature 开启时才会引入 `wgpu`。关闭时本 crate 仍保留与后端无关的类型
//! （`Camera3D`、粒子模型），使宿主可以只链接软件后端而不把 wgpu/naga 打进产物。

mod backend;
#[cfg(feature = "gpu")]
mod batch_v5;
#[cfg(feature = "gpu")]
mod compositor;
#[cfg(feature = "gpu")]
mod effects_v6;
#[cfg(feature = "gpu")]
mod frame_gate;
#[cfg(feature = "gpu")]
mod paths;
#[cfg(feature = "gpu")]
mod quads;
#[cfg(feature = "gpu")]
mod recovery;
#[cfg(feature = "gpu")]
mod residency;
#[cfg(feature = "gpu")]
mod retained;
#[cfg(feature = "gpu")]
mod shadertoy;
#[cfg(feature = "gpu")]
mod surface;
#[cfg(feature = "gpu")]
mod textures;

pub use apex_core::Camera3D;
pub use apex_scene::{Particle, ParticleEmitter, ParticleSystem};
#[cfg(feature = "gpu")]
pub use backend::GpuRasterBackend;
pub use backend::{GpuBackendCapabilities, GpuBackendKind};
#[cfg(feature = "gpu")]
pub use batch_v5::{
    AtlasDirtyRegion, AtlasUploadPlanner, BatchKeyV2, BatchPlannerV2, PipelineCacheStore,
    PlannedAtlasUpload, PlannedBatch, StagingRingBelt,
};
#[cfg(feature = "gpu")]
pub use compositor::{
    Compositor, MAX_OFFSCREEN_EXTENT, OffscreenSlot, blend_mode_opcode, blend_rgb, blend_state_for,
};
#[cfg(feature = "gpu")]
pub use effects_v6::{
    EffectFallback, Projected3DNode, Scene3DNode, ShaderEffect, SpatialView, UniformBlock,
    UniformValue,
};

#[cfg(feature = "gpu")]
pub use paths::{CachedPathMesh, PathGeometryCache};
#[cfg(feature = "gpu")]
pub use recovery::{GpuRecoveryMachine, GpuRecoveryState, SurfaceAlphaMode, SurfaceOptions};
#[cfg(feature = "gpu")]
pub use residency::{DEFAULT_TEXTURE_BUDGET_BYTES, ResidencyCache, TextureResidencyStats};
#[cfg(feature = "gpu")]
pub use shadertoy::{
    ChannelSource, MAX_SHADERTOY_CHANNELS, MAX_SHADERTOY_UNIFORMS, ShaderPassSpec, ShaderToyError,
    ShaderToyGraph,
};
#[cfg(feature = "gpu")]
pub use surface::{GpuDraw, GpuError, GpuFrame, GpuSurface};
#[cfg(feature = "gpu")]
pub use textures::TextureDelta;
