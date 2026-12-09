# Apex × Crema 按项验收

分母 1766：L1 五维 650，L2 token 52 + 主题 4，L3 原生特征 1022，L4 平台 38。当前没有获批排除。Apex 证据在本目录；`crema_status` 和 Crema 基线不参与 Apex 判断，也不由本流程写入。

Windows 工作区没有独立的 `ui-docs` checkout，使用 `D:/Crema/docs/crema/` 中的文档镜像。CSV 原地回写自有列；镜像受 Crema 仓库的 ignore 规则保护，不提交到 Apex。可复核命令（Python 3.10+）：

```powershell
python -X utf8 scripts/audit-crema.py D:/Crema/docs/crema/data D:/Crema/docs/crema/CREMA-PARITY.md --output target/crema-parity/latest.json
```

`latest.json` 包括输入 SHA-256、状态分布、每个未解决 ID 和每个已验证证据路径。脚本检查证据格式和 ID；通过与否由各项的实际测试判定。向另一份共享 CSV 同步时，先核对初始状态并复跑验收，再用同一脚本的 `--record-function <组件> <证据路径>` 或 `--record-token <token> <证据路径>` 逐行回写，不复制整张表。

2026-12-08 基线核对：原始计数符合协议；107 个组件功能格、21 个 token 的旧 ✅ 只有待补占位，按协议回退为 🟡。附录 B 的两套 Fluent 调色板标为 ✅，正文同时注明缺组件四主题黄金图；四主题仍判未解决。原本 12 格 `—` 均无批准，仍算未解决。原始审计 `target/crema-parity/2026-12-08-input.json`，未因此缩小分母。

| 批次 | 游标 | Apex 证据 |
| --- | --- | --- |
| P0-001 | `L1/PasswordBox/function` | [PasswordBox 功能](P0-001-password-box-function.md) |
| P0-002 | `L1/SearchBox/function` | [SearchBox 功能](P0-002-search-box-function.md) |
| P0-003 | `L1/DateTimePicker/function` | [DateTimePicker 功能](P0-003-date-time-picker-function.md) |
| P0-004 | `L1/SectionList/function` | [SectionList 功能](P0-004-section-list-function.md) |
| P0-005 | `L1/Log/function` | [Log 功能](P0-005-log-function.md) |
| P0-006 | `L1/Shimmer/function` | [Shimmer 功能](P0-006-shimmer-function.md) |
| P0-007 | `L1/CodeEditor/function` | [CodeEditor 功能](P0-007-code-editor-function.md) |
| P0-008 | `L1/AgendaView/function` | [AgendaView 功能](P0-008-agenda-view-function.md) |
| P0-009 | `L1/SplashScreen/function` | [SplashScreen 功能](P0-009-splash-screen-function.md) |
| P0-010 | `L1/SharedElement/function` | [SharedElement 功能](P0-010-shared-element-function.md) |
| P0-011 | `L1/IconButton/function` | [IconButton 功能](P0-011-icon-button-function.md) |
| P0-012 | `L1/TreeView/function` | [TreeView 功能](P0-012-tree-view-function.md) |
| P0-013 | `L1/Panel/function` | [Panel 功能](P0-013-panel-function.md) |
| P0-014 | `L1/Thing/function` | [Thing 功能](P0-014-thing-function.md) |
| P0-015 | `L1/NumberAnimation/function` | [NumberAnimation 功能](P0-015-number-animation-function.md) |
| P0-016 | `L1/SpatialScene/function` | [SpatialScene 功能](P0-016-spatial-scene-function.md) |
| P0-017 | `L1/NativeView/function` | [NativeView 功能](P0-017-native-view-function.md) |
| P0-018 | `L1/CellGrid/function` | [CellGrid 功能](P0-018-cell-grid-function.md) |
| P0-019 | `L1/Surface/function` | [Surface 功能](P0-019-surface-function.md) |
| P0-020 | `L1/AnimatedContainer/function` | [AnimatedContainer 功能](P0-020-animated-container-function.md) |
| P0-021 | `L1/AnimatedLayout/function` | [AnimatedLayout 功能](P0-021-animated-layout-function.md) |
| P0-022 | `L1/ParticleSystem/function` | [ParticleSystem 功能](P0-022-particle-system-function.md) |
| P0-023 | `L2/token/chart-1` | [Chart1 · 三模式及帧耗时柱](P0-023-chart-1.md) |
| P0-024 | `L2/token/chart-2` | [Chart2 · 三模式、SVG 和软件柱像素](P0-024-chart-2.md) |
| P0-025 | `L2/token/chart-3` | [Chart3 · 独立的 CPU 图与三模式对比度](P0-025-chart-3.md) |
| P0-026 | `L2/token/chart-4` | [Chart4 · 内存图和三模式对比度](P0-026-chart-4.md) |
| P0-027 | `L2/token/chart-5` | [Chart5 · 提交数演示图与三模式对比度](P0-027-chart-5.md) |
| P0-028 | `L2/token/sidebar` | [Sidebar · 导航栏底色和三模式对比度](P0-028-sidebar.md) |
| P0-029 | `L2/token/sidebar-foreground` | [SidebarForeground · 实际字形颜色和三态对比度](P0-029-sidebar-foreground.md) |
| P0-030 | `L2/token/sidebar-primary` | [SidebarPrimary · 选中底色、切换和三模式对比度](P0-030-sidebar-primary.md) |
| P0-031 | `L2/token/sidebar-primary-foreground` | [选中文字 · 三模式和字形着色](P0-031-sidebar-primary-foreground.md) |
| P0-032 | `L2/token/sidebar-accent` | [侧栏悬停底色 · 三模式与按下/禁用优先级](P0-032-sidebar-accent.md) |
| P0-033 | `L2/token/sidebar-accent-foreground` | [侧栏悬停字色 · 实际字形与状态隔离](P0-033-sidebar-accent-foreground.md) |
| P0-034 | `L2/token/sidebar-border` | [侧栏描边 · 四条边与相邻表面对比度](P0-034-sidebar-border.md) |
| P0-035 | `L2/token/sidebar-ring` | [侧栏焦点外环 · 三模式、正逆序焦点和可见描边](P0-035-sidebar-ring.md) |
| P0-036 | `L2/token/card-foreground` | [卡片标题前景 · 实际 Layer、字形和独立覆盖](P0-036-card-foreground.md) |
| P0-037 | `L2/token/popover-foreground` | [弹层标题前景 · 实际 Overlay、字形和独立覆盖](P0-037-popover-foreground.md) |
| P0-038 | `L2/token/secondary-foreground` | [次级前景 · 真实指针状态、实际字形和隔离覆盖](P0-038-secondary-foreground.md) |
| P0-039 | `L2/token/destructive-foreground` | [危险表面前景 · 三模式配对与状态优先级](P0-039-destructive-foreground.md) |

当前游标：`P0-040 / L2/theme/elementPlusLight`（◐，[配置与保留树测试](P0-040-element-plus-light.md)；[四主题 Button / IconButton 候选](P0-040-icon-button-visual.md)及 [CheckBox 候选](P0-040-check-box-visual.md)待人工审查，组件画廊尚无经审查基线）。

[Winc 参考门禁 · Windows 实测](../performance/windows-2026-12-08/README.md)另行验收，不计入分母：按用户确认在当前原生 Windows 做 release 实测；分别记录软件和 GPU，固定样本、五次 p50/p95、真实进程工作集及峰值、实际发布字节和输入到像素。不能把首个提交、调试构建、无窗口时间或虚拟内存写成原生首帧可见、帧率或 RSS。Windows 结果也不代表与 Winc 完成 macOS 同机对比。

[Claude P0-MEM 续接与大文件索引五次 Windows release 复测](../performance/windows-2026-12-09-large-text/README.md)：只读窗口外探针，不视为完整编辑器证据。

[Claude P0-MEM 固定后端 Windows 启动、RSS 与空闲复测](../performance/windows-2026-12-09-p0-mem/README.md)：保留每后端五次启动原始采样及 hello 的 10 秒空闲检查；没有通过 Winc 门禁。

[完整工作台空闲复测](../performance/windows-2026-12-09-workbench-idle/README.md)：在 `--idle` 下，软件和 DX12 各五次，0 FPS HUD 呈现后至少 11.047 秒均为零帧、零提交；只通过空闲子项，不计入 Crema 分母。
