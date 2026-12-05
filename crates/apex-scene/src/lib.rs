//! Retained display nodes, 16x16 tile damage tracking, vector path primitives, and backend-independent paint order.

mod bitmap;
mod damage;
mod graph;
mod path;
mod quad;

pub use apex_core::NodeId;
pub use bitmap::{Bitmap, BitmapError, BitmapFormat, ImageQuad, Primitive};
pub use damage::{DamageTracker, DirtyBoundary, DirtyFlags};
pub use graph::{Node, PaintItem, Scene, SceneChange, SceneError};
pub use path::{AaVertex, LineCap, LineJoin, PathPrim, PathStroke};
pub use quad::{Fill, Quad};
