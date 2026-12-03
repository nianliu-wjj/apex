//! Desktop window lifecycle, logical input and cross-thread dispatch.

mod desktop;
mod dispatcher;
mod event;
mod window;

pub use desktop::{DesktopApp, DesktopError, run_window};
pub use dispatcher::{DispatchError, Dispatcher};
pub use event::{Event, ScrollDelta};
pub use window::{Window, WindowOptions};
pub use winit::event::{ElementState, Ime, KeyEvent, MouseButton};
pub use winit::keyboard::{Key, ModifiersState, NamedKey};
