//! `no_std` 图标几何与元数据（源自 Lucide）。
//!
//! 本模块由原 `apex-icons` crate 合并而来。

mod catalog;
mod data;
mod font;

pub use catalog::{
    COUNT, collect_categories, get, in_category, search, to_svg, to_svg_with_stroke,
};
pub use data::{ICONS, IconData};
pub use font::{IconCatalog, IconFont, IconFontLicense, ResolvedIcon};
