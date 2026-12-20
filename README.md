# Apex

原生优先、零 WebView 的跨平台 Rust 桌面 UI 框架（Rust Edition 2024 · `rustc 1.96.1` · Apache-2.0），支持 **Windows（DX12 / DirectWrite / UIA）**、**macOS（Metal / AppKit / AX）** 与 **Linux（Vulkan / Wayland & X11 / AT-SPI）**，并提供确定性软件光栅回退与 WebAssembly 宿主支持。

工作区由根框架包 `apex-ui`（库名 `apex`，全部框架源码位于 `src/`）、独立过程宏 `macros/`、共享测试库 `testing/`、综合工作台示例 `examples/workbench/` 与三个独立示例应用 `apps/*` 组成；`crates/` 目录已移除。

---

## 快速上手

```sh
# 1. 运行内置综合工作台（支持 GPU / 软件渲染与实时帧率遥测）
cargo run --release -p apex-workbench

# 2. 无头烟测（桌面与无显示环境均可直接运行）
cargo run -p apex-workbench -- --headless
cargo run -p apex-ui --example hello -- --headless

# 3. 运行三个独立示例应用（Markdown Studio / Ops Console / Data Workbench）
cargo run -p apex-app-markdown-studio --bin markdown-studio -- --headless
cargo run -p apex-app-ops-console --bin ops-console -- --headless
cargo run -p apex-app-data-workbench --bin data-workbench -- --headless

# 4. 使用 CLI 初始化新应用、打包与跑性能基准
cargo run -p apex-ui --bin apex -- init my-app --apex-path .
cargo run -p apex-ui --bin apex -- package --target windows --name MyApp --version 0.1.0 --bin target/release/my-app.exe --out dist
cargo run -p apex-ui --bin apex -- bench --stress 256 --json
```

---

## 核心架构分层

所有框架模块已合并到根 crate `apex-ui`（库名 `apex`），调用方只需依赖一个 crate：

| 模块 | 职责 |
| --- | --- |
| `reactive` / `layout` / `text` / `r#virtual` | 信号图、Flexbox/Grid、Parley 复杂文本整形、十万行虚拟化 |
| `assets` / `components` / `runtime` | 图像解码、主题令牌/样式引擎/全量控件库、帧编排/焦点/DnD |
| `app` / `editor` / `terminal` / `audio` | 路由/状态/i18n/持久化、Rope 编辑器/LSP、VT/PTY、音频 |
| `js` / `web` / `inspector` / `cli` | QuickJS 沙箱、Wasm 宿主、调试器、脚手架/打包/基准 CLI（二进制 `apex`） |
| `base` | 基础层：`core`（几何/色彩/定点数）、`log`（结构化日志）、`scene`（保留式场景图）、`markdown`（流式 Markdown/数学）、`canvas`（矢量画布/图表） |
| `render_backend` | `render`（wgpu：DX12/Metal/Vulkan、合成器、批处理、着色器、驻留缓存）与 `software`（确定性 CPU 软件光栅） |
| `platform_backend` | `platform`（winit 窗口/事件/剪贴板/无障碍/对话框/系统外壳）、`windows`（Win32 原生桥）、`macos`（AppKit 原生桥） |
| `icons` / `notify` | 360+ Lucide 图标几何与字体解析；通知/Toast 数据结构与有界通知中心 |

兼容旧拆包路径：`apex::apex_base`、`apex::apex_render`、`apex::apex_desktop`、`apex::apex_icons`、`apex::apex_notify` 均重导出到同一套模块；源码中的 `use apex::…` 保持不变。

辅助包仍保持独立，因为过程宏必须单独成 crate、测试库会造成发布依赖环：

| 目录 | 发布名 | 说明 |
| --- | --- | --- |
| `macros/` | `apex-ui-macros` | proc-macro：`view!` / `style!` / `component` / `Props` / Bean / 校验 / 业务模板 |
| `testing/` | `apex-ui-test`（不发布） | 无头测试支持、黄金图比对与成熟度门禁 |
| `examples/workbench/` | `apex-workbench`（不发布） | 原根 `src/` 工作台代码，现已作为示例项目 |
| `apps/*` | `apex-app-*`（不发布） | 三个独立示例应用 |

### 平台与 features

工作区依赖支持直接继承与按 feature 配置平台：

```toml
[dependencies]
apex = { workspace = true, features = ["logging"] }
# 需要显式平台开关时追加，例如：
# apex = { workspace = true, features = ["logging", "windows"] }
```

可用 feature：`logging`、`gpu`、`gpu-sdf`、`native-webview`、`native-dialogs`、`native-shell`、`i18n-fluent`、`js-runtime`、`web-host`、`ui-host`，以及目标平台开关 `windows` / `macos` / `linux`。平台开关同时反映在 `apex::platform_features::{WINDOWS, MACOS, LINUX}` 常量中。

---

## 开发与验证

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
```

## 发布到 crates.io

所有包已补齐 `name / version / edition / description / license / repository / homepage / documentation / readme / keywords / categories` 元数据，并在 `[workspace.package]` 中统一继承通用字段；`readme.workspace = true` 会把仓库根 `README.md` 收录进每个发布包。`crates.io` 上 `apex` 与 `apex-macros` 已被占用，因此采用空闲的 `apex-ui*` 包名，同时保留本地依赖键 `apex` / `apex-macros`。外部项目若想沿用 `use apex::…`，在依赖中写：

```toml
[dependencies]
apex = { package = "apex-ui", version = "0.1.0" }
```

重构后仅有两个可发布包：`apex-ui-macros`（过程宏必须独立）与 `apex-ui`（框架本体，含合并后的基础/渲染/桌面/图标/通知模块）。测试库、工作台与示例应用均设 `publish = false`。`0.1.0` 已发布过；本次目录重构暂不重新发布。

发布包通过 `[workspace.package].exclude` 统一排除 `.github/`、`.idea/`、`.vscode/`、`.ccgui/`、`.workbuddy-ai/`、`.audit_tmp/`、`logs/`、`*.log`、`build/`、`target/`、`docs/`（与 `.gitignore` 对齐）。`.github/workflows/publish.yml` 在推送 `v*` 标签时按依赖顺序自动发布；也可在 Actions 页面手动触发并勾选「仅验证打包」。发布前需在仓库 Secrets 中配置 `CARGO_REGISTRY_TOKEN`。

```sh
# 1. 本地校验（可发布包均可打包、元数据完整）
for p in apex-ui-macros apex-ui; do
  cargo package --list --allow-dirty -p "$p" >/dev/null || exit 1
done

# 2. 按依赖顺序发布（先宏，后框架）
cargo publish -p apex-ui-macros
cargo publish -p apex-ui
```

文档使用 rustdoc 编写：公共 API 受 `missing_docs = "deny"` 约束，模块与示例入口均有 `//!` 说明，`cargo doc --workspace --all-features --no-deps` 可零警告生成。

许可证：[`LICENSE`](LICENSE)（Apache-2.0）。
