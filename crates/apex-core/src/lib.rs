//! Geometry, color, and identities shared by Apex crates.

mod color;
mod geometry;
mod id;

pub use color::{Color, OklabColor, Rgba, SeedPalette};
pub use geometry::{PhysicalSize, Point, Rect, RoundedRectHit};
pub use id::NodeId;
