//! `no_std` icon geometry and metadata (name, category, keywords), sourced from Lucide.
//!
//! Icons are generated from `lucide-static` (ISC License); see `LICENSE-LUCIDE`.
//! Each icon is a 24x24 stroked path; renderers apply `currentColor` and a 2px stroke.

#![no_std]

extern crate alloc;

mod catalog;
mod data;
mod font;

pub use catalog::{
    COUNT, collect_categories, get, in_category, search, to_svg, to_svg_with_stroke,
};
pub use data::{ICONS, IconData};
pub use font::{IconCatalog, IconFont, IconFontLicense, ResolvedIcon};
