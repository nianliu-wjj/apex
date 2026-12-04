# Changelog

所有对 Apex 工作区公开 API、渲染内核、组件库与工具链的重要变更均记录于此，遵循 [Semantic Versioning](https://semver.org/) 规范。

## [Unreleased]

### Added
- **日志与依赖治理**：彻底移除第三方 `tracing`/`tracing-subscriber` 依赖，全工作区统一接入零依赖 `apex-log`，收敛全部外部依赖至根 `[workspace.dependencies]`。
- **响应式时间预算续跑**：`apex-reactive` 新增 `flush_with_budget` / `flush_until` / `has_pending`；`ViewHost` 接入 4ms 每帧续跑调度（`sync_budgeted`）。
- **动画图像与纹理驻留**：`apex-assets` 新增多帧 GIF/WebP 解码（`AnimatedBitmap`）与离 UI 线程有界异步解码器（`AsyncImageDecoder`）；`apex-render` 新增字节预算 LRU 纹理驻留管理（`ResidencyCache`）与帧围栏延迟释放。
- **文本彩色字形与亚像素**：`apex-text` 新增独立 `Rgba8Srgb` 彩色字形（COLR/CBDT）图集页、4 相位水平亚像素光栅化与 `family_names()` 字体族查询。
- **组件与动画增强**：新增 `ErrorBoundary`（`catch_unwind` + `UiError` 隔离）、RTL 方向继承传播、`ThemeMetrics` & `SystemPreferences`、`StyleTransition`、`FlipAnimator`、`PresenceList` 以及普通 `Scroll` 可视滚动条与键盘导航。
- **输入、键位与无障碍增强**：新增多按键（右键/中键）、`ClickTracker` 双击/三击与多点触控归一化；`Keymap` 支持自定义上下文谓词与配置读写；AccessKit 接入真实字形位置/宽度与 `TextSelection` 投影。
- **终端与虚拟化增强**：`apex-terminal` 修复滚屏扩展表移位，新增稳定 `BufferLineId`、OSC 8/52、图片锚点、全历史检索、`TerminalPump` 与 `PipeSession`；`apex-components` 新增 `ColumnResizeState`、`TableQuery` 纯函数过滤/排序/分页管线以及 `VirtualTree::replace_entries` 按键保态重排。
- **编辑器与 Markdown 增强**：`apex-editor` 新增查找替换、CRLF 行尾保留、Rust 语法高亮与 LSP 诊断/悬停接口；`apex-markdown` 新增 `IncrementalDocument` 行号映射/脏块增量重解析/活动语法装饰与本地资源路径 `canonicalize` 白名单防穿越。
- **诊断与测试增强**：`apex-inspector` 新增 240 帧环形 `FrameProfiler`、Chrome Tracing JSON 导出、`EventRecorder`、字节预算裁剪与 `DiagnosticBundle`；`apex-test` 新增 `FuzzDriver`、`LeakGuard` 与 `BenchGate`。
- **CLI 与工程门禁**：`apex-cli` 补齐 `check`/`build`/`dev`/`verify`/`update`/`docs` 与真实无头基准采集，原子写入快照，支持 macOS `LSUIElement`；新增 `deny.toml`、`.cargo/audit.toml` 与 `.github/workflows/ci.yml`。

## [0.1.0] - 2026-12-04

### Added
- 完成 M0–M7 全工作区 23 个 crate 初始实现、中英双语 README 与三平台实测台账。
