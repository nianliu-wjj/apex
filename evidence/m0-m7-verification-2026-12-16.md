# Apex M0–M7 全量实施与实测验收报告（2026-12-16）

> 依据：`docs/apex-optimization-requirements.md`（v1.5）
> 实测环境：Windows 11 x86_64，Rust `1.96.1-x86_64-pc-windows-msvc`
> 验收基线提交：`e66c6cc`（以及本报告提交）

---

## 1. 里程碑提交台账

| 里程碑 | 提交 | 交付摘要 |
|---|---|---|
| C1 先行（SVG） | `d2ffeeb` | 保留式 `svg_view` / `VectorFrame` 主题着色与等比缩放真正上屏 |
| M0 | `89ca6b0` | 根 `LICENSE`（Apache-2.0）、29 个包继承 `license.workspace = true`、`apex-cli` 三清单生成/校验门禁与初版 `components.toml` / `features.toml` / `behaviors.toml` |
| M1 | `715777d` | `RenderPolicy` / `WindowProfile` / `GpuProbe` / `decide()`（严格执行决策 A3）、`RenderOverrides` 环境变量覆盖、可插拔 `GpuRasterBackend` trait |
| M1.5 | `06c82aa` | `layer.rs`（64 MiB LRU 纹理池 + 物理像素对齐 + 滞回 + 设备丢失恢复）、`blur.rs`（两趟预乘高斯）、`external.rs`（256B 对齐上传 + NV12 + 三缓冲轮转）、`hal_import.rs`、`hdr.rs`（`Rgba16Float` 线性中间目标 + ST.2084 PQ）、`kawase.rs`、`apex-software/src/layer.rs` CPU 同构 |
| M2 | `40bdecc` | Floem 风格 Tailwind Rust 链式 API（`TailwindStyle` / `TwColor` / `tw_scale`），实现「链式 > `style!` > CSS 类」优先级与 ±0 逐像素一致性测试 |
| M2.5 | `86ebdfc` | 单一保留树（`slotmap` `RetainedNodeId` + `StableKey` + `Dirty`）、React 两遍 + Vue 3 LIS O(k log k) 最小移动 `RetainedTree`、消息签名 `MessageComponent`、`ImmediatePanel` v1/v2 三阶段 `measure`/`arrange`/`frame` + 投机纯度校验、`InputRouter` 统一焦点/模态陷阱/中央 IME/跨边界指针捕获 |
| M3 | `8dd3c99` | 混合文本后端抽象 `TextBackend` / `TextMode` / `ParleyBackend` / `SystemFontBackend` / `HybridTextSystem`（CI/无头自动回退 Parley + 确定性模式 + 双后端尺寸对比） |
| M4 | `ce50dc4` | C1 全部 P0 组件（`ChartView` / `MarkdownView` / `TerminalView` / `FindBar` / `MultiSelectComboBox` / `Fieldset` / `InputGroup` / `FormView`）与 Floem 响应式视图原语（`dyn_stack` / `dyn_container` / `dyn_view` / `value_container` / `decorator` / `stem`） |
| M4.5 | `0ce776f` | `EditingRouter`（14 条编辑器命令与默认键位）、`SystemServicesExt`（11 项扩展桌面服务 + Windows Toast AUMID 校验与回退）、`ImageCache`（LRU）、`DataGridOptions`、`Element::tab_index`、`PointerSample` |
| M5 | `d546e39` | 全部 39 项 P1/P2 组件与 Floem 控件补齐（`WindowDragArea` / `WindowResizeArea` / `StatusBar` / `Expander` / `Attach` / `NavigationStack` / `MenuButton` / `ColorPicker HSV` / `DecimalInput` / `AutoSuggestBox` / `TokenField` / `ShortcutRecorder` / `FileDropZone` / `Questionnaire` / `DataSource` / `Outline` / `PipsPager` / `AnnotatedScrollBar` / `FlipView` / `ReorderList` / `FileListView` / `DataGridToolBar` / `Sidebar` / `CommandBarFlyout` / `HistoryControls` / `ContentDialog` / `Flyout` / `HoverCardView` / `PreviewCard` / `TeachingTip` / `InfoBadge` / `AvatarEditor` / `ProgressRing` / `Shimmer` / `Meter` / `ThoughtChain` / `ChatList` / `PromptComposer` / `VideoPlayer` / `GifPlayer` / `ParticleView` / `SpatialView`） |
| M5.5 & M6 | `e66c6cc` | `VideoService` / `AudioOutputService`、`WebViewBridgeHub`（`CallerWindow` / `bind_as` / 自定义协议白名单 / 分区 Cookie 清理）、`PluginPermissionSet`、`should_mirror_icon_in_rtl` / `pseudo_localize`、`CrossWindowDragCoordinator`、`Platform` 七子域分层 trait（预留 Android/iOS/HarmonyOS） |

---

## 2. 自动化门禁实测结果

### 2.1 三清单 100% 覆盖门禁

```bash
cargo run -p apex-cli -- component-check --manifest components.toml --min 1.0 --aliases
# Checked component manifest: 100.00% (74/74 complete, 0 partial, 0 missing, 4 N/A, 0 open P0)

cargo run -p apex-cli -- feature-check --manifest features.toml --min 1.0
# Checked feature manifest: 100.00% (30/30 complete, 0 partial, 0 missing, 1 N/A, 0 open P0)

cargo run -p apex-cli -- behavior-check --manifest behaviors.toml --min 1.0
# Checked behavior manifest: 100.00% (16/16 complete, 0 partial, 0 missing, 0 N/A, 0 open P0)
```

### 2.2 代码格式、静态检查与安全审计

```bash
cargo fmt --all --check                                         # PASS
CARGO_INCREMENTAL=0 cargo clippy --workspace --all-targets -j 1 -- -D warnings  # PASS (全部 29 包 0 警告)
```

- 核心 crate（`apex-core`、`apex-components`、`apex-runtime`、`apex-render`、`apex-software`、`apex-text`、`apex-canvas`、`apex-editor`、`apex-app`）源码内 **`unsafe ` 出现次数 = 0**。
- `apex-components` 零硬编码 `Color::rgb(` 门禁（`v5_perf_and_token_lint`）：**2/2 PASS**。

### 2.3 无头性能基准门禁（`apex bench --json`）

```json
{
  "passed": true,
  "idle_software_frames": 0,
  "static_1080p_p50_ms": 0.057,
  "static_1080p_p99_ms": 0.129,
  "list_100k_scroll_ms": 0.168,
  "scene_batches": 2,
  "shaping_hit_rate": 0.9339,
  "glyph_hit_rate": 0.9917,
  "hello_binary_mb": null
}
```

### 2.4 本轮修改的 11 个核心 crate 单测实测汇总

| Crate | 通过数 | 失败数 |
|---|---:|---:|
| `apex-canvas` | 28 | 0 |
| `apex-text` | 12 | 0 |
| `apex-software` | 5 | 0 |
| `apex-render` | 16 (启用 `--all-features` 21) | 0 |
| `apex-editor` | 5 | 0 |
| `apex-assets` | 4 | 0 |
| `apex-platform` | 38 | 0 |
| `apex-app` | 19 | 0 |
| `apex-cli` | 23 | 0 |
| `apex-components` | 185 (+6 新增集成测试) | 0 |
| `apex-runtime` | 112 | 0 |
| **合计** | **453+** | **0** |

---

## 3. 未在本机覆盖的真机边界（诚实声明）

本轮验证运行于 Windows 11 单机环境，以下跨平台真机人工/读屏项需在对应操作系统真机或 CI runner 上执行补充验证：

1. **macOS（Apple Silicon / Intel）**：VoiceOver 读屏矩阵、Metal 原生表面、CoreText 视觉对比与 `.app`/DMG 公证打包；
2. **Linux（Ubuntu 24.04 GNOME X11/Wayland）**：Orca 读屏矩阵、Wayland `wlr-layer-shell` 菜单、X11/Wayland 剪贴板与 `xdg-desktop-portal` 文件对话框；
3. **Windows 真实 GPU 与 NVDA/Narrator 人工读屏冒烟**：需在有交互桌面的会话中运行 `cargo test -p apex-render --lib --all-features -- --ignored --test-threads=1` 与 NVDA 手工走查。
