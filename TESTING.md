# 测试指南

工作区包含 `crates/` 下的 28 个 crate，以及根目录的 `apex-workbench`（共 29 个包）。测试既检查公开 API 的业务结果，也检查输入边界、错误返回、状态转换、资源释放和模块之间的协作。工具链以根目录 `rust-toolchain.toml` 为准，当前锁定 Rust 1.96.1。

## 模块与测试入口

各 crate 的集成测试放在各自的 `tests/` 目录。表中的文件是定位入口示例；完整文件列表以目录内容为准。涉及私有实现的单元测试通过 `#[cfg(test)]` 接入 `src/` 下的独立测试文件。

| 包 | 业务职责 | 测试目录及模块入口示例 |
| --- | --- | --- |
| `apex-core` | 几何、颜色转换、节点身份 | `crates/apex-core/tests/`：`geometry.rs`、`geometry_boundaries.rs`、`color.rs`、`color_boundaries.rs`、`id.rs` |
| `apex-log` | 日志过滤、调用点缓存、Span、结构化记录、同步与异步输出 | `crates/apex-log/tests/`：`config_cases.rs`、`record_cases.rs`、`span_cases.rs`、`sink_cases.rs`、`runtime_cases.rs`、`environment_cases.rs`；私有锁异常在 `src/sink_tests.rs` |
| `apex-macros` | 访问器、构造器、Builder、校验及 UI 模板宏 | `crates/apex-macros/tests/`：`bean.rs`、`builder.rs`、`validate.rs`、`business_template.rs`、`workspace_no_pub_fields.rs`；宏解析单元测试在 `src/tests.rs`、`src/bean_tests.rs` |
| `apex-reactive` | 响应图、优先级调度、批处理、作用域清理 | `crates/apex-reactive/tests/`：`graph.rs`、`lifecycle.rs`、`owner.rs`、`reactive.rs` |
| `apex-layout` | 保留布局树、Flex/Grid、测量与缓存 | `crates/apex-layout/tests/`：`tree.rs`、`retained.rs` |
| `apex-text` | 文本整形、字形图集、输入校验与命中映射 | `crates/apex-text/tests/`：`shape.rs`、`validation.rs`、`text.rs`；图集单元测试在 `src/atlas_tests.rs` |
| `apex-scene` | 场景树、绘制顺序、位图、图元、脏区与矢量描边 | `crates/apex-scene/tests/`：`graph.rs`、`bitmap.rs`、`quad.rs`、`damage_boundaries.rs`、`path_boundaries.rs`、`vector_stroke_aa.rs` |
| `apex-assets` | 受限图像解码、异步加载、动图播放 | `crates/apex-assets/tests/`：`decode_limits.rs`、`animated.rs`、`playback.rs`；私有解码与加载分支在 `src/animated_tests.rs`、`src/loader_tests.rs` |
| `apex-virtual` | 行高索引、滚动锚点、列窗口与固定列 | `crates/apex-virtual/tests/`：`size_table.rs`、`anchor_boundaries.rs`、`keyed_anchor.rs`、`column_layout.rs` |
| `apex-render` | GPU 图元与路径渲染、纹理驻留、增量上传、设备恢复 | `crates/apex-render/tests/`：`residency.rs`、`recovery.rs`；GPU 与私有缓存测试在 `src/quads_tests.rs`、`src/paths_tests.rs`、`src/textures_tests.rs`、`src/residency_tests.rs`、`src/surface_tests.rs` 和 `src/retained.rs` |
| `apex-software` | CPU 帧缓冲、光栅化、透明合成、脏区 | `crates/apex-software/tests/`：`framebuffer_boundaries.rs`、`raster.rs`、`raster_paths.rs`、`raster_transparent.rs`、`images.rs`、`damage.rs` |
| `apex-platform` | 原生窗口与事件、调度、桌面服务、扩展表面、多窗口 | `crates/apex-platform/tests/`：`service_specs.rs`、`services.rs`、`surface_ext.rs`、`window_slots.rs`；私有适配器测试在 `src/event_tests.rs`、`src/dispatcher_tests.rs`、`src/services_tests.rs`、`src/window_tests.rs`、`src/desktop_tests.rs` |
| `apex-macos` | 刘海几何、弹簧控制、渐进模糊、材质降级与平台桥 | `crates/apex-macos/tests/`：`geometry.rs`、`controller.rs`、`progressive_blur.rs`、`bridge.rs`、`notch.rs` |
| `apex-components` | 保留组件、CSS、输入与焦点、表单、浮层、控件及虚拟化 | `crates/apex-components/tests/`：`css_selector.rs`、`css_stylesheet.rs`、`css_animation.rs`、`focus.rs`、`form.rs`、`overlay.rs`、`widgets_inputs.rs`、`widgets_layout.rs`、`widgets_window.rs` 等；私有表单与组件测试在 `src/form_tests.rs`、`src/tests.rs` |
| `apex-runtime` | 帧编排、视图生命周期、键盘、拖拽、动画、任务与快照 | `crates/apex-runtime/tests/`：`keymap.rs`、`view_lifecycle.rs`、`view_host.rs`、`presenter.rs`、`presence.rs`、`transition.rs`、`snapshot.rs`、`dnd_modules.rs` 及 `tests/dnd/`；私有路由、任务、统计、剪贴板与无障碍测试在 `src/*_tests.rs`、`src/dnd/*_tests.rs` |
| `apex-editor` | Rope 文本、变更集、装饰、多光标、IME、历史及专业编辑能力 | `crates/apex-editor/tests/`：`rope_cases.rs`、`changeset_cases.rs`、`decoration_cases.rs`、`state_cases.rs`、`features_cases.rs` |
| `apex-markdown` | 流式与增量解析、数学排版、图布局、URL/HTML/SVG 消毒 | `crates/apex-markdown/tests/`：`parser_cases.rs`、`incremental_cases.rs`、`math_cases.rs`、`diagram_cases.rs`、`sanitize_cases.rs` |
| `apex-terminal` | 单元格、环形历史、网格、VT/UTF-8 解析、输入编码与进程数据泵 | `crates/apex-terminal/tests/`：`cell_cases.rs`、`circular_cases.rs`、`grid_cases.rs`、`parser_cases.rs`、`input_cases.rs`、`pump_cases.rs` |
| `apex-canvas` | 路径展平与三角化、变换、命中、事务撤销、图表及 SVG | `crates/apex-canvas/tests/`：`path.rs`、`transforms.rs`、`scene.rs`、`charts.rs`、`svg.rs`、`canvas.rs` |
| `apex-test` | 无头交互 Harness、手动时钟、场景查询、黄金图比较 | `crates/apex-test/tests/`：`harness_boundaries.rs`、`query.rs`、`golden.rs`、`fuzz.rs`、`perf_tiers.rs` |
| `apex-inspector` | 场景快照、录制回放、剖析、诊断与检查面板 | `crates/apex-inspector/tests/`：`snapshot.rs`、`profiler.rs`、`diagnose.rs`、`panels.rs`、`panel.rs`；共享夹具在 `tests/common/` |
| `apex-cli` | 命令解析与分发、脚手架、打包、签名、更新、热重启及性能门禁 | `crates/apex-cli/tests/`：`binary_cases.rs`、`dispatcher_cases.rs`、`filesystem_cases.rs`、`docs_gen_cases.rs`、`dev_reload_cases.rs`、`bench_gate_cases.rs`；私有解析与摘要/补丁测试在 `src/cli_tests.rs`、`src/signer_tests.rs`、`src/updater_tests.rs` |
| `apex-app` | 路由、状态库、事件总线、命令、工作区、国际化、插件、持久化与宿主 | `crates/apex-app/tests/`：`navigator_cases.rs`、`store_cases.rs`、`bus_cases.rs`、`commands_cases.rs`、`workspace_cases.rs`、`i18n_cases.rs`、`plugin_cases.rs`、`persist_cases.rs`、`ipc_cases.rs`、`recovery_cases.rs`、`document_host_cases.rs`、`instance_cases.rs`、`host_driver_cases.rs`、`mobile_web_cases.rs` |
| `apex-workbench` | 工作台状态、遥测、组件展示、压力场景、命令行入口与视觉回归 | 根目录 `tests/`：`state.rs`、`telemetry.rs`、`workbench.rs`、`workbench_visual.rs`、`cli_entry.rs`；`ui_modules.rs` 接入 `tests/ui/` 下各 UI 模块；私有 benchmark 用例在 `src/app_tests.rs`；Windows 黄金图在 `tests/goldens/workbench-windows/` |

## 本轮拆分方式与维护约定

本轮保留已有集成场景，按业务源码模块补充独立测试文件。例如编辑器的 `rope`、`changeset`、`decoration`、`state` 分别有对应的测试文件；应用壳的路由、命令、持久化、插件、恢复与宿主也分别测试。一个业务模块的用例应同时检查正常流程、空输入与边界、失败后的状态，以及重复调用或撤销/恢复等状态转换。

公开 API 优先通过集成测试检查可观察结果。必须访问私有实现时，使用 `#[cfg(test)]` 和独立的 `src/*_tests.rs`，例如摘要已知向量、损坏补丁和锁中毒。公共夹具放在测试目录的 `common/` 子模块；不要为了覆盖率改变生产行为、忽略业务代码或删弱断言。

文件系统和子进程用例使用独立临时目录；需要改变环境变量或只允许初始化一次的全局状态时，用子进程隔离。CLI 编译夹具使用独立 `CARGO_TARGET_DIR`，减少与外层 Cargo 的目录锁竞争。黄金图只在确认 UI 的预期行为改变后更新，并检查实际图像及差异。

## Windows 原生启动内存回归

在 Windows 交互式桌面上运行，测量期间不要操作测试窗口：

```powershell
cargo build --release --locked -p apex-workbench -p apex-runtime --bin apex-workbench --example hello
pwsh -NoProfile -File scripts/check-startup-memory.ps1
```

脚本不传后端参数。两个程序分别打开原生窗口，预热 3 秒后按 PID 采样 5 次，报告总工作集、私有工作集和私有提交量的各自最大值。按 Windows 任务管理器口径，私有工作集须低于 50 MiB；总工作集和私有提交只作诊断。脚本同时验证至少呈现一帧、零 GPU 提交且正常退出。该门禁覆盖默认窗口与启动负载，不代表最大化、压力测试或长期运行的峰值。原生 GPU 冒烟另跑 `cargo run --release --locked -p apex-runtime --example hello -- --gpu --idle-check`。

## 常用验证命令

在仓库根目录运行完整工作区检查：

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
```

`--all-targets` 包含库、二进制、集成测试和示例目标；文档测试单独运行。`--all-features` 检查合并启用后的功能，也应保留默认 feature 的 Clippy 检查。定位单个模块时可以缩小范围：

```sh
cargo test -p apex-editor --all-features --test rope_cases
cargo test -p apex-app --all-features --test persist_cases
cargo test -p apex-log --all-features --lib
cargo test -p apex-macros --no-default-features
```

## GPU、原生窗口与覆盖率

默认测试会跳过标注 `#[ignore]` 的硬件或桌面测试。GPU 离屏测试需要可工作的原生 wgpu 适配器与驱动；Windows 隐藏原生窗口测试需要支持窗口创建与事件循环的桌面会话，虽不展示交互窗口，仍不能由无头替代品证明其行为。可分别运行：

```sh
cargo test -p apex-render --lib --all-features -- --ignored --test-threads=1
cargo test -p apex-platform --lib --all-features hidden_native_window_routes_callbacks_dispatch_tasks_and_closes_with_a_deadline -- --ignored --test-threads=1
```

Windows 的 `surface::native_tests` 在子进程内创建始终隐藏的窗口，验证真实 DX12 surface 的创建、绘制、缓存、脏区、resize 和提交背压，并有 30 秒超时。设备丢失用例注入内部状态标记，验证停止提交；它不等于实测驱动崩溃。离屏 GPU 用例另检查像素结果和批处理行为。

生成覆盖率需要 `cargo-llvm-cov` 和匹配工具链的 LLVM 工具组件。在具备 GPU 与 Windows 隐藏原生窗口支持的环境中，包含被默认忽略的测试，并串行执行测试：

```sh
cargo llvm-cov clean --workspace
cargo llvm-cov --workspace --all-targets -j 1 --no-report -- --include-ignored --test-threads=1
cargo llvm-cov --workspace --all-targets --all-features --no-clean -j 1 --json --output-path target/coverage.json -- --include-ignored --test-threads=1
```

先清理旧的覆盖率产物，再分别执行默认与全部 feature 的测试并合并结果。`--no-clean` 仅用于保留同一轮默认 feature 的数据。只有两条测试命令都成功完成后，才能把该 JSON 作为本次验证的完整报告。遇到测试失败时应先修复或明确环境限制，再重新生成。按 crate、源文件和未命中源码审查的覆盖率明细另见 `COVERAGE.md`；这里不预填覆盖率数值。

测试通过和行覆盖率都不能证明所有业务路径 100% 正确。覆盖率反映本次平台、feature 与输入下被执行的代码；未编译的平台分支、真实系统服务、设备丢失、时序竞态和所有输入组合仍需要针对性验证。即使某个文件的行覆盖率为 100%，也应检查断言是否能识别错误结果以及失败后资源和状态是否正确。

## 跨平台 CI 与本机范围

`.github/workflows/ci.yml` 已配置 Ubuntu、macOS、Windows 矩阵，执行格式、默认/全部 feature 的 Clippy、工作区测试、文档测试及无头示例。Linux 任务还显式运行离屏 Vulkan 测试。本轮本机验证环境是 Windows，不能将本机通过结果表述为 Linux、macOS 或三平台的实测结论；这些结果应以相应 CI 任务或目标平台的实际运行记录为准。
