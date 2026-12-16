# 更新日志（CHANGELOG）

## [0.1.0] - 2026-12-16

### 核心里程碑（M0–M7 & D1–D5）
- 全工作区 28 个 crate + 根目录 `apex-workbench` 统一采用 Apache-2.0 许可。
- 实现双渲染后端策略决策（`RenderPolicy` / `WindowProfile` / `RenderOverrides`）与离屏图层/双趟模糊/Kawase/HDR/外部纹理模块。
- 实现 Tailwind v4 + UnoCSS 原子样式编译器（含 `@theme`/`@utility`/`@custom-variant`、`DesignSystem::Shadcn`、Less 高阶语法、CSS 格式化器与 103 种 Galaxy 纹理）。
- 实现保留树 LIS Reconciler、`ImmediatePanel` v2 投机测量纯度校验、`InputRouter` 统一焦点/IME/指针捕获与 `apex-reactive` Floem 响应式扩展。
- 补齐 74 项桌面组件家族、68 键多语言目录、DataGrid 分组聚合、MindMap、KaTeX MathML 与 Sixel RGBA8 解码。
- 实现 `RollingFileSink`、静态覆盖率与稳态帧零分配校验器、`apex` CLI 全子命令。

### 成熟度路线图修复与深化（阶段 A–L）
- **阶段 A（阻断清零）**：
  - 移除 winit 0.30 无效的 macOS `ApplicationHandler::reopen` 实现，新增 `Message::Reopen` 与 `Dispatcher::request_reopen` 跨平台消息通道；
  - 修复 `inset-shadow-*` 与 `inset-*` 前缀遮蔽、`apex-macros` `opacity` 过期测试、`DevTarget` 宿主不变量与 `cli_entry` 子进程隔离；
  - 修复 `apex init` 自动定位本地 Apex 工作区、校验 `--apex-path` 并支持离线 `cargo check`；
  - **破坏性变更（M9）**：全工作区 17 个 crate 共 452 处外部裸 `pub` 结构体字段全部私有化并补齐 getter/setter/Builder（`workspace_no_pub_fields` 硬零通过）。迁移方式：外部字段读取改为对应 getter 方法（如 `imported.scene()`、`shape.points()`、`report.coverage()`），外部构造改用 `::new(...)` / `::with_all(...)` 或 Builder。
- **阶段 B（真实性门禁与治理）**：
  - 将 `StyleEngine::resolve_for` 真正接入 `Ui::mount` / `Ui::update` / `paint` 主链路，修复带 CSS 类节点的 `:hover` 实时重绘；
  - 启用 `workbench_visual` 与 `component_goldens` 默认平台黄金图基线比对（不再仅双次自比）；
  - 补全 macOS `Info.plist` 字段、`--ad-hoc-sign` / `--sign-identity`、`notarize_app` 真实执行与 `apex golden` 真实测试调度；
  - 修复 README 全部失效文档链接，同步 28 crate 事实、重裁决 N/A 清单并优化 `dev` 编译 profile。
