//! Geometry, color, and identities shared by Apex crates.

mod color;
mod cursor;
mod fixed;
mod fixed64;
mod fixed_math;
mod geometry;
mod id;
mod num;
mod spatial;

pub use color::{Color, OklabColor, Rgba, SeedPalette};
pub use cursor::CursorStyle;
pub use fixed::Fixed;
pub use fixed64::Fixed64;
pub use geometry::{PhysicalSize, Point, Rect, RoundedRectHit};
pub use id::NodeId;
pub use num::Num;
pub use spatial::Camera3D;
