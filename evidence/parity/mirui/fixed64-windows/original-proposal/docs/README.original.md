# Apex × Crema 知识库索引

> 本仓库是 Apex（Rust）与 Crema（JDK 25）两个原生 UI 框架的合并知识库。
> 两者目标一致：原生渲染、极致性能、高且稳定的渲染帧率、细粒度响应式；区别只在实现语言。
> **目录约定：公共知识只在根目录；两者的差异放进 `apex/` 与 `crema/`。**
> **目录即归属：`apex/` 下的文档（即使名字含 `CREMA-`）都是 Apex 侧文档；`crema/` 下才是 Crema 侧文档。** 例如 `apex/CREMA-PARITY.md` 是 Apex 对 Crema 基线的对标分析，`crema/CREMA-EXECUTION-PROMPT.md` 是 Crema 侧提示词。

## 目录结构

```text
ui-docs/
├── README.md            ← 本索引（公共）
├── REA-ATLAS.md         ← 公共：53 个项目 REA 图集
├── projects-all.md      ← 公共：29 篇参考项目深度 REA
├── REFERENCE-NOTES.md   ← 公共：日志库 / 刘海（Notch）专题
├── apex/                ← Apex（Rust）专属
└── crema/               ← Crema（JDK 25）专属
```

## 公共知识（根目录）

| 文档 | 定位 | 适合读者 |
|---|---|---|
| [`REA-ATLAS.md`](REA-ATLAS.md) | 53 个参考项目图集（统一 0–12 节模板，单篇 ≤120 行）+ 图集审计附录 | 架构/对标 |
| [`projects-all.md`](projects-all.md) | 29 篇参考项目/框架/组件库的深度 REA 合集（体积较大，单独保留） | 深度对标 |
| [`REFERENCE-NOTES.md`](REFERENCE-NOTES.md) | 专题一：日志库逆向（log4rs/tracing/tklog）；专题二：刘海（Notch）逆向与实现方案 | 专项开发 |

> 参考分析的权威分工：概览看 `REA-ATLAS.md`，单项目深挖看 `projects-all.md`，Crema 侧 131 文件全量语料看 [`crema/CREMA-REA-ANALYSIS.md`](crema/CREMA-REA-ANALYSIS.md)，Apex 侧摘要见 [`apex/APEX.md`](apex/APEX.md) 第 5/6/9 部分。四者视角与深度不同，不互相替代。

## Apex 专属（`apex/`，Rust）

| 文档 | 定位 | 适合读者 |
|---|---|---|
| [`APEX.md`](apex/APEX.md) | 全量主文档：需求分析、设计蓝图、系统设计、应用驱动、REA 参照、宏、日志 | 所有人，先读 |
| [`IMPLEMENTATION.md`](apex/IMPLEMENTATION.md) | 实现白皮书：架构、帧运行时、输入/窗口、组件与领域实现 | 开发者 |
| [`CRATE_READMES.md`](apex/CRATE_READMES.md) | 各 crate 的 README 合集（模块手册） | 开发者 |
| [`GAP-ANALYSIS.md`](apex/GAP-ANALYSIS.md) | Apex 能力复检与差距分析（V2 主文 + 旧版全量盘点附录） | 规划/评审 |
| [`FRAMEWORK-COVERAGE-PLAN.md`](apex/FRAMEWORK-COVERAGE-PLAN.md) | 三框架（CPUI/Floem/Fluent-Qt）全功能覆盖契约、需求分组、批次数与里程碑；附三份逐行台账 | 排期/验收 |
| [`COVERAGE-CPUI.md`](apex/COVERAGE-CPUI.md) · [`COVERAGE-FLOEM.md`](apex/COVERAGE-FLOEM.md) · [`COVERAGE-FLUENTQT.md`](apex/COVERAGE-FLUENTQT.md) | 三个参考框架的非 ✅ 行全量台账：ID/名称/状态/批次/验收 | 排期/验收 |
| [`COVERAGE-NSH.md`](apex/COVERAGE-NSH.md) | NSH（Native Shell）独立对标台账：64 行逐项状态与差距（不改 1766 分母） | 排期/验收 |
| [`MISSING-FEATURES-REQUIREMENTS.md`](apex/MISSING-FEATURES-REQUIREMENTS.md) | 缺失功能需求基线：P0 平台/性能、P1 组件四维与 L3、P2 专业/样式生态；附录含 130 组件矩阵、L3 区域批次、L4 决策、i18n/性能/平台矩阵与 FDoD | 排期/评审/验收 |
| [`PERFORMANCE-OPTIMIZATION.md`](apex/PERFORMANCE-OPTIMIZATION.md) | 性能测量、归因与优化路线；含 Winc（cpui）应用级硬门槛：95ms 启动 / 35MB 内存 / 3.9GB-154ms / 7.83MB 体积 | 性能/渲染 |
| [`CREMA-PARITY.md`](apex/CREMA-PARITY.md) | **Apex 侧参考文档**（不是 Crema 文档）：Apex 对 Crema 基线的对标复检、四类遗漏、覆盖台账（附录 B） | 交付/验收 |
| [`APEX-EXECUTION-PROMPT.md`](apex/APEX-EXECUTION-PROMPT.md) | Apex 侧 100% 实际覆盖执行提示词（对标 Crema 基线；DoD、证据门禁、批次循环、收尾审计） | 交付/验收 |
| [`components.md`](apex/components.md) | 由 `apex-docs` 生成的组件目录；CI 校验漂移，**不要手工改** | 查阅 |
| [`site/index.html`](apex/site/index.html) | 生成的文档站入口；CI 校验漂移，**不要手工改** | 浏览 |

## Crema 专属（`crema/`，JDK 25）

| 文档 | 定位 | 适合读者 |
|---|---|---|
| [`SESSION-CONTEXT.md`](crema/SESSION-CONTEXT.md) | 功能基线：目标、全量功能规格、四维验收、性能与帧率要求（§4.6）、从零复现步骤 | 所有人，先读 |
| [`ARCHITECTURE-LAYERS.md`](crema/ARCHITECTURE-LAYERS.md) | 四层 Maven 模块架构与单向依赖 | 开发者 |
| [`IMPLEMENTATION.md`](crema/IMPLEMENTATION.md) | 实现状态（按 FR 需求组给出 ✅/🔶/⏳ 与已知边界） | 开发者 |
| [`MIGRATION-WIDGET-PACKAGES.md`](crema/MIGRATION-WIDGET-PACKAGES.md) | Widget 包名迁移映射与脚本 | 维护 |
| [`CREMA-REA-ANALYSIS.md`](crema/CREMA-REA-ANALYSIS.md) | Crema REA 总文档：131 文件全量语料 + Java 需求/设计/性能/路线图 | 深度参照 |
| [`CREMA-EXECUTION-PROMPT.md`](crema/CREMA-EXECUTION-PROMPT.md) | 100% 实际覆盖执行提示词：1766 项分母、DoD、证据门禁、性能/帧率门禁、批次循环、收尾审计 | 交付/验收 |
| [`parity/`](crema/parity/) | 验收工作区：Element Plus / Naive UI / shadcn / Tailwind / UnoCSS 矩阵与生成物 | 验收 |
| [`data/crema/`](crema/data/crema/) | 对标台账 CSV：组件 130、token 52、原生特征 1022、平台项 38 | 台账 |

> `IMPLEMENTATION.md` 原在 Crema 仓库根目录（`/Users/nianjiu/Worksapce/Crema`），本次合并收录，作为 Crema 侧实现状态基线。
>
> `crema/parity/` 下的 `.md` 报告与 `.csv`/`.json` 是 Crema 工具链（`Crema/tools/*.py`）的输入/输出，**数据以 CSV/JSON 为准，Markdown 报告不要手工编辑**。

## 去重记录（2026-12-08）

| 处理 | 原位置 | 现位置 / 方式 |
|---|---|---|
| 目录重组 | 根目录混放 Apex/Crema 文档 | Apex 文档移入 `apex/`，Crema 文档与 `parity/`、`data/` 移入 `crema/` |
| 附录 A（2,422 条逐条清单） | `SESSION-CONTEXT.md`（约 2,500 行 Markdown 转录） | 改为分组计数摘要 + 指向权威数据 [`crema/parity/rea-features.csv`](crema/parity/rea-features.csv) |
| 附录 B/C（Element Plus 77 / Naive UI 85 组件名单） | `SESSION-CONTEXT.md` | 改为摘要 + 指向权威矩阵 [`crema/parity/element-plus.md`](crema/parity/element-plus.md)、[`crema/parity/naive-ui.md`](crema/parity/naive-ui.md) |
| 全仓库重复段落扫描 | 全部主文档 | 除上述数据转录外，无字面重复；各 REA 文档视角不同，按上方「权威分工」各司其职 |

> 历史合并（2026-12-08 早先一轮）：`GAP-ANALYSIS-V2.md` → `apex/GAP-ANALYSIS.md`；`REA-ATLAS-AUDIT.md` → `REA-ATLAS.md` 附录；`CREMA-PARITY-LEDGER.md` → `apex/CREMA-PARITY.md` 附录 B；`logging-libs.md`、`notch.md` → `REFERENCE-NOTES.md`；4 个台账 CSV → `crema/data/crema/`。

## 维护约定

1. **公共知识只放根目录**；Apex 或 Crema 单侧的实现、状态、计划放进对应子目录，不得再混入根目录。
2. **同一数据只保留一份权威副本**：功能条目以 `crema/parity/rea-features.csv` 为准，组件矩阵以 `crema/parity/element-plus.md` / `naive-ui.md` 为准，台账以 `crema/data/crema/*.csv` 为准；Markdown 只写摘要与指针，不整段转录。
3. 新增内容优先追加到对应主文档的章节/附录，不再拆出同主题小文件。
4. 生成物（`apex/components.md`、`apex/site/index.html`、`crema/parity/` 下的报告）不手工编辑。
5. 文档正文中的 `docs/xxx.md` 是源仓库时期的历史路径引用；实际路径以本索引为准。
6. 引用文档时使用本索引中的路径；若必须拆分或移动，先在本文件登记原因与新路径。