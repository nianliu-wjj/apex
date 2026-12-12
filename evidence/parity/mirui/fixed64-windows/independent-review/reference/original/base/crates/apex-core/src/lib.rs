//! Geometry, color, and identities shared by Apex crates.

mod color;
mod cursor;
mod fixed;
mod geometry;
mod id;
mod spatial;

pub use color::{Color, OklabColor, Rgba, SeedPalette};
pub use cursor::CursorStyle;
pub use fixed::Fixed;
pub use geometry::{PhysicalSize, Point, Rect, RoundedRectHit};
pub use id::NodeId;
pub use spatial::Camera3D;
