//! On-demand desktop and headless frame orchestration.

mod desktop;
mod headless;
mod presenter;
mod stats;

pub use apex_core::{Color, PhysicalSize};
pub use apex_platform::{
    DispatchError, Dispatcher, ElementState, Event, Key, MouseButton, NamedKey, Window,
    WindowOptions,
};
pub use desktop::{AppEvent, WindowContext, run};
pub use headless::HeadlessWindow;
pub use presenter::{Backend, RenderError};
pub use stats::FrameStats;
