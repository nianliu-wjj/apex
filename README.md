# Apex

原生优先、零 WebView 的跨平台 Rust 桌面 UI 框架（Rust Edition 2024 · `rustc 1.96.1` · Apache-2.0），支持 **Windows（DX12 / DirectWrite / UIA）**、**macOS（Metal / AppKit / AX）** 与 **Linux（Vulkan / Wayland & X11 / AT-SPI）**，并提供确定性软件光栅回退与 WebAssembly 宿主支持。

工作区由 **28 个高内聚 crate**（`crates/*`）、**3 个独立示例应用**（`apps/*`）及根工作台（`apex-workbench`）组成。

---

## 快速上手

```sh
# 1. 运行内置综合工作台（支持 GPU / 软件渲染与实时帧率遥测）
cargo run --release -p apex-workbench

# 2. 无头烟测（桌面与无显示环境均可直接运行）
cargo run -p apex-workbench -- --headless
cargo run -p apex-runtime --example hello -- --headless

# 3. 运行三个独立示例应用（Markdown Studio / Ops Console / Data Workbench）
cargo run -p apex-app-markdown-studio --bin markdown-studio -- --headless
cargo run -p apex-app-ops-console --bin ops-console -- --headless
cargo run -p apex-app-data-workbench --bin data-workbench -- --headless

# 4. 使用 CLI 初始化新应用、打包与跑性能基准
cargo run -p apex-cli -- init my-app --apex-path .
cargo run -p apex-cli -- package --target windows --name MyApp --version 0.1.0 --bin target/release/my-app.exe --out dist
cargo run -p apex-cli -- bench --stress 256 --json
```

---

## 核心架构分层

| 层级 | Crate | 职责 |
| --- | --- | --- |
| 基础内核 | `apex-core` · `apex-log` · `apex-macros` · `apex-reactive` | 几何/色彩/定点数、结构化日志、零样板宏、细粒度信号图 |
| 布局文本与场景 | `apex-layout` · `apex-text` · `apex-scene` · `apex-virtual` · `apex-assets` | Flexbox/Grid、Parley 复杂文本整形、保留式场景与脏区、十万行虚拟化、图像解码 |
| 渲染与平台 | `apex-render` · `apex-software` · `apex-platform` · `apex-windows` · `apex-macos` | wgpu（DX12/Metal/Vulkan）、CPU 软件光栅、跨平台窗口/事件/剪贴板/服务/权限 |
| 组件与运行时 | `apex-components` · `apex-icons` · `apex-runtime` · `apex-app` | 主题令牌/样式引擎/全量控件库、360+ Lucide 图标、帧编排/焦点/DnD、路由/状态/i18n/持久化 |
| 专业内核与工具 | `apex-editor` · `apex-markdown` · `apex-terminal` · `apex-canvas` · `apex-audio` · `apex-js` · `apex-web` · `apex-inspector` · `apex-test` · `apex-cli` | Rope 编辑器/LSP、流式 Markdown/数学、VT/PTY 终端、矢量画布/图表、音频、QuickJS 沙箱、Wasm 宿主、调试器、无头测试与打包 CLI |

---

## 开发与验证

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
```

许可证：[`LICENSE`](LICENSE)（Apache-2.0）。
