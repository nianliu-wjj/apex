//! Geometry, color, and identities shared by Apex crates.

mod color;
mod geometry;
mod id;

pub use color::{Color, Rgba};
pub use geometry::{PhysicalSize, Point, Rect};
pub use id::NodeId;
