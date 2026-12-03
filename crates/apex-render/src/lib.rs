//! Window-system-independent wgpu surface rendering.

mod quads;
mod surface;
mod textures;

pub use surface::{GpuError, GpuFrame, GpuSurface};
