//! Deterministic CPU framebuffer for offscreen tests and software presentation.

mod framebuffer;
mod layer;
mod material;
mod raster;

pub use framebuffer::{Framebuffer, FramebufferError};
pub use layer::{SoftwareLayer, SoftwareLayerPool};
pub use material::{MaterialKind, MaterialSurfaceParams, render_material_backdrop};
pub use raster::text_gamma_lut;
