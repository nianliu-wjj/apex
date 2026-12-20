//! Root UI facade re-exporting workbench subviews and top-level composition.

pub mod component_lab;
pub mod fps_bar;
pub mod header;
pub mod stress_lab;
pub mod virtual_table;
mod workbench;

pub use workbench::render_workbench;
