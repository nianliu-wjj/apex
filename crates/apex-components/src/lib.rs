//! Author-facing elements and their retained scene/layout projection.

extern crate self as apex_components;

mod component;
mod element;
mod error;
mod macros;
mod paint;
mod props;
mod tree;

#[doc(hidden)]
pub use apex_macros::{__style, __view};
pub use apex_macros::{Props, component};
pub use component::{Cx, IntoView};
pub use element::{Element, Role};
pub use error::UiError;
pub use props::{Event, Props, Slot};
pub use tree::{Ui, UiStats};
