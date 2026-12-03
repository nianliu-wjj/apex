//! Window-system-independent wgpu surface rendering.

mod quads;
mod surface;

pub use surface::{GpuError, GpuFrame, GpuSurface};
