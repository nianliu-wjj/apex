//! On-demand desktop and headless frame orchestration.

mod desktop;
mod headless;
mod presenter;
mod stats;

pub use apex_core::{Color, PhysicalSize, Rect, Rgba};
pub use apex_platform::{
    DispatchError, Dispatcher, ElementState, Event, Key, MouseButton, NamedKey, Window,
    WindowOptions,
};
pub use apex_render::GpuFrame;
pub use apex_scene::{
    Bitmap, BitmapError, BitmapFormat, Fill, ImageQuad, Node, NodeId, Primitive, Quad, Scene,
    SceneError,
};
pub use desktop::{AppEvent, WindowContext, run};
pub use headless::HeadlessWindow;
pub use presenter::{Backend, RenderError};
pub use stats::FrameStats;
