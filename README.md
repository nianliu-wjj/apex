# apex 原生 GPU 渲染 UI 框架

简体中文 | [English](README.en.md)

**Apex = 保留式场景图 + 细粒度响应式 + Vue 风格声明式作者层 + 自研 SDF 合成器（wgpu）+ 确定性软件后备 + Windows / Linux / macOS 原生桌面集成。**

Apex 不是 WebView 套壳，也不是每帧重建整棵树的立即模式 UI，而是面向桌面生产应用（代码/Markdown 编辑器、系统监控浮层、终端工作台与企业级管理台）构建的高确定性 Rust UI 工程体系。全工作区包含 **23 个高内聚 crate**，除独立平台桥白名单 crate（`apex-macos`）外全部严格执行 `#![forbid(unsafe_code)]`、`missing_docs = "deny"` 及零 `unwrap`/`expect`/`panic` 规范。

---

## 核心特性

- **按需驱动与空闲零帧**：基于 `winit` 事件驱动与保留场景图，空闲期间 0 帧、0 GPU 提交、0 周期定时器。
- **双渲染后端像素一致**：`apex-render`（`wgpu` Metal / D3D12 / Vulkan 实例化 SDF 着色器 + 区间上传 + 在途帧背压）与 `apex-software`（确定性 CPU 光栅器）共享唯一 `apex-scene::PaintItem` 列表，150% DPI 下通道误差 ≤ `±3/255`。
- **细粒度响应式与声明式作者层**：`Signal` / `Computed` / `Effect` / `Owner` 优先级有界调度，搭配 `view!`、`style!`、`#[component]`、`Props`、`Slot`、`Emit` 与键控 reconciliation。
- **大规模虚拟化与 40+ Base+Recipe 控件库**：树状数组尺寸表 + 重排按键保锚，支持 10 万行动态列表/树/二维网格与 1024 列左侧固定列窗口化表格；内置 `ConfigProvider`（RTL/密度/tokens）、`OverlayRoot` 碰撞翻转浮层栈、`FormModel` 同步/并发异步校验（IME 暂停）与 40+ 控件。
- **四大专业内核**：百万行 COW Rope 编辑器（`apex-editor`）、流式等价 Markdown + KaTeX 盒模型 + SVG 消毒（`apex-markdown`）、12 字节 `Cell` + 环形 Scrollback 终端内核（`apex-terminal`）、矢量展平三角化与图表画布（`apex-canvas`）。
- **透明置顶表面与 macOS 刘海（Notch）引擎**：`WindowStyle::notch_panel()` 跨平台窗口扩展与 `apex-macos` 单拓扑三次贝塞尔轮廓、弹簧状态机、渐进模糊与 `LiquidGlass → Vibrancy → SolidFallback` 材质降级链。
- **全套工程化与生态底座**：`TaskScope`（Owner 自动取消与代际过滤）、热重载快照、`apex-test`（无头 Harness + 遮罩黄金图）、`apex-inspector`（掉帧/溢出/overdraw 定位）、`apex-cli`（脚手架/三平台打包/SHA-256 签名/增量补丁/预算门禁）、`apex-app`（守卫路由/Store/事件总线/命令面板/多窗口/i18n/事务插件 ACL/移动与 Web 宿主驱动）。
- **两个可独立复用的通用基础设施 crate**：
  - `apex-log`：**0 外部依赖**通用结构化日志与跨线程 Span/Trace 底座，支持自定义环境变量前缀（`from_env_with_prefix`），可改名迁入任意 Rust 项目。
  - `apex-macros`：提供通用 Bean 访问器、构造器、`Builder`、JSR 303 风格 `Validate`（含 5 种真实日历/闰年校验）与 `#[business_template]`，关闭默认 `ui` feature（`default-features = false`）即可脱离 UI 框架在任意项目中复用。

---

## 架构分层

```mermaid
flowchart TB
  APP["应用层: apex-app (Navigator / Store / AppBus / Commands / Workspace / I18n / PluginHost / HostDriver)"]
  TOOLS["工程化与测试: apex-cli | apex-inspector | apex-test"]
  SPECIAL["专业内核: apex-editor | apex-markdown | apex-terminal | apex-canvas"]
  COMP["组件与虚拟化: apex-components (40+ Base+Recipe / Overlay / Form / ConfigProvider) | apex-virtual"]
  RT["运行时编排: apex-runtime (ViewHost / HeadlessWindow / Animation / Keymap / AccessKit / TaskScope / Snapshot)"]
  FOUND["核心引擎层: apex-reactive | apex-layout | apex-text | apex-scene | apex-assets"]
  RENDER["渲染与平台: apex-render (wgpu) | apex-software (CPU) | apex-platform (winit/a11y/clipboard) | apex-macos (Notch 桥)"]
  BASE["通用底座: apex-core | apex-log (0 依赖) | apex-macros (通用 Bean/Validate + UI 模板)"]

  APP --> SPECIAL
  APP --> COMP
  TOOLS --> RT
  SPECIAL --> COMP
  COMP --> RT
  RT --> FOUND
  FOUND --> RENDER
  RENDER --> BASE
```

---

## Workspace Crate 总览（23 个模块）

每个 crate 均配有独立详尽的 `README.md`，说明模块职责、API 用法、实际效果与验证命令：

| 层次 | Crate | 职责概述 | 文档 |
| --- | --- | --- | --- |
| 通用底座 | `apex-core` | 几何（正面积 `Rect`）、sRGB/线性光颜色、代际 `NodeId` | [README](crates/apex-core/README.md) |
| 通用底座 | `apex-log` | **0 外部依赖**通用日志、Callsite 缓存、TLS Span、跨线程 `trace_id`、脱敏与有界异步 Sink | [README](crates/apex-log/README.md) |
| 通用底座 | `apex-macros` | 通用 Bean/Builder/Validate/`#[business_template]` 宏 + UI `view!`/`style!`/`#[component]` | [README](crates/apex-macros/README.md) |
| 核心引擎 | `apex-reactive` | 单线程细粒度响应图（`Signal`/`Computed`/`Effect`/`Owner`）与优先级有界刷新 | [README](crates/apex-reactive/README.md) |
| 核心引擎 | `apex-layout` | Taffy 保留式 Flex/Grid/Block 布局、自定义测量缓存、RTL 与像素取整 | [README](crates/apex-layout/README.md) |
| 核心引擎 | `apex-text` | Parley 复杂脚本整形 + Swash A8 字形图集与高命中 LRU 缓存 | [README](crates/apex-text/README.md) |
| 核心引擎 | `apex-scene` | 后端无关保留场景树、层序/裁剪、`Quad` SDF 图元与 `Bitmap`/`ImageQuad` | [README](crates/apex-scene/README.md) |
| 核心引擎 | `apex-assets` | 安全受限的 PNG / JPEG / WebP / GIF 静态解码（≤32MiB / ≤4096px） | [README](crates/apex-assets/README.md) |
| 核心引擎 | `apex-virtual` | 树状数组动态行高索引、`KeyedAnchor` 重排保锚与固定列 `ColumnLayout` | [README](crates/apex-virtual/README.md) |
| 渲染/平台 | `apex-render` | `wgpu` 实例化 SDF 合成器、区间增量上传、2 帧在途背压与设备丢失恢复 | [README](crates/apex-render/README.md) |
| 渲染/平台 | `apex-software` | 确定性 CPU 帧缓冲与 SDF/位图光栅器（无头测试与软件降级） | [README](crates/apex-software/README.md) |
| 渲染/平台 | `apex-platform` | 桌面窗口/事件循环、剪贴板、AccessKit 桥及透明/置顶/穿透表面契约 | [README](crates/apex-platform/README.md) |
| 渲染/平台 | `apex-macos` | macOS 刘海几何、单拓扑贝塞尔壳体、弹簧控制器、渐进模糊与材质降级（平台桥白名单） | [README](crates/apex-macos/README.md) |
| 组件/运行时 | `apex-components` | 保留元素树、输入路由/焦点陷阱、主题配置、浮层四件套、表单并发校验、虚拟化与 40+ 控件 | [README](crates/apex-components/README.md) |
| 组件/运行时 | `apex-runtime` | 桌面与无头帧编排、按需动画、快捷键序列、`TaskScope`、热重载快照与无障碍同步 | [README](crates/apex-runtime/README.md) |
| 专业内核 | `apex-editor` | 4KiB COW `Rope`（百万行验证）、`ChangeSet` 映射/组合/逆操作、装饰、多光标与 IME | [README](crates/apex-editor/README.md) |
| 专业内核 | `apex-markdown` | 增量==全量 `StreamParser`、KaTeX 数学盒模型、流程图 DAG 布局与 HTML/SVG/URL 消毒 | [README](crates/apex-markdown/README.md) |
| 专业内核 | `apex-terminal` | 12 字节 `Cell` + 稀疏旁表、环形 Scrollback、Alt Screen、VT/ANSI 解析与输入编码 | [README](crates/apex-terminal/README.md) |
| 专业内核 | `apex-canvas` | 贝塞尔自适应展平、Ear-Clipping 三角化、空间命中、事务撤销、图表与安全 SVG I/O | [README](crates/apex-canvas/README.md) |
| 工程与测试 | `apex-test` | 无头 `Harness`、`ManualClock`、`SceneQuery` 与容差/遮罩黄金图比对 | [README](crates/apex-test/README.md) |
| 工程与测试 | `apex-inspector` | 场景/绘制顺序快照、掉帧/布局溢出/16×16 瓦片 overdraw 定位与可嵌入面板 | [README](crates/apex-inspector/README.md) |
| 工程与测试 | `apex-cli` | `apex` CLI：`init`、三平台 `package`、SHA-256 `sign`、增量补丁 `update`、热重启与 `bench` 门禁 | [README](crates/apex-cli/README.md) |
| 应用与生态 | `apex-app` | `Navigator`、`Store`、`AppBus`、`CommandRegistry`、多窗口、`I18n`、事务插件与 `HostDriver` | [README](crates/apex-app/README.md) |

---

## 快速开始

### 环境要求

- Rust 工具链由根目录 [`rust-toolchain.toml`](rust-toolchain.toml) 锁定（Rust `1.96.1`，Edition `2024`）。

### 全工作区构建与检验

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
cargo doc --workspace --no-deps --all-features
```

### 运行示例与真实应用

```sh
# 1. 基础窗口与空闲零帧检查（支持 --gpu / --software / --headless / --idle-check）
cargo run -p apex-runtime --example hello -- --headless
cargo run -p apex-runtime --example static_cards -- --check-gpu

# 2. 40+ 控件目录展示
cargo run -p apex-runtime --example catalog -- --headless

# 3. 10 万行虚拟表格与 10 亿逻辑单元格二维虚拟网格
cargo run -p apex-runtime --example virtual_table
cargo run -p apex-runtime --example virtual_grid

# 4. 真实应用 #1：多文档 Markdown 编辑器工作台（LiveMD 级验证）
cargo run -p apex-app --example markdown_studio -- --headless

# 5. 真实应用 #2：系统监控与终端管理台（token-monitor + motty 级验证）
cargo run -p apex-app --example ops_console -- --headless

# 6. CLI 工程工具链与性能预算门禁
cargo run -p apex-cli -- --help
cargo run -p apex-cli -- bench
```

---

## 三平台实测验收结果

以下结果均为最新代码在三大目标平台上真实执行命令的实测记录（仍需真机硬件或外部签名凭据的项目在 [`crates/apex-runtime/README.md`](crates/apex-runtime/README.md) 中如实单列）：

| 平台 | 实测环境 | `fmt` & `clippy -D warnings` | 全量测试与文档测试 | 无头示例与 CLI 门禁 |
| --- | --- | --- | --- | --- |
| **Windows** | Windows 11 x86_64 · `rustc 1.96.1` · RTX 4060 DX12 | 23 crates 0 告警通过 | 全 23 crates 单元/集成/文档测试全绿 | `hello`/`catalog`/`markdown_studio`/`ops_console`/`apex bench` 全通；1080p GPU p50 `0.165ms` / p99 `0.692ms` |
| **Linux** | Ubuntu `7.0.0-44-generic` x86_64 VM (`192.168.37.129`) & Ubuntu 26.04 · `rustc 1.96.1` | 23 crates 0 告警通过 | 全 23 crates 单元/集成/文档测试全绿 | 全部无头示例（`hello` 首帧 `8.1µs`）与 `apex bench` 全通；AT-SPI 无障碍读写已验证 |
| **macOS** | macOS Darwin `25.6.0` x86_64 VM (`192.168.37.128`) · `rustc 1.96.1` | 23 crates 0 告警通过 | 全 23 crates（含真 `target_os = "macos"` `apex-macos`）测试与文档测试全绿 | 全部无头示例（`hello` 首帧 `18.6µs`）与 `apex bench` 全通 |

---

## 编码与安全规范

- 严格遵守 [`docs/Rust编码规范.md`](docs/Rust编码规范.md) 与根 [`Cargo.toml`](Cargo.toml) 工作区 Lint：
  - 核心与上层 22 个 crate 全部 `#![forbid(unsafe_code)]`；独立平台桥 crate `apex-macos` 按 §13 白名单为 `unsafe_code = "deny"`。
  - 全局禁用 `unwrap_used`、`expect_used`、`panic`、`todo`、`print_stdout`、`print_stderr`，全量强制 `missing_docs = "deny"`。
  - 所有库 crate 的 `lib.rs` 仅作门面声明与重导出，无实现项；`apex-cli` 采用 `bin + lib` 混合形态且 `main.rs` ≤ 50 行。
  - 外部 SVG / HTML 标签 / URL 均经 `apex-markdown` 消毒，日志敏感文本经 `apex_log::redact()` 脱敏。

---

## 文档索引

- [`docs/APEX.md`](docs/APEX.md)：Apex 全量需求分析、设计蓝图、系统设计、应用驱动缺口、40+ 参照系 REA、宏契约与 `apex-log` 规范
- [`docs/notch.md`](docs/notch.md)：Token Monitor 刘海表面逆向分析与 Apex 实现方案
- [`docs/logging-libs.md`](docs/logging-libs.md)：`log4rs` / `tracing` / `tklog` 源码逆向与微基准
- [`docs/Rust编码规范.md`](docs/Rust编码规范.md)：Rust 工程化、分层、所有权、异步、宏与交付 Checklist 规范
- [`crates/apex-runtime/README.md`](crates/apex-runtime/README.md)：M0–M7 详细验收台账与基准实测明细
