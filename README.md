# Apex

原生优先、零 WebView 的跨平台 Rust 桌面 UI 框架（Rust Edition 2024 · `rustc 1.96.1` · Apache-2.0），支持 **Windows（DX12 / DirectWrite / UIA）**、**macOS（Metal / AppKit / AX）** 与 **Linux（Vulkan / Wayland & X11 / AT-SPI）**，并提供确定性软件光栅回退与 WebAssembly 宿主支持。

工作区由 **8 个高内聚 crate**（`crates/*`）、**3 个独立示例应用**（`apps/*`）及根工作台（`apex-workbench`）组成。

---

## 快速上手

```sh
# 1. 运行内置综合工作台（支持 GPU / 软件渲染与实时帧率遥测）
cargo run --release -p apex-workbench

# 2. 无头烟测（桌面与无显示环境均可直接运行）
cargo run -p apex-workbench -- --headless
cargo run -p apex --example hello -- --headless

# 3. 运行三个独立示例应用（Markdown Studio / Ops Console / Data Workbench）
cargo run -p apex-app-markdown-studio --bin markdown-studio -- --headless
cargo run -p apex-app-ops-console --bin ops-console -- --headless
cargo run -p apex-app-data-workbench --bin data-workbench -- --headless

# 4. 使用 CLI 初始化新应用、打包与跑性能基准
cargo run -p apex --bin apex -- init my-app --apex-path .
cargo run -p apex --bin apex -- package --target windows --name MyApp --version 0.1.0 --bin target/release/my-app.exe --out dist
cargo run -p apex --bin apex -- bench --stress 256 --json
```

---

## 核心架构分层

| 层级 | Crate | 职责 |
| --- | --- | --- |
| 引擎层 | `apex` | 聚合全部引擎模块并统一重导出底层 crate：`reactive`（信号图）· `layout`（Flexbox/Grid）· `text`（Parley 复杂文本整形）· `r#virtual`（十万行虚拟化）· `assets`（图像解码）· `components`（主题令牌/样式引擎/全量控件库）· `runtime`（帧编排/焦点/DnD）· `app`（路由/状态/i18n/持久化）· `editor`（Rope 编辑器/LSP）· `terminal`（VT/PTY）· `audio` · `js`（QuickJS 沙箱）· `web`（Wasm 宿主）· `inspector`（调试器）· `cli`（脚手架/打包/基准 CLI，二进制 `apex`） |
| 基础层 | `apex-base` | 位于依赖图最底层：`core`（几何/色彩/定点数）· `log`（结构化日志）· `scene`（保留式场景图）· `markdown`（流式 Markdown/数学）· `canvas`（矢量画布/图表），用于打破渲染/桌面层与引擎层之间的循环依赖 |
| 渲染层 | `apex-render` | `render`（wgpu：DX12/Metal/Vulkan、合成器、批处理、着色器、驻留缓存）与 `software`（确定性 CPU 软件光栅、帧缓冲、损伤区域、材质合成） |
| 桌面平台层 | `apex-desktop` | `platform`（winit 窗口/事件/剪贴板/无障碍/对话框/系统外壳）· `windows`（Win32 原生桥）· `macos`（AppKit 原生桥） |
| 图标 | `apex-icons` | `no_std` 的 360+ Lucide 图标几何、元数据与图标字体解析 |
| 通知 | `apex-notify` | 通知/Toast 占位模块：`NotifyLevel`、`Notification` 与有界 `NotifyCenter` |
| 测试 | `apex-test` | 无头测试支持、黄金图比对与成熟度门禁 |
| 编译期宏 | `apex-macros` | proc-macro crate：`view!` / `style!` / `component` / `Props` / Bean / 校验 / 业务模板 |

依赖方向（无环）：`apex-base` ← `apex-render` ← `apex-desktop` ← `apex` ← `apex-test`；`apex-macros`、`apex-icons` 与 `apex-notify` 为叶子依赖。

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
