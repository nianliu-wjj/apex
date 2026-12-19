//! Window-system-independent GPU surface rendering with SDF quads, GPU triangulated vector
//! paths, byte-budgeted LRU texture residency, GPU timestamp timing, and recovery state machine.
//!
//! 只有 `gpu` feature 开启时才会引入 `wgpu`。关闭时本 crate 仍保留与后端无关的类型
//! （`Camera3D`、粒子模型），使宿主可以只链接软件后端而不把 wgpu/naga 打进产物。

mod backend;
#[cfg(feature = "gpu")]
mod batch_v5;
mod blur;
#[cfg(feature = "gpu")]
mod compositor;
mod context;
#[cfg(feature = "gpu")]
mod effects_v6;
mod external;
#[cfg(feature = "gpu")]
mod frame_gate;
mod hal_import;
mod hdr;
mod kawase;
mod layer;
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

pub use apex_base::core::Camera3D;
pub use apex_base::scene::{Particle, ParticleEmitter, ParticleSystem};
#[cfg(feature = "gpu")]
pub use backend::GpuRasterBackend;
pub use backend::{GpuBackendCapabilities, GpuBackendKind};
#[cfg(feature = "gpu")]
pub use batch_v5::{
    AtlasDirtyRegion, AtlasUploadPlanner, BatchKeyV2, BatchPlannerV2, PipelineCacheStore,
    PlannedAtlasUpload, PlannedBatch, StagingRingBelt,
};
pub use blur::{
    BLUR_UNIFORM_ALIGN, BlurPassPlan, BlurUniform, MAX_BLUR_RADIUS_PX, SEPARABLE_BLUR_WGSL,
    blur_downsample_factor, blur_padding_px, blur_premultiplied_rgba, gaussian_weights,
    plan_blur_passes,
};
#[cfg(feature = "gpu")]
pub use compositor::{
    Compositor, MAX_OFFSCREEN_EXTENT, OffscreenSlot, blend_mode_opcode, blend_rgb, blend_state_for,
};
#[cfg(feature = "gpu")]
pub use context::SharedGpuContext;
pub use context::{CustomPassContext, GpuCallbackRegistry};
#[cfg(feature = "gpu")]
pub use effects_v6::{
    EffectFallback, Projected3DNode, Scene3DNode, ShaderEffect, SpatialView, UniformBlock,
    UniformValue,
};
#[cfg(feature = "gpu")]
pub use external::ExternalFrameSource;
pub use external::{
    ExternalColor, ExternalFrameRing, ExternalSurfaceDesc, TEXTURE_ROW_ALIGNMENT, YuvMatrix,
    YuvRange, aligned_bytes_per_row, nv12_pixel_to_rgba, pack_rows_aligned,
};
pub use hal_import::{
    HalImportCapability, HalImportDescriptor, HalImportPlan, HalImportRejectReason,
    HalImportValidator, NativeHandleKind, NativeTextureFormat, NativeTextureUsage,
};
pub use hdr::{
    BlendKind, CompositeKey, DEFAULT_REF_WHITE_NITS, HDR_OUTPUT_WGSL, HdrOutputUniform,
    PQ_PEAK_NITS, SCRGB_WHITE_NITS, SourceKind, TargetMode, negotiate_target_mode,
    normalize_to_sdr_white, output_transform, pq_decode, pq_encode, scrgb_to_relative_white,
};
pub use kawase::{
    KAWASE_BLUR_WGSL, KAWASE_UNIFORM_ALIGN, KawasePassSchedule, KawaseUniform, kawase_blur_linear,
    kawase_levels, kawase_pyramid_sizes, plan_kawase_chain,
};
pub use layer::{
    DEFAULT_LAYER_BUDGET_BYTES, IsolationLayerSpec, LayerAllocation, LayerEffects, LayerId,
    LayerTextureFormat, LayerTexturePool, LayerTransform2D, PhysicalLayerRect,
    RESIZE_HYSTERESIS_PX, SIZE_BUCKET_STEP_PX, TexturePolicy,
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
pub use surface::{GpuDraw, GpuError, GpuFrame, GpuRenderCallback, GpuSurface};
#[cfg(feature = "gpu")]
pub use textures::TextureDelta;
