//! WebAssembly 宿主运行时：把保留式 `Element` 树用软件光栅渲染成 RGBA 字节，供 JS
//! 画布 `ImageData` 直接上传；指针/滚动事件按逻辑坐标转发回 `Ui`。
//!
//! 本 crate 不含 DOM 无障碍代理（AccessKit 浏览器桥），也不自行加载系统字体；
//! 宿主可调用 [`WebHost::register_font`] 注入字体后再渲染文本。

mod error;
mod host;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use error::WebHostError;
pub use host::WebHost;
