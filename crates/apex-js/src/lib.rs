//! QuickJS 引擎桥白名单 crate。
//!
//! NSH 的应用层是 JavaScript：`nsh-js` 用 QuickJS（经 `rquickjs` 绑定）运行应用代码，
//! 由 `nsh-core` 的预算系统限制资源消耗。Rust 侧重 UI 与渲染，JS 侧写应用逻辑。
//!
//! 本 crate 承接这条通道：
//!
//! - [`JsRuntime`]：一个 QuickJS 运行时 + 上下文，受 [`JsLimits`] 约束；
//! - [`JsLimits`]：七项资源预算（堆、栈、加载时间、调用时间、op 数、画布操作、节点数）；
//! - [`SandboxLevel`]：开发/硬化两级，硬化时移除 `eval` 与函数构造器并冻结原型；
//! - [`JsValue`]：Rust ↔ JS 的边界值类型，避免把 `rquickjs` 类型泄漏到上层；
//! - [`ModuleGraph`]：模块解析与热更新状态机。
//!
//! 上层（`apex-app`）只依赖本 crate 的公开类型，因此 `forbid(unsafe_code)` 的约束仍然成立。

pub mod module_graph;
mod runtime;

pub use module_graph::{HotUpdate, ModuleGraph, ModuleId, ModuleState, normalize_module};
pub use runtime::{JsError, JsLimits, JsRuntime, JsValue, SandboxLevel};
