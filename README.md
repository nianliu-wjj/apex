# apex 原生 GPU 渲染 UI 框架

简体中文 | [English](README.en.md)

**当前完整功能与性能验收未通过，连续全面复检为 0/3。** 十个框架与全部组件生态的范围、已实现子项、失败原始记录和剩余缺口见 [全量对标验收](evidence/parity/README.md)。当前开发继续支持 Windows、macOS 和 Linux；本轮新增实现仅在 Windows 实测，其他系统后续逐项测试。当前显示器为 165 Hz，180 Hz 物理显示验收仍未通过。

已补充 MirUI Q48.16 `Fixed64`，完成 Windows debug/release 边界测试及私有字段编译失败文档测试；原始候选、独立审查和实际执行记录见 [阶段证据](evidence/parity/mirui/fixed64-windows/README.md)。这项实现不代表完整 MirUI 验收通过。

**Apex = 保留式场景图 + 细粒度响应式 + Vue 风格声明式作者层 + 自研 SDF 合成器（wgpu）+ 确定性软件后备 + Windows / Linux / macOS 原生桌面集成。**

Apex 不是 WebView 套壳，也不是每帧重建整棵树的立即模式 UI，而是面向桌面生产应用（代码/Markdown 编辑器、系统监控浮层、终端工作台与企业级管理台）构建的高确定性 Rust UI 工程体系。全工作区包含 **28 个高内聚 crate**（另含根目录 `apex-workbench` 共 29 个包），除独立平台桥白名单 crate（`apex-macos`）外全部严格执行 `#![forbid(unsafe_code)]`、`missing_docs = "deny"` 及零 `unwrap`/`expect`/`panic` 规范。

---

## 核心特性

- **按需驱动、空闲零帧与 120–180 Hz 高刷运行时**：基于 `winit` 事件驱动与保留场景图，空闲期间 0 帧、0 GPU 提交；提供固定截止时间无漂移 `FramePacer`、`RedrawGate`、`LayoutCache`、`RenderSurface`、`run_multi_dynamic` 动态多窗口控制、`AutoNoVsync` 无垂直同步模式，以及覆盖 120 / 144 / 165 / 180 Hz 四档预算的 `RefreshTier`/`BenchGate` 性能门禁。
- **双渲染后端像素一致与完整 GPU 矢量抗锯齿管线**：`apex-render`（`wgpu` Metal / D3D12 / Vulkan 实例化 SDF 着色器 + 统一 GPU 矢量填充与描边（Miter/Bevel/Round）解析抗锯齿 `path.wgsl` 管线 + 64 MiB LRU `ResidencyCache` 围栏延迟回收 + `GpuRecoveryMachine` 设备丢失恢复 + `TIMESTAMP_QUERY` 逐 Pass 计时 + 透明 `Premultiplied` 合成）与 `apex-software`（确定性不透明/预乘透明 CPU 光栅器 + 16×16 脏瓦片 `DamageTracker`）共享统一场景，150% DPI 误差 ≤ `±3/255`。
- **完整 CSS 引擎、时间预算响应式与声明式作者层**：`apex_components::css` 实现选择器/组合子/属性/伪类匹配、W3C 特异性层叠与 `!important`、继承与 `--var`/`var()`、`@media` 响应式/主题/减少动态查询与 `@keyframes` 关键帧动画；`Signal`/`Computed`/`Effect`/`Owner` 支持时间预算跨帧续跑；搭配 `view!`/`style!`/`#[component]`、`ErrorBoundary`、RTL 继承、`StyleTransition`/`FlipAnimator`/`PresenceList` 与纯安全态 ABI 版本化状态保活热替换 `HotSwapCoordinator`。
- **大规模虚拟化、组件拖拽与 40+ 控件体系**：树状数组尺寸表 + `KeyedAnchor` + 虚拟表格排序/过滤/列宽拖拽 + 虚拟树原地重排保展开；完整 `dnd-kit` 风格拖拽与乐观排序引擎（`apex_runtime::dnd`：传感器/激活约束/4 种碰撞算法/修改器/拖拽预览/`SortPreview` 零重排）；交互原语（`PressableState`、`RovingFocus`、`FocusRingSpec`、WCAG 2.1 对比度校验）与 `ToastState`/`toast_host` 等 40+ Base+Recipe 控件。
- **四大专业内核与彩色亚像素文本/动图**：百万行 COW Rope 编辑器（`apex-editor`：查找替换/CRLF/Rust 高亮/LSP 钩子）、增量行映射 Markdown（`apex-markdown`：活动语法装饰/资源路径 `canonicalize` 白名单/KaTeX/消毒）、12B Cell 终端（`apex-terminal`：稳定行 ID/OSC8/OSC52/图片锚点/正则查找/有界 `TerminalPump`/`PipeSession`）、矢量与图表画布（`apex-canvas`）；`apex-text` 支持 COLR/CBDT 彩色字形与 4 相位水平亚像素光栅；`apex-assets` 支持动图 GIF/WebP 与异步解码。
- **原生桌面集成与明确分级的平台范围**：桌面三端（Windows / macOS / Linux）为 Tier 1 核心支持，见 [`guides/SCOPE.md`](guides/SCOPE.md)；`apex-platform` 提供跨平台能力探测、`NativeServices`、`NativeShell` 与 `HeadlessServices`；`apex-text` 当前采用纯 Rust Parley + Fontique + Swash 单引擎实现并预留可插拔 `TextBackend` 接口（Windows DirectWrite / macOS CoreText / Linux Pango 原生 FFI 尚未接入）；`apex-macos` 提供刘海几何、弹簧状态机、渐进模糊与材质降级模型；Web (`apex-web`) 标为 Tier 2 实验性，iOS / Android 标为 Tier 3 Roadmap 预留。
- **生产级应用壳、全仓零 `pub` 字段治理与工程化工具链**：`apex-app` 提供 ChaCha20-Poly1305 加密 `SettingsStore`（随机 nonce + 严格 schema 迁移）、严格 key 校验 + RTL `U+200F` `I18n`、64 MiB 上限二进制 IPC 帧协议、`SavedLayout` 裁剪与 `DocumentHost`/`RecoveryStore` 崩溃恢复、`SingleInstanceGate` 单实例交接门与 `StartupFlags`；全工作区 **28 个 crate** 均已通过 `workspace_no_pub_fields` 硬零架构门禁，对外结构体仅暴露 getter/setter/Builder；配合 `apex-inspector` 与 `apex-cli`（`init`、`package`、`sign`、`verify`、`notarize`、`update`、`golden`、`bench`、`checklist-verify`）。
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

## Workspace Crate 总览（28 个模块）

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
| 核心引擎 | `apex-assets` | 安全受限的 PNG / JPEG / WebP / GIF / ICO 解码与 LRU 缓存（≤32MiB / ≤4096px） | [README](crates/apex-assets/README.md) |
| 核心引擎 | `apex-audio` | WAV 解析、混音、重采样与可注入音频输出设备抽象 | `crates/apex-audio` |
| 核心引擎 | `apex-icons` | 矢量 SVG 图标集与字体图标目录 | `crates/apex-icons` |
| 核心引擎 | `apex-virtual` | 树状数组动态行高索引、`KeyedAnchor` 重排保锚与固定列 `ColumnLayout` | [README](crates/apex-virtual/README.md) |
| 渲染/平台 | `apex-render` | `wgpu` 实例化 SDF 合成器、区间增量上传、2 帧在途背压与设备丢失恢复 | [README](crates/apex-render/README.md) |
| 渲染/平台 | `apex-software` | 确定性 CPU 帧缓冲与 SDF/位图光栅器（无头测试与软件降级） | [README](crates/apex-software/README.md) |
| 渲染/平台 | `apex-platform` | 桌面窗口/事件循环、剪贴板、AccessKit 桥及透明/置顶/穿透表面契约 | [README](crates/apex-platform/README.md) |
| 渲染/平台 | `apex-macos` | macOS 刘海几何、单拓扑贝塞尔壳体、弹簧控制器、渐进模糊与材质降级（平台桥白名单） | [README](crates/apex-macos/README.md) |
| 渲染/平台 | `apex-windows` | Windows 专属桌面集成与安全存储辅助模块 | `crates/apex-windows` |
| 实验/扩展 | `apex-js` | QuickJS 有预算沙箱脚本运行时（`apex-app` 可选 `js-runtime`） | `crates/apex-js` |
| 实验/扩展 | `apex-web` | 实验性 Web 宿主软件光栅 RGBA8 导出层（`apex-app` 可选 `web-host`） | `crates/apex-web` |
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

桌面工作台和窗口示例默认使用软件渲染，不初始化 GPU 设备；需要硬件加速时传入 `--gpu`。

```sh
# 1. 基础窗口与空闲零帧检查（支持 --gpu / --software / --headless / --idle-check）
cargo run -p apex-runtime --example hello -- --headless
cargo run -p apex-runtime --example static_cards -- --check-gpu

# 2. 40+ 控件目录展示
cargo run -p apex-runtime --example catalog -- --headless

# 3. 10 万行虚拟表格与 10 亿逻辑单元格二维虚拟网格
cargo run -p apex-runtime --example virtual_table
cargo run -p apex-runtime --example virtual_grid

# 4. 真实应用与冒烟示例（LiveMD / token-monitor / PLATFORM_SMOKE 全覆盖）
cargo run -p apex-app --example markdown_studio -- --headless
cargo run -p apex-app --example ops_console -- --headless
cargo run -p apex-app --example markdown_viewer -- --headless
cargo run -p apex-app --example notes -- --headless
cargo run -p apex-app --example settings_panel -- --headless

# 5. CLI 工程工具链与实时性能预算门禁
cargo run -p apex-cli -- --help
cargo run -p apex-cli -- bench --json
```

---

## 三平台实测验收结果

下表严格区分**2026-12-17 本轮 Windows 实测结果（28 crates + 3 独立 apps + 根工作台）**与**尚未在本机重跑的 macOS / Linux 历史记录**；完整十框架对标与剩余未满足项均以 [全量对标验收](evidence/parity/README.md) 及 [`guides/MATURITY_CHECKLIST.yaml`](guides/MATURITY_CHECKLIST.yaml) 为准（总门禁仍为 **0/3**）。

| 平台 | 实测环境与范围 | `fmt` & `clippy -D warnings` | 全量测试与专项门禁 | 性能 / 体积 / 无头验收 |
| --- | --- | --- | --- | --- |
| **Windows（2026-12-17 实测）** | Windows 11 x86_64 · `rustc 1.96.1` · DX12 | 28 crates + 3 apps + 根工作台 默认 & `--all-features` 0 告警通过 | 全工作区测试通过、零 `pub` 字段硬零、DX12 GPU 5/5、ConPTY 1/1、隐藏窗口 1/1、6 语种 `.ftl`、78 组件矩阵覆盖、3 独立应用无头通过 | `apex bench` `passed=true`（p50 `0.299ms` / p99 `2.010ms` / 100k scroll `0.878ms`）；`hello.exe` `0.792 MiB`、`apex-workbench.exe` `7.114 MiB`（≤7.83 MB）；45s 稳态 `20.28 MiB`（+0.019%）；端到端冷启动 `134–212ms`（待优化至 ≤95ms） |
| **macOS（2026-12-19 实测）** | macOS 26.7.3 x86_64 · `rustc 1.96.1` · VMware（无物理 Metal 适配器） | 28 crates + 3 apps + 根工作台 默认 & `--all-features` + `rustdoc -D warnings` 0 告警通过 | 全工作区 32 包 1,644 项测试 + 28 项 doctest 全通过、AppKit `screens_probe` 实测、Unix `openpty` 1/1、`.app` 打包 + `plutil -lint` + `codesign --verify --deep --strict` 通过、17 张 macOS 黄金图已入库 | `apex bench` `passed=true`（p50 `0.351ms` / p99 `0.657ms` / `hello` `0.752 MiB`）；9 个无头应用/示例全部通过；物理 Metal GPU 离屏测试待真机 Mac 验收 |
| **Linux（待在 Linux 复跑）** | X11/Wayland · `rustc 1.96.1` · Vulkan | 待在 Linux 图形会话执行 `cargo clippy --workspace --all-targets --all-features -- -D warnings` | 历史仅 VMware 43 项运行时；待 Linux 生成黄金基线并跑 Vulkan GPU 与 `cargo-fuzz` | 待 Linux 真机回填 `evidence/perf/` |

---

## 编码与安全规范

- 严格遵守工作区 [`Cargo.toml`](Cargo.toml) Lint 与 [`SECURITY.md`](SECURITY.md) 安全策略：
  - 核心与上层 27 个 crate 全部 `#![forbid(unsafe_code)]`；独立平台桥 crate `apex-macos` 限制为 `unsafe_code = "deny"`。
  - 全局禁用 `unwrap_used`、`expect_used`、`panic`、`todo`、`print_stdout`、`print_stderr`，全量强制 `missing_docs = "deny"`。
  - 所有库 crate 的 `lib.rs` 仅作门面声明与重导出，无实现项；`apex-cli` 采用 `bin + lib` 混合形态且 `main.rs` ≤ 50 行。
  - 敏感配置使用 ChaCha20-Poly1305（`save_encrypted` / `load_encrypted`，随机 nonce，密钥由外部注入不落盘）；外部 SVG/HTML/URL 与本地资源路径经 `apex-markdown` 消毒和 `canonicalize` 白名单校验；日志敏感文本经 `apex_log::redact()` 脱敏；供应链由 [`deny.toml`](deny.toml)、`.cargo/audit.toml` 与 [`.github/workflows/ci.yml`](.github/workflows/ci.yml) 守卫。

---

## 文档索引

- [`guides/SCOPE.md`](guides/SCOPE.md)：平台分级支持矩阵、文本/平台服务诚实声明与 N/A 重裁决
- [`guides/GETTING_STARTED.md`](guides/GETTING_STARTED.md)：环境准备、`apex init` 脚手架、打包、黄金图与基准门禁
- [`guides/COOKBOOK.md`](guides/COOKBOOK.md)：运行时 CSS、多语言、局部状态与加密配置实战配方
- [`guides/CSS_SUPPORT.md`](guides/CSS_SUPPORT.md)：CSS 选择器、原子类、级联优先级与属性支持矩阵
- [`guides/COMPONENT_MATRIX.md`](guides/COMPONENT_MATRIX.md) & [`guides/COMPONENT_STORYBOOK.md`](guides/COMPONENT_STORYBOOK.md)：78 条 canonical 组件八维验收矩阵与可运行故事书索引
- [`guides/PERFORMANCE_BUDGET.md`](guides/PERFORMANCE_BUDGET.md) & [`guides/PLATFORM_PARITY.md`](guides/PLATFORM_PARITY.md)：三平台性能预算实测对照与桌面能力对齐表
- [`guides/A11Y_ACCEPTANCE.md`](guides/A11Y_ACCEPTANCE.md)：WCAG 2.1 AA 自动化门禁与三平台读屏走查规范
- [`guides/API_POLICY.md`](guides/API_POLICY.md) & [`guides/MIGRATION.md`](guides/MIGRATION.md)：SemVer/弃用/SBOM 发布策略与版本迁移指南
- [`guides/PLATFORM_PARITY.md`](guides/PLATFORM_PARITY.md)：Windows / macOS / Linux 三端能力对齐矩阵
- [`guides/PERFORMANCE_BUDGET.md`](guides/PERFORMANCE_BUDGET.md)：帧率、内存、体积与长稳性能预算
- [`guides/THREAT_MODEL.md`](guides/THREAT_MODEL.md)：不可信输入边界与 STRIDE 安全威胁模型
- [`guides/A11Y_ACCEPTANCE.md`](guides/A11Y_ACCEPTANCE.md)：AccessKit 与三平台读屏无障碍验收清单
- [`guides/COMPONENT_MATRIX.md`](guides/COMPONENT_MATRIX.md)：核心组件交互、焦点、主题与像素验收矩阵
- [`guides/MATURITY_CHECKLIST.yaml`](guides/MATURITY_CHECKLIST.yaml)：机器可校验成熟度证据清单（`apex checklist-verify`）
- [`TESTING.md`](TESTING.md) · [`SECURITY.md`](SECURITY.md) · [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`CHANGELOG.md`](CHANGELOG.md)
- [`crates/apex-runtime/README.md`](crates/apex-runtime/README.md) · [`evidence/m0-m7-verification-2026-12-16.md`](evidence/m0-m7-verification-2026-12-16.md)
