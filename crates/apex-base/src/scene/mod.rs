//! Retained display nodes, 16x16 tile damage tracking, vector path primitives, and backend-independent paint order.

mod bitmap;
mod callback;
mod damage;
mod graph;
mod layer;
mod paint_cache;
mod particles;
mod path;
mod quad;
mod shadow;

pub use crate::core::NodeId;
pub use bitmap::{Bitmap, BitmapError, BitmapFormat, ImageQuad, Primitive};
pub use callback::{
    CallbackPrimitive, CoverageStrip, EncodedStrips, GpuCallback, STRIP_HEIGHT, SoftwareCallbackFn,
    StripEncoder,
};
pub use damage::{DamageTracker, DirtyBoundary, DirtyFlags};
pub use graph::{
    BatchKey, BatchKind, Node, PaintBatch, PaintItem, PaintScratch, Scene, SceneChange, SceneError,
};
pub use layer::{
    BackgroundImageSpec, BackgroundRepeat, BackgroundScope, BackgroundSize, BlendMode,
    DEFAULT_RESIZE_STABLE_FRAMES, DEFAULT_RETAINED_MIN_DRAW_COST, IntermediateTextureError,
    LayerEffect, LayerLease, LayerSchedule, MAX_BACKGROUND_TILES, RetainedLayerCache,
    RetainedLayerStats,
};
pub use paint_cache::{
    BoundsEntry, BoundsTree, HitNode, MultiBufferDamage, NamedHitTree, PaintCache, PaintCacheEntry,
    RepaintFrame,
};
pub use particles::{Particle, ParticleEmitter, ParticleSystem};
pub use path::{AaVertex, LineCap, LineJoin, PathPrim, PathStroke, inverse_rounded_rect};
pub use quad::{Fill, LinearGradient, Quad};
pub use shadow::{
    LayerSpec, MAX_BACKDROP_BLUR_RADIUS, MAX_OFFSCREEN_LAYERS, RenderGraph, RenderPassOp,
    ShadowQuad, Subsurface, SubsurfaceHost, SubsurfaceInputPolicy, SubsurfaceKind,
};
