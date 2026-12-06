//! Window-system-independent wgpu surface rendering with SDF quads, GPU triangulated vector
//! paths, byte-budgeted LRU texture residency, GPU timestamp timing, and recovery state machine.

mod frame_gate;
mod paths;
mod quads;
mod recovery;
mod residency;
mod retained;
mod shadertoy;
mod surface;
mod textures;

pub use paths::{CachedPathMesh, PathGeometryCache};
pub use recovery::{GpuRecoveryMachine, GpuRecoveryState, SurfaceAlphaMode, SurfaceOptions};
pub use residency::{DEFAULT_TEXTURE_BUDGET_BYTES, ResidencyCache, TextureResidencyStats};
pub use shadertoy::{
    ChannelSource, MAX_SHADERTOY_CHANNELS, MAX_SHADERTOY_UNIFORMS, ShaderPassSpec, ShaderToyError,
    ShaderToyGraph,
};
pub use surface::{GpuDraw, GpuError, GpuFrame, GpuSurface};
pub use textures::TextureDelta;
