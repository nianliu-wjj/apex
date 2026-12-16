# Apex 成熟度提升路线图（阶段 A–L）Windows 实测验收与三平台同步台账

> 验收日期：2026-12-17
> 实测主机：Windows 11 x86_64 · `rustc 1.96.1` · DX12 硬件适配器
> 对应文档：`docs/APEX-MATURITY-ROADMAP.md`（阶段 A–L，#1–#103）

---

## 一、阶段 A–L 逐项完成自检表

| 阶段 / 批次 | 提交 SHA | 核心交付与自检结论 |
|---|---|---|
| **Batch A1**（P0-1 / P0-2 / P0-4） | `5c9b8cd` | 移除 winit 0.30 无效 `fn reopen`（解除 macOS E0407），补 `Message::Reopen` / `Dispatcher::request_reopen`；修复 `inset-shadow-*`、`opacity` 宏测试、`DevTarget` 不变量、`cli_entry` 进程隔离；修复 `apex init` 自动工作区定位 + `Cargo.lock` 离线 `cargo check` 通过。 |
| **Batch A2**（M9 Part 1） | `b5539e8` | 清零 10 个核心与工具 crate 全部 214 处裸 `pub` 结构体字段并补齐 getter/构造器。 |
| **Batch A3**（M9 Part 2） | `75eb71d` | 清零 `apex-components` 全部 238 处裸 `pub` 结构体字段，`workspace_no_pub_fields` 全仓 **452 → 0 硬零通过**（无 baseline 债务）。 |
| **Batch B1**（P1-1 / P0-3 / P1-4） | `ead6240` | `StyleEngine::resolve_for` 接入 `Ui::mount`/`Ui::update`/`paint` 主链路并修复带 CSS 类节点的 `:hover` 实时重绘；启用 `workbench_visual` 与 `component_goldens` 默认平台 PNG 基线比对；补全 macOS `Info.plist` / `--ad-hoc-sign` / `notarize_app` / `apex golden` 真执行。 |
| **Batch B2**（P2-1 / P2-2 / P2-3） | `892b451` | 保持 `docs/` 忽略，修复 `README.md` 全部失效链接并同步 28 crate 事实（`doc_truth` 自动守卫）；新建 `guides/*`、`SECURITY.md`、`CONTRIBUTING.md`、`CHANGELOG.md`；按 A6 重裁决清单（仅 `qml-bridge` 维持 N/A）并补 `--verify-tests` 与 `checklist-verify`；优化 `Cargo.toml` 快速 `dev` profile；5 个无头示例输出结构化 JSON 摘要；更新 `.github/workflows/ci.yml`。 |
| **Batch C1**（P1-3 / P1-5 / P1-2） | `a687bd7` | 打通全部孤立 crate：`apex-assets`（`Element::bitmap`、`image_view`/`image_view_cached`/`animated_image_view`、`DecodeScheduler`）、`apex-audio`（`AudioPlaybackHost`）、`apex-js`（`js-runtime`）、`apex-web`（`web-host`）；引入 `portable-pty` 实装真实跨平台 ConPTY/openpty `PtySession` 并修复 Windows ConPTY CPR 握手与退出 EOF 死锁；补齐 `WindowOptions::with_services` 与 `NativeServicesExt<B>`；补专业内核端到端测试 `kernels_e2e`。 |
| **Batch C2**（#89–#93） | `3834e96` | 清零 `#89` 公共 API 孤岛（`rich_text`/`text_input_client`/`touch_select`/`text_transform`/`theme_editor`/`theme_import`/`theme_transition` 与 `ViewHost` 全部 12 项 runtime 模块接线，`api_surface_wired` 守卫通过）；落地 `#90` 交互通知、`#91` 平台文本服务、`#92` 高级排版接线、`#93` 补齐 `pt-BR`/`ru-RU`/`it-IT` 完整 12 语种与 `ComponentTextProvider` / `I18nTextProvider`。 |
| **Batch J+K+L**（#94–#103 & 成熟度深化） | `6d10372` / `222b913` / 本提交 | 全量落地 `#94` `ContextualKeymap`、`#95` 四字段 `BackdropResolved`、`#96` `AnchorLayout`、`#97` `IconFont`/`IconCatalog`、`#98` 掩码输入、`#99` 系统代理脱敏服务、`#100` `RecentRing`/`FaultContext`、`#101` DTCG `ThemeRegistry` + `apex theme export|import|lint`、`#102` 运行时更新 UI、`#103` `WebViewService` 安全白名单契约、`#86` `AlertSoundService`；补齐窗口关闭否决 `should_close()` 与 `WindowStateStore`、CSS `CalcExpr`（S9）、`ScrollAnchor`/`ScrollPhysics`/`NodeTransform`、`Resource<T, E>`、6 个 `fuzz/` 目标、`shortcut:` 债务棘轮门禁、五主题 WCAG AA 组件交互矩阵、120 Hz 场景准备预算测试与三平台同步验收脚本（`scripts/verify-windows.ps1` / `verify-macos.sh` / `verify-linux.sh`）。 |

---

## 二、Windows 实机全量实测证据（2026-12-17）

| 门禁项 | 执行命令 | 实测结果 |
|---|---|---|
| 代码格式 | `cargo fmt --all --check` | **PASS（0 差异）** |
| 默认特性 Clippy | `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | **PASS（29 包 0 告警）** |
| 全特性 Clippy | `cargo clippy --workspace --all-targets --all-features -j 1 -- -D warnings` | **PASS（29 包 0 告警，含 gpu/wry/rfd/muda/rquickjs/fluent）** |
| 全工作区单测与集成测试 | `cargo test --workspace --all-targets -j 1` | **PASS（29 包：1558 passed / 0 failed / 4 ignored）** |
| 零 `pub` 字段架构门禁 | `cargo test -p apex-macros --test workspace_no_pub_fields` | **PASS（0 违规，硬零）** |
| 文档与事实守卫 | `cargo test -p apex-cli --test doc_truth` | **PASS（28 crates、0 断链、A6 唯一 N/A、13 项 checklist 路径）** |
| 公共 API 接线守卫 | `cargo test -p apex-runtime --test api_surface_wired` | **PASS（2/2）** |
| 成熟度综合门禁 | `cargo test -p apex-test --test maturity_gates` | **PASS（3/3：shortcut ≤ 30、WCAG AA 5 主题、120Hz 预算）** |
| 三平台同步契约 | `cargo test -p apex-platform --test cross_platform_parity` | **PASS（1/1）** |
| Windows 隐藏原生窗口 | `cargo test -p apex-platform --lib hidden_native_window -- --ignored` | **PASS（1/1，含 `Dispatcher::request_reopen`）** |
| Windows DX12 真实 GPU 离屏与像素一致性 | `cargo test -p apex-render --features gpu -- --ignored --test-threads=1` | **PASS（5/5：路径、Quad/字形 GPU==CPU 像素一致、保留损伤区、透明+不透明双交换链与设备丢失恢复、纹理页回收）** |
| Windows ConPTY 真实终端 | `cargo test -p apex-terminal --lib pty_session` | **PASS（1/1，0.07s，含 CPR 握手与安全退出）** |
| 三清单 `--verify-tests` | `apex component-check` / `feature-check` / `behavior-check` | **100.00%**（75/75 组件、30/30 功能、16/16 行为，0 open P0） |
| 真实视觉黄金图 | `apex workbench_visual` + `apex golden --check` | **PASS（默认平台 PNG 基线真实比对）** |
| Release 体积 + 256 节点压测 | `apex bench --stress 256 --json --hello-bin target/release/examples/hello.exe` | **`passed: true`** · `idle_software_frames: 0` · `p50: 0.298ms` · `p99: 2.048ms` · `100k scroll: 0.962ms` · `glyph_hit_rate: 99.17%` · **`hello_binary_mb: 0.7856 MB`** |

---

## 三、macOS 与 Linux 直接运行验收说明

三端功能与测试契约已保持完全同步，后续在 macOS / Linux 主机直接执行对应脚本即可一键复现全部门禁（含各自原生 GPU Metal / Vulkan 与打包检验）：

- **Windows**：`pwsh -NoProfile -File scripts/verify-windows.ps1`
- **macOS**：`bash scripts/verify-macos.sh`（自动执行 fmt/clippy、全工作区测试、Metal `--features gpu -- --ignored`、`hello --software --idle-check`、`.app` 打包 + `plutil -lint` + `codesign -dv` 与 release 体积门禁）
- **Linux**：`bash scripts/verify-linux.sh`（自动执行 fmt/clippy、全工作区测试、Vulkan `--features gpu -- --ignored`、`.AppDir` + `.desktop` + `DEBIAN/control` 校验与 release 体积门禁）
