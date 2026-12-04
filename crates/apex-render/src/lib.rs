//! Window-system-independent wgpu surface rendering.

mod frame_gate;
mod quads;
mod residency;
mod surface;
mod textures;

pub use residency::{DEFAULT_TEXTURE_BUDGET_BYTES, ResidencyCache, TextureResidencyStats};
pub use surface::{GpuDraw, GpuError, GpuFrame, GpuSurface};
