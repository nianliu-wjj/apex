//! Window-system-independent wgpu surface rendering with SDF quads, GPU triangulated vector
//! paths, byte-budgeted LRU texture residency, GPU timestamp timing, and recovery state machine.

mod batch_v5;
mod compositor;
mod effects_v6;
mod frame_gate;
mod paths;
mod quads;
mod recovery;
mod residency;
mod retained;
mod shadertoy;
mod surface;
mod textures;

pub use apex_core::Camera3D;
pub use apex_scene::{Particle, ParticleEmitter, ParticleSystem};
pub use batch_v5::{
    AtlasDirtyRegion, AtlasUploadPlanner, BatchKeyV2, BatchPlannerV2, PipelineCacheStore,
    PlannedAtlasUpload, PlannedBatch, StagingRingBelt,
};
pub use compositor::{
    Compositor, MAX_OFFSCREEN_EXTENT, OffscreenSlot, blend_mode_opcode, blend_rgb, blend_state_for,
};
pub use effects_v6::{
    EffectFallback, Projected3DNode, Scene3DNode, ShaderEffect, SpatialView, UniformBlock,
    UniformValue,
};

pub use paths::{CachedPathMesh, PathGeometryCache};
pub use recovery::{GpuRecoveryMachine, GpuRecoveryState, SurfaceAlphaMode, SurfaceOptions};
pub use residency::{DEFAULT_TEXTURE_BUDGET_BYTES, ResidencyCache, TextureResidencyStats};
pub use shadertoy::{
    ChannelSource, MAX_SHADERTOY_CHANNELS, MAX_SHADERTOY_UNIFORMS, ShaderPassSpec, ShaderToyError,
    ShaderToyGraph,
};
pub use surface::{GpuDraw, GpuError, GpuFrame, GpuSurface};
pub use textures::TextureDelta;
