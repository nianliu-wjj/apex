# Changelog

所有对 Apex 工作区公开 API、渲染内核、组件库与工具链的重要变更均记录于此，遵循 [Semantic Versioning](https://semver.org/) 规范。

## [Unreleased]

### Added
- **V1–V6 零缺口全栈补齐（对照 `docs/GAP-ANALYSIS-V2.md`）**：
  - **V1 视觉底座**：`TokenSet` V3（5 级 `Elevation` 阴影、`MotionTokens` 贝塞尔曲线、`ControlMetrics`、`TypeRole` 9 级固定字号 12–68px）、`ShadowQuad` SDF 图元、`Compositor` 16 混合模式与离屏层池、`StyleEngine` 倒排索引与 `StyleReason` 缓存 + SCSS 编译器、`RichTextModel`/多行夹取/链接、`IconRegistry` 200+ 内置 SVG 矢量图标集。
  - **V2 组件与视图补齐**：补齐 27 个核心缺失组件 + 22 个结构/排版/交互原语、可视 `DataGrid` / `DockView` / 级联 `MenuBar`、图表 2.0（坐标轴/图例/提示/缩放 + 热力/树图/甘特/桑基/网络/地图）、`PropertyGrid`/`JsonTreeViewer`/`HexView`/`DiffView` 开发者四件套与扩展 AccessKit 无障碍角色映射。
  - **V3 专业能力**：编辑器补全列表/自动缩进/括号匹配/查找替换/符号索引/HTML 剪贴板往返/键位预设；Markdown GFM 2.0 表格/图片/任务列表/脚注/消毒 HTML 与 Math 2.0（8 级 math style、11 档字号、MathML+HTML 双轨）；终端 PTY 会话抽象/连字/Sixel/SSH-SFTP 产品层；思维导图多格式导入导出；PDF/媒体视图。
  - **V4 作者层与工程内核**：可选作者层 `Property`/`PropertySlot`/`Binding`（OneWay/TwoWay/Derived）/`ResourceDictionary`/`ControlTemplate`/`ContentPresenter`；`ReactiveStore` & `LazyStoreRegistry`（`storeToRefs`/`$patch` 深合并/`$reset`/`$subscribe`/`$onAction`/HMR/替身/timeline）；`WildcardBus`（`BusEvent::Typed`/`Any`、`off_first`、`clear_tag`、背压队列）；`RouterV2`（约束参数匹配器、`Query`、嵌套 `OutletContext`、命名视图、别名、记录重定向、meta 合并、loader、懒加载、导航失败分类、滚动恢复）；`Animation v2`（时间线位置 DSL、`CompositionV2` Additive/Takeover、`Animatable`、`AnimationScope`、`LayoutTransition` 自动 FLIP、`BaseWave`/`CollapseTransition`/`NumberAnimation`/`IconSwitchTransition`、`split_text`/`TextScramble`/SVG 动效、`GestureRecognizer` 多指捏合旋转惯性）；`UiConfig` 全局旋钮与 `ClickOutside`/`RepeatClick`/`TrapFocus`/`Mousewheel` 指令、`DynamicSizeGrid`。
  - **V5 P0 性能**：`PointerCoalescer` 1000Hz 指针与滚轮逐帧合并接入 `NativeInput`/`view.rs`；`MeasurementCache` `(NodeId, content_rev, known, avail)` 接线 `Ui::layout` 与 `SegmentedDocumentShaper` 长文档视口分段整形；`LayoutDomainManager` + `DirtyBoundary` + `compute_incremental` 独立布局域接线；`BatchPlannerV2` 遮挡安全全局合批、`StagingRingBelt` 三帧环、`PipelineCacheStore` 校验缓存与 `AtlasUploadPlanner` 脏矩形增量上传；`PaintCache::reuse_paint`、`MultiBufferDamage` 与 `NamedHitTree`；清理非调色板/CSS 硬编码 `Color::rgb` 并增加令牌 Linter 门禁。
  - **V6 主题编辑器、状态矩阵与效果层**：`ThemeDocument`（OKLab/OKLCH 种子色派生、WCAG AA/AAA 对比度审计、CSS/Rust/JSON 同源导入导出）；`StateMatrixAudit` 与 `apex_test::state_matrix!` 宏覆盖 20 核心控件 × 7 态 × 3 主题 = 420 项；可选效果层 `ShaderEffect`（WGSL 热重载 + CPU 双胞胎回退）/`ParticleSystem`（10k 粒子稳态零重分配）/`SpatialView`（`Camera3D`）；`IconBrowserModel`、`ComponentPlaygroundCatalog`、`HotPatchSession` 原子热补丁回滚与 `RenderRecorder` 回放摘要。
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
