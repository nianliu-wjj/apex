//! On-demand desktop and headless frame orchestration.

extern crate self as apex_runtime;

mod desktop;
mod headless;
mod input;
mod presenter;
mod stats;
mod view;

pub use apex_components::{
    ColorToken, Cx, Element, Event as Emit, IntoView, Props, Role, Slot, TextCommand, Theme, Ui,
    UiError, UiStats, component, style, view,
};
pub use apex_core::{Color, PhysicalSize, Point, Rect, Rgba};
pub use apex_platform::{
    DispatchError, Dispatcher, ElementState, Event, Key, MouseButton, NamedKey, ScrollDelta,
    Window, WindowOptions,
};
pub use apex_reactive::{
    Computed, Effect, EffectPriority, Flush, Owner, Reactive, ReactiveError, Signal,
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
pub use view::{ViewHost, run_view};
