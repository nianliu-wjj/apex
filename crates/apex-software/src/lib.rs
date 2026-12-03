//! Deterministic CPU framebuffer for offscreen tests and software presentation.

mod framebuffer;
mod raster;

pub use framebuffer::{Framebuffer, FramebufferError};
