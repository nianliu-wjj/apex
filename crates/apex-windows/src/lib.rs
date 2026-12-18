//! Windows 平台桥白名单 crate，与 `apex-macos` 对等。
//!
//! 工作区对其余 crate 强制 `forbid(unsafe_code)`；需要直接调用 Win32 API 的能力集中在这里，
//! 并以逐处 `#[allow(unsafe_code)]` 加安全注释的方式实现。当前提供原生秘密存储（DPAPI）。

#![deny(unsafe_code)]

pub mod backdrop;
pub mod secret;

pub use backdrop::{
    BackdropCapability, BackdropMaterial, BackdropOutcome, NativeWindowHandle, apply_backdrop,
    detect_capability, play_system_beep,
};
pub use secret::{SecretError, SecretScope, SecretStore};
