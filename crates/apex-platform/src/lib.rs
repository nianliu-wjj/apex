//! Desktop window lifecycle, dynamic multi-window control, logical input, and cross-thread dispatch.

mod clipboard;
mod desktop;
mod dispatcher;
mod event;
mod multi_window;
mod surface_ext;
mod window;

pub use accesskit;
pub use accesskit_winit::WindowEvent as AccessibilityEvent;
pub use arboard::Error as ClipboardError;
pub use clipboard::{Clipboard, SystemClipboard};
pub use desktop::{DesktopApp, DesktopError, run_window};
pub use dispatcher::{DispatchError, Dispatcher};
pub use event::{Event, PlatformTouchPhase, ScrollDelta, TouchInput};
pub use multi_window::{MultiWindowControl, WindowCommand, WindowSlotTracker, run_multi_dynamic};
pub use surface_ext::{Backdrop, BackdropMask, PollCadence, ScreenInfo, WindowLevel, WindowStyle};
pub use window::{Window, WindowOptions};
pub use winit::event::{ElementState, Ime, KeyEvent, MouseButton};
pub use winit::keyboard::{Key, ModifiersState, NamedKey};
