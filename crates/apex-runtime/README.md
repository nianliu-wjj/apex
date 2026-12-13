# Apex Runtime

Apex 是原生 Rust UI 框架。源码、示例和测试均在 `crates/`。开发工具链由根目录 `rust-toolchain.toml` 锁定。

## 模块作用

`apex-runtime` 是运行时宿主层：把响应式组件树、保留 `Scene`、呈现后端和平台窗口接成可运行的宿主。它不自带布局或光栅算法，只负责编排各层的执行时机与错误边界。

| 类型 | 职责 |
| --- | --- |
| `ViewHost` / `run_view` | 在 `Reactive` 图中驱动 `Element` 构建；`sync_budgeted` 把视图差异写入同一份 `Scene`；`ViewObserver` 暴露帧前、布局后与呈现后回调 |
| `Presenter`（crate 私有） | 单窗口呈现器：按 `Backend` 选择 `GpuSurface` 或 `SoftwarePresenter`，把 `&[PaintItem]` + `DamageTracker` 变成 `Draw::{Presented, Retry, Idle}` |
| `App`（crate 私有） | 实现 `apex_platform::DesktopApp`，持有 `Scene`、`Presenter`、`FrameStats` 与回调；`run` / `run_with` 是单窗口入口 |
| `run_views_with_observer` | 基于 `run_multi_dynamic_with_options` 的多窗口入口；每个窗口有独立 `ViewHost`、`Scene` 与弱引用 `FrameRequester` |
| `FramePacer` / `RedrawGate` | 高刷节拍工具：固定截止时间的 `schedule` 与同轮重绘合并；由应用或宿主自行驱动，`pacer.rs` 同时提供 `LayoutCache` 与 `RenderSurface` |

## 实现原理

**双后端与帧统计。** `Backend::{Auto, Gpu, Software}` 正交于平台层：`Auto`（默认）直接走软件呈现、不创建设备，`Gpu` 强制走 wgpu。`Presenter::new` 在 `gpu` feature 下用 `pollster::block_on(GpuSurface::new_with_options(...))` 建立表面，`SurfaceOptions` 携带 `with_vsync`，并允许 `APEX_GPU_FRAME_LATENCY` 覆盖 `with_frame_latency`；未编译 GPU 时对 `Backend::Gpu` 返回 `RenderError::GpuUnavailable`，绝不静默降级。`Draw` 的 GPU 载荷在 `gpu` 构建下是 `Option<GpuFrame>`，否则是 `Option<()>`，让上层无需条件编译即可统一处理。`FrameStats::record` 因此有两套签名：有 GPU 时保存 `last_gpu_frame` 并按 `gpu.is_some()` 累加 `gpu_submissions`，无 GPU 时只累加 `frames`；`ViewSyncTiming` 另记 build/reconcile/layout/paint 四段 CPU 耗时。

**性能采样。** `DesktopApp::benchmark_frame_sampling` 仅在设置 `APEX_BENCHMARK_FRAMES_CSV` 时开启；平台层随后在 `new_events` 中回传 `benchmark_wake_observed`（winit 的 wait 起点与唤醒时刻），在定时器到期时回传 `benchmark_redraw_requested`（截止时间与实际请求时刻），`App` 把它们拼成 `ScheduledRedrawSample`。`BenchmarkFrameSample::new` 从这些 `Instant` 用 `checked_duration_since` 求出 `deadline_to_request`、`request_to_redraw`、`wake_to_request`、`wait_to_deadline`、`wait_to_wake`，其中任一步骤时间倒退就返回 `None` 而不是伪造数值；软件后端另外附带 `SoftwarePrepareTiming` 的 resize / acquire / damage / raster 四段。样本存放在 `FrameSampleScope` 的 thread-local 中，并在 `drop` 时恢复外层值，`benchmark_frame_sample(stats)` 只有在传入的 `FrameStats` 与采样时逐项相等时才返回样本，因此不会把上一次调用的测量误配给新帧。

**帧调度与背压。** `FramePacer::new(fps)` 将目标夹到 `1..=1000` Hz 并预计算固定 `interval`；`with_vsync_cap` 在开启 vsync 时按显示器刷新率封顶。`schedule(previous, now)` 的结果始终落在 `previous + n×interval` 上，落后时整周期跳跃而不突发补帧，因此没有累积漂移。`RedrawGate::request` 只在干净→脏的跳变返回 `true`，同一事件循环轮次内的重复请求被合并。桌面循环本身由 `WindowContext::schedule_frame_at` 写入的 `animation_at` 驱动：`view_callback` 在每次呈现后用 `combine_deadlines` 取输入截止时间、UI 动画截止时间与观察者截止时间的最早值，平台层据此设置 `ControlFlow::WaitUntil`；没有截止时间也没有 `request_redraw` 时窗口回到零帧等待。GPU 侧另有 `apex-render` 的 crate 私有 `FrameGate`（`MAX_IN_FLIGHT = 3`，表面重配要求 `in_flight == 0`）；交换链深度由 `SurfaceOptions::frame_latency`（默认 1 即双缓冲，`with_frame_latency` 夹到 `MAX_FRAME_LATENCY = 4`）写入 `desired_maximum_frame_latency`。`Draw::Retry` 会安排 8 ms 后重试，被遮挡或不可绘制时只跑逻辑回调、不进入绘制。

**ViewHost 与响应式挂载。** `ViewHost::new` 在 `Owner` 下注册一个 effect，把 `build()` 的产物写入 `Rc<RefCell<Option<Element>>>`，只有被跟踪的读取变化才重新执行。`sync_budgeted(scene, size, scale, max_callbacks, time_budget)` 先 drain 外部事件，再调用 `Reactive::flush_with_budget` 并取走最新视图；首次挂载用 `Ui::with_reactive(scene, TextSystem::new(), graph.clone())` 直接绑定同一份 `Scene`，随后 `set_view` → `apply_component_updates` → `Ui::sync_at`。`run_view` 以 `EFFECT_BUDGET = 4096` 与 `FRAME_REACTIVE_BUDGET = 4ms` 调用它，预算耗尽则留到下一帧续跑并立即预约帧。`ViewObserver::on_frame` / `animate_view` / `on_presented` 分别对应帧前、属性动画与呈现后，`combine_deadlines` 取输入、动画、观察者截止时间的最早值。

**软件局部损伤与任务错误边界。** `SoftwareDamageState::for_buffer` 在 `(size, background, scale)` 变化时返回全量脏区；`buffer_age == 1` 时零分配借用当前 `DamageTracker`，更老的缓冲用 `MultiBufferDamage::resolve_with_current` 求并集。`physical_present_damage` 把逻辑脏区按与 `Framebuffer::draw_to` 一致的 ±1 物理像素抗锯齿外扩换算成 `softbuffer::Rect`，遇到全量重绘、非法缩放、空脏区或覆盖整屏时返回 `None` 回退整帧 `present()`，否则调用 `Buffer::present_with_damage`（Windows 上由 softbuffer 落成局部 `BitBlt`）；任何失败或 `Idle` 帧都会重置损伤历史以避免残影。`orchestrator::BlockingPool` 用 `catch_unwind(AssertUnwindSafe(job))` 包住 IO worker 与 `spawn_blocking` 任务：单个任务 panic 不会让 IO 线程池减员，阻塞任务 panic 时结果通道直接断开，由调用方感知失败。

```mermaid
sequenceDiagram
    participant OS as winit event loop
    participant App as App (desktop.rs)
    participant Host as ViewHost
    participant Scene as Scene
    participant P as Presenter
    participant Sink as GpuSurface / softbuffer
    OS->>App: Redraw（截止时间到期或 request_redraw）
    App->>App: drawable / occluded / retry_at 检查
    App->>Host: AppEvent::Frame → sync_budgeted(4ms)
    Host->>Scene: set_view / apply_component_updates / sync_at
    App->>Scene: collect_paint_items_with_scratch
    App->>P: draw(window, color, items, damage)
    alt gpu feature 且 Backend::Gpu
        P->>Sink: GpuSurface::draw_with_damage
    else Backend::Software / Auto
        P->>Sink: Framebuffer::draw_to + present(_with_damage)
    end
    Sink-->>App: Presented / Retry(8ms) / Idle
    App->>Host: FrameStats::record + AppEvent::Presented
```

## 快速验证：M0 窗口和第一帧

```sh
cargo run --locked -p apex-runtime --example hello
cargo run --locked -p apex-runtime --example hello -- --gpu --idle-check
cargo run --locked -p apex-runtime --example hello -- --software --idle-check
cargo run --locked -p apex-runtime --example hello -- --headless
```

默认打开原生窗口并使用软件呈现，不初始化 GPU 设备。`--gpu` 显式启用硬件加速，不会静默切回软件；`--software` 显式选择与默认相同的路径。鼠标左键或空格键切换背景，Esc 或关闭按钮退出。调整窗口大小或移动到不同缩放比例的屏幕可检查尺寸与 DPI 处理。`--idle-check` 运行期间请不要操作窗口；它在首帧之后先等 1 秒让窗口完成映射，再测量 10 秒；若测量期间帧计数或 GPU 提交次数增长则退出失败。无头示例不要求窗口服务器或 GPU。

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo doc --workspace --no-deps --locked
```

## 验收台账

阶段依据 `../../docs/APEX.md` 的 M0–M7、`../../docs/IMPLEMENTATION.md` 与 `../../docs/notch.md`。实现、测试与三平台实测分别记录；仅需真机硬件或外部签名凭据验收的项目单独列出。

| 阶段 | 已验证（Windows 11 / Linux Ubuntu / macOS Darwin 25.6） | 仍需真机或外部凭据验收 |
| --- | --- | --- |
| M0 窗口与第一帧 | Windows 150% DPI DX12/软件首帧与 10s 空闲 0 提交；三平台无头首帧与空闲零帧全绿；120–180 Hz `FramePacer`/`RedrawGate`/`LayoutCache`/`RenderSurface`/`AutoNoVsync` 与 `run_multi_dynamic` 动态多窗口控制全量通过 | 原生 macOS Metal 桌面窗口与 120–180 Hz 物理高刷屏实测 |
| M1 场景、绘制与布局 | 保留场景 ID / 16×16 脏瓦片 `DamageTracker` / `DirtyFlags` / 耳切多边形与 Miter/Bevel/Round 描边解析 AA 网格；SDF 与统一 GPU 填充+描边解析抗锯齿 `path.wgsl` 管线 + 64 MiB LRU `ResidencyCache` 围栏延迟回收 + `GpuRecoveryMachine` + `TIMESTAMP_QUERY` 逐 Pass 计时 + `Premultiplied` 透明合成；PNG/JPEG/WebP/GIF 动图与 `AsyncImageDecoder`；COLR/CBDT 彩色字形与 4 相位水平亚像素光栅；RTL 方向继承与像素取整 | 跨平台真实硬件 GPU 驱动挂起故障注入 |
| M2 响应式与组件模型 | 响应图时间预算跨帧续跑（`flush_with_budget`/`sync_budgeted`）；完整 CSS 引擎（`apex_components::css`：选择器/特异性层叠/变量/`@media`/`@keyframes`）；键控组件、`view!`/`style!`/`#[component]`/`Props`/`ErrorBoundary`；`ThemeMetrics` + `SystemPreferences`；`StyleTransition` + `FlipAnimator` + `PresenceList`；纯安全态 ABI 状态保活热替换 `HotSwapCoordinator`；全仓零对外 `pub` 字段与 `apex-macros` 派生门禁；全工作区统一至零依赖 `apex-log` | — |
| M3 输入与无障碍 | 逆 z 序命中、capture/bubble/捕获、多键/多击 `ClickTracker` + `Touch`；嵌套焦点陷阱与恢复；`Keymap` 自定义谓词与配置持久化；AccessKit 真实字符几何与 `TextSelection`；完整 `dnd-kit` 拖拽与乐观排序（`apex_runtime::dnd`）；`PressableState`/`RovingFocus`/`FocusRingSpec`/WCAG 2.1 对比度；跨应用多 MIME `DragDataTransfer` 与 `NativeServices`/`NativeShell` | 原生中日韩 IME 候选窗、Windows UIA / macOS VoiceOver 真机屏幕阅读器播报、Linux 原生菜单/托盘（#75） |
| M4 组件库与专业内核 | `apex-virtual` 树状数组 + `KeyedAnchor` + 虚拟表格排序/过滤/列宽拖拽 + 虚拟树原地重排保展开；40+ 控件含 `chip`/`divider`/`list_item`/`key_value`/`toolbar`/`breadcrumb`/`pagination`/`backdrop`/`ToastState`/`toast_host`；`apex-editor`（百万行 Rope + 查找替换/CRLF/Rust 高亮/LSP 钩子）、`apex-markdown`（增量行映射/活动装饰/`canonicalize` 资源白名单/KaTeX/消毒）、`apex-terminal`（稳定行 ID/OSC8/OSC52/图片锚点/查找/有界 `TerminalPump`/`PipeSession`）、`apex-canvas` | 10 万行表格真机桌面端到端含屏幕合成 `< 4ms` 闭环 |
| M5 工程化与性能 | `TaskScope`；原子热重载快照；`apex-test`（Harness/黄金图/`FuzzDriver`/`LeakGuard`/高刷 `BenchGate`）；`apex-inspector`（240 帧 `FrameProfiler`/Chrome Tracing/录制回放/预算裁剪 + `inspector_overlay`/`inspector_tree`/`inspector_panels`）；`apex-cli` 全子命令（`init`/`check`/`run`/`dev`/`package`/`sign`/`notarize`/`update`/`bench --json`/`docs`）与 `deny.toml`/`.cargo/audit.toml`/CI 工作流 | 真实 Apple Developer 公证与 Windows EV 代码签名证书发布 |
| M6 应用框架 | `apex-app`：`Navigator`、`Store`、`AppBus`、`CommandRegistry`、`WorkspaceManager`、严格 key 校验 + RTL `U+200F` `I18n`、ChaCha20-Poly1305 加密 `SettingsStore` + 严格 schema 迁移、64 MiB 上限二进制 IPC 帧协议、`SavedLayout` 裁剪 + `RecoveryStore`/`DocumentHost`、`SingleInstanceGate` + `StartupFlags`；5 个无头验证应用（`markdown_studio`/`ops_console`/`markdown_viewer`/`notes`/`settings_panel`）全通 | 多原生 OS 窗口并发跨屏拖拽真机实测 |
| M7 生态与 1.0 | 事务性最小权限 `PluginHost`、`HostDriver` 及 Web(`rAF`)/iOS(`CADisplayLink`)/Android(`Choreographer`) 宿主桥接层与多点手势/安全区/软键盘协议、`apex-macos` 单拓扑刘海几何/弹簧/材质降级、23 个 crate 独立 `README.md`、全工作区 `fmt`/`clippy --all-targets --all-features -D warnings`/`doc`/`test` 与零 `pub` 字段门禁全绿 | 物理刘海 MacBook 真机 0.5pt 视觉对位、真实 Web/iOS/Android 真机硬件宿主打包 |

Windows 样本：NVIDIA RTX 4060 Laptop GPU、DX12、debug 构建，640×400 逻辑像素对应 960×600 物理像素。GPU 首帧约 530 ms，共 1 帧 / 1 次 GPU 提交；软件首帧约 94 ms，共 1 帧 / 0 次 GPU 提交。单次本机测量不是发布版性能基准。

## 保留场景与 100 卡片示例

```sh
cargo run --locked -p apex-runtime --example static_cards
cargo run --locked -p apex-runtime --example static_cards -- --software
cargo run --locked -p apex-runtime --example static_cards -- --headless
cargo run --locked -p apex-runtime --example static_cards -- --check-gpu
cargo run --release --locked -p apex-runtime --example static_cards -- --bench-gpu
cargo test --locked -p apex-render -- --ignored
```

`Scene` 保留节点身份和树结构，各后端按相同层序、树序和矩形裁剪绘制。`--check-gpu` 首帧绘制 100 个阴影和 100 张渐变卡片，随后仅更新第一张卡片并退出。当前原生 Windows 复测：同绑定图元按绘制顺序合为 1 次绘制（200 实例），更新帧只上传 80 字节实例数据，纹理上传为 0；旧版 Windows DX12 / WSLg Vulkan（llvmpipe）的 2 次调用是合批前结果。GPU 离屏测试读取真实像素，与软件路径逐通道比对，窗口 DPI 为 1.5 的圆角、渐变、阴影与裁剪夹具在本机通过 ±3/255 的阈值。

`--bench-gpu` 使用无边框窗口，要求报告的物理尺寸为 1920×1080（本机 150% DPI）。Windows DX12 / RTX 4060 Laptop 发布版预热 12 帧后采样 150 帧，得到 p50 0.165 ms、p99 0.692 ms，每帧 2 次绘制且静态实例未重新上传，通过 p50 < 3 ms / p99 < 8 ms 门槛。计时是成功帧的 UI 线程墙钟时间，不含回调、被拒绝的重试或 GPU 完成时间；不是跨平台结论。GPU 队列最多保留 2 次在途帧提交，需要重配表面时先等在途帧完成。单测验证满队列与恢复，真实表面超时和丢失尚未注入。

## 保留布局与响应式网格

```sh
cargo run --locked -p apex-runtime --example responsive
cargo run --locked -p apex-runtime --example responsive -- --headless
cargo test --locked -p apex-layout
```

窗口宽度跨过 400 逻辑像素时，两个面板在单列和双列间切换，保留场景节点的身份。无头示例检查切换前后的像素与空闲行为；布局测试覆盖分数尺寸、共享边界取整、显式 RTL、基线对齐，以及宽度不变时重用测量结果。方向继承及样式到布局节点的自动同步尚未接通。

## 颜色位图与图集子区域

```sh
cargo test --locked -p apex-assets
cargo test --locked -p apex-software --test images
cargo test --locked -p apex-render -- --ignored
```

`Bitmap::new` 接收紧密排列的 RGBA8 sRGB 颜色或 8 位遮罩。`ImageQuad` 共享位图，可裁取图集区域、设置前景色并参与场景裁剪。Windows DX12 与 WSLg Vulkan 离屏测试将 GPU 逐通道像素与软件结果比较（容差 ±3/255），并验证同页相邻绘制合批、颜色与遮罩夹具首帧共上传 22 字节（字形图集另计）、重绘时静态纹理和实例均不再上传。`apex_assets::decode_bitmap` 从文件字节识别 PNG、JPEG、WebP 和 GIF 并生成同一种 `Bitmap`。测试检查四种格式的像素、透明合成，以及损坏与超尺寸输入。解码限制为 32 MiB 压缩输入和每轴 4096 像素；当前只取静态画面，不应用 ICC/EXIF，不在 UI 线程上调度解码。动画播放和独立 GPU 驻留预算尚未实现。

## 文本整形与滚动缓存

```sh
cargo run --locked -p apex-runtime --example text_scroll
cargo run --locked -p apex-runtime --example text_scroll -- --software
cargo run --locked -p apex-runtime --example text_scroll -- --headless
cargo test --locked -p apex-text
```

`TextSystem` 通过 Parley 整形，通过 Swash 光栅化字形遮罩。宽度不变时，移动或重新着色无需重新整形；DPI 变化只重建相应的字形位图。桌面窗口支持滚轮，示例文字依赖已安装字体。无头示例固定视口和宽度，检查首次出图、滚动后的像素变化以及空闲不重绘；97 帧中 Windows 和 WSL 均记录 462 次整形缓存命中 / 23 次未命中（95.26%），字形缓存命中均超过 99.89%。真实 GPU 离屏测试也验证了 150% DPI 的字形遮罩与软件路径逐通道相差不超过 3/255。彩色字形和亚像素光栅化尚未实现；示例仍会重建可见场景，缓存数据不代表整棵 UI 树无需重排。

## 响应式保留组件

```sh
cargo run --locked -p apex-runtime --example counter
cargo run --locked -p apex-runtime --example counter -- --software
cargo test --locked -p apex-runtime --test reactive_view
cargo test --locked -p apex-components
cargo test --locked -p apex-reactive
```

`ViewHost` 把响应式视图接到同一份原生/无头 `Scene`。按钮按下和释放命中同一个目标才触发；同值写入不重建视图，相同场景不请求重绘。测试比对计数器点击前后的实际像素，检查按钮身份和清理回调。组件测试检查重排保留键控节点和作用域、重复键在修改树前报错，以及纯颜色变化不触发布局。当前在响应回调中重建描述、按键复用节点；调度以回调数防止单次无限刷新，还未接入按耗时跨帧续跑。Windows 和 WSL 工作区测试通过，原生输入注入尚未验收。

计数器示例使用 `view!` 表达结构，`style!` 生成类型检查的布局和绘制属性赋值。`view!` 支持 Rust 表达式、`if`/`else`、带键 `for` 列表；测试验证分支替换、列表重排和插值变量作用域，文档编译测试拒绝无键列表、错误属性类型和非样式字段。Windows 与 WSL 均通过组件测试和宏文档测试。宏目前生成保留节点描述，不生成绕过 diff 的静态绑定。

`#[component]` 将函数挂载为独立的响应范围。`Cx` 的 hook 按组件类型、父路径和兄弟键保留，子组件自己的信号更新不必重算父组件。`Props` 必须可克隆且拥有自己的数据；`Slot<T>` 可接收具名内容和参数，`apex_components::Event<T>`（运行时门面中为 `Emit<T>`，与窗口 `Event` 区分）把类型化事件送回调用者。Windows / WSL 的 `cargo test --locked -p apex-runtime --test component_hooks` 验证重排不丢状态、父级不重算、注入、slot 与 emit、卸载清理和错误的 hook 顺序。组件有单子节点布局容器；slot 闭包捕获调用端 Rust 变量，但求值依赖归接收组件。错误边界和异步组件仍待实现。

### 堆叠与滚动列表

```sh
cargo run --locked -p apex-runtime --example list -- --software
cargo test --locked -p apex-runtime --test viewport
```

`Stack` 将子节点放在同一格，后绘制的节点先命中。`Scroll` 的垂直滚轮偏移只更新几何和裁剪，不执行 Taffy 布局；内层到边界后，滚轮可交给外层。列表示例左键反转行顺序，滚轮滚动。Windows 与 WSL 的测试在 150% DPI 检查裁剪、层序、像素和命中；另验证内容缩短时收回偏移、嵌套滚动、滚到边界后不提交额外帧。这个非虚拟列表会保留所有节点；大量数据见下方「虚拟列表」。普通滚动区尚无滚动条和键盘滚动。

## 单行表单与输入

```sh
cargo run --locked -p apex-runtime --example form
cargo test --locked -p apex-runtime --test text_input
```

表单由 `TextInput(value: ..., on_change: ...)` 报告提交后的值。输入、删除、方向键、Home/End、Shift 选择、Ctrl/Cmd+A、Tab 和 Shift+Tab 不需要重新布局。应用将新值写回信号；输入法预编辑只画在控件内部，确认时才发出值变化。焦点退出会取消未提交的组合。Ctrl/Cmd+Z 撤销，Ctrl/Cmd+Shift+Z（Windows/Linux 也可用 Ctrl+Y）重做。每个字段最多保留 32 步，输入法确认作为一步并可恢复选区；外部传入不同的值会清空旧历史。Ctrl/Cmd+C / X / V 复制、剪切、粘贴已提交的文本；剪切只在系统写入成功后删除选区，粘贴遵守同一单行限制（不截断或改写外部内容）。只支持单行，不支持多行或可视双向文本导航。测试注入编辑命令，核对 150% DPI 字形、选区、输入法取消和提交的像素及状态；不能代替原生输入法和候选窗口验收。

`Clipboard` / `SystemClipboard` 提供纯文本、带纯文本备选的 HTML 写入、文件路径读取及 RGBA 图像读写；`ClipboardImage` 的读取结果拥有像素数据，写入前检查非零尺寸、溢出和像素长度，自定义宿主默认报告图像不支持。窗口按首次使用连接系统剪贴板，并维持所有权直到关闭。`cargo test --locked -p apex-runtime --lib clipboard` 在 Windows 与 WSL 通过，覆盖写入失败、无焦点或 IME 期间不访问剪贴板、Unicode 文本和撤销。图像的本轮 Windows 原生实测及完整原格式恢复见 [GPUI 剪贴板证据](../../evidence/parity/gpui/clipboard-windows-2026-12-11/README.md)；macOS / Linux 图像剪贴板尚未实测，图片粘贴进文本控件和跨应用互通仍待独立验收。

点击表单中的 **Switch theme** 切换明暗配色。`Element::theme` 设置子树调色板，`Ui::set_theme` 设置窗口默认调色板（不会重跑组件），`style!` 支持 `background_token` 和 `foreground_token`。`cargo test --locked -p apex-runtime --test theme` 用真实软件像素验证明暗配色、局部调色板、悬停、按压、焦点和禁用，并核对布局、构建计数及相同主题不产生帧。Windows 和 WSL 已通过；当前主题只提供颜色 token，字体与尺寸 token 和系统主题自动切换未实现。

## 按需动画

```sh
cargo run --locked -p apex-runtime --example animation -- --idle-check --software
cargo run --locked -p apex-runtime --example animation -- --idle-check --gpu
cargo run --locked -p apex-runtime --example animation -- --idle-check --software --reduced-motion
cargo test --locked -p apex-runtime --test animation
```

`Track` 使用独立起始偏移与标量关键帧；`Player` 可暂停、改变速率、反向和定位，绝对时钟推进不会依赖回调次数。`Spring` 支持欠阻尼、临界阻尼和过阻尼；在关键帧处使用作者指定的终值。`Presence` 在退出未完成时保留节点；由调用方负责卸载，也可用减少动态效果策略立即结束。桌面窗口通过 `schedule_frame_at` 请求下一次回调，结束后不登记下一次。在 Windows 150% DPI 软件与 DX12 各观测到 56 次动画回调，结束后的两秒没有新增呈现；显式减少动态效果为零回调、一帧。WSLg 软件观测到 47 次回调，结束后的两秒也没有新增呈现。Windows 与 WSL 的无头测试同时验证时间跳步、反向、弹簧初速度和实际像素。

调度示例使用 16 ms 请求间隔，不代表屏幕刷新率同步。组件退出生命周期集成、样式自动过渡、系统减少动态效果设置接入及 FLIP 仍未实现。

## 指针路由和焦点陷阱

```sh
cargo run --locked -p apex-runtime --example input_routing
cargo test --locked -p apex-runtime --test input_routing
```

点击示例中的 **Routed button**，观察捕获、目标与冒泡阶段。按住并把指针拖出窗口再松开，可以观察释放事件依旧交给原目标，但不会激活按钮。**Prevent pointer defaults** 切换是否阻止焦点与激活等默认行为，不影响传播；`stop_propagation` 则只停止其后的阶段。窗口失去焦点时释放捕获并取消未确认的输入法组合。

`Ui::push_focus_trap` 在模态内容完成布局后限制命中、派发与 Tab 顺序；`pop_focus_trap` 或卸载后恢复仍然有效的先前焦点。Windows 和 WSL 的无头夹具验证了 150% DPI 的命中、离窗释放、取消、嵌套模态与 IME 焦点联动。WSLg 的 XWayland 实测收到了原生点击的三个阶段；离窗释放未获原生验证。当前只归一化鼠标主键；触控、多指针、双击和跨平台原生输入验收仍待补齐。

## 无障碍

```sh
cargo run --locked -p apex-runtime --example form -- --software
cargo test --locked -p apex-runtime --test accessibility
```

`run_view` 为桌面窗口启用 AccessKit。客户端连接后，从保留 UI 投影窗口、容器、标签、输入框、按钮及滚动容器；只发布变化的节点和焦点，不为语义变化单独请求视觉帧。隐藏和模态遮挡的控件不发布，禁用或已卸载的控件不可激活。单行字段只发布已提交文本；客户端设置值走同一编辑、校验和撤销路径。Windows/WSL 测试核对 150% 缩放、焦点、模态切换、组合文本隔离与 Unicode 文本变化。WSLg 的独立 D-Bus 会话通过 AT-SPI 读取控件角色、设置并读回名字、激活 **Save**，最终读到 `Saved: Apex AT-SPI`。目前未验证 Windows UIA、macOS VoiceOver 或屏幕阅读器实际播报；字符几何和选区尚未接通；滚动动作和虚拟列表语义见下文。

## 命令与快捷键

```sh
cargo run --locked -p apex-runtime --example keymap
cargo test --locked -p apex-runtime --lib keyboard
```

`ActionId` 与显示文案分离，`Keymap::actions` 为菜单或命令面板提供标题、说明和分类。绑定可限定在窗口、文本输入、非编辑内容或当前模态；相交上下文的重复绑定和完整前缀冲突会在注册时被拒绝。示例将 `j` → `k` 绑定为输入框里的计数命令：连按只更新计数，单按 `j` 等待 750 ms 后会回放至输入框；接着按未匹配的键则按原顺序回放。焦点或模态切换、窗口失焦或按 Escape 会丢弃未完成的序列，不写入另一个控件；组合期间不会触发命令。Windows / WSL 测试用显式时间验证回放、冲突、焦点、Unicode 和 AltGr。WSLg 的 XTest 原生键注入未能触发示例命令，原生键序列路径仍需验证。绑定使用逻辑键，尚未实现配置文件和自定义上下文谓词。

## 文件拖放

```sh
cargo run --locked -p apex-runtime --example file_drop
cargo test --locked -p apex-runtime --test input_routing
```

将文件拖入示例窗口即可显示收到的路径；示例不打开文件。Windows / WSL 的自动测试覆盖 winit 事件归一化和同一组件路由，没有模拟真实文件管理器。winit 不提供拖放位置，因此桌面端只投递给显式注册处理器的视图根或当前模态根，不用旧的鼠标坐标推测子控件。提供真实逻辑位置的调用方可用 `Ui::file_drag` 按裁剪及绘制顺序路由。多文件分次通知。

`list` 示例的滚动区向 AccessKit 报告纵向范围，支持按行、按页及设置偏移，复用鼠标滚轮的滚动边界。`cargo test --locked -p apex-runtime --test accessibility` 验证 DPI 换算、内容增量、无额外布局以及拒绝模态外请求；尚未通过桌面辅助技术实测滚动。

## 虚拟化高度索引

`apex-virtual::SizeTable` 可独立使用。估计高度初始化后，行实测更新、前缀位置及区间查找均是 O(log n)。`anchor_at` 和 `offset_for` 保存视口领先行及行内位置；若数据重新排序，由调用方按稳定业务键映射行号。

```sh
cargo test --locked -p apex-virtual
```

测试覆盖 10 万行高度索引、半开边界和双侧过扫、局部高度变化的锚定，以及和线性实现逐步对比。这不等于 10 万行表格或 `< 4 ms` 的渲染验收。

## 虚拟列表

```sh
cargo run --locked -p apex-runtime --example virtual_list
cargo test --locked -p apex-runtime --test virtual_list
```

`Element::virtual_list` 固定行高；示例使用 `Element::virtual_list_dynamic` 滚动浏览 10 万条不同高度的记录。只在窗口变化或数据视图重建时构建行（视口两侧各最多预挂载 4 行）。重叠行复用键控身份；离开窗口后行会卸载，重要状态应保存在数据层。远距离跳转先将逻辑偏移换算为视口附近的坐标，不会把整个列表作为巨大布局节点提交。测试覆盖从首行到末行、滚动不跨窗口时不增加布局、以及语义树的逻辑总数、位置和增量。动态版按 Taffy 实测高度更新索引；在 150% DPI 的用例中，视口上方的行增高 20 逻辑像素，偏移同步增大 20 像素，领先行仍在 y = −4，并验证列表尾端及同帧并存的第二个列表。行间距放入每行内部，提供贴近实际的初始高度；调整宽度后离屏行在再次挂载时重测，重排数据时请换列表键以清除旧测量。跨未挂载行的键盘导航和桌面辅助技术尚未验收；这里不是完整数据表格，也未计入 `< 4 ms` 验收。

## 虚拟数据表格

```sh
cargo run --locked -p apex-runtime --example virtual_table
cargo test --locked -p apex-runtime --test virtual_table
cargo run --release --locked -p apex-runtime --example virtual_table -- --measure
```

`Element::virtual_table` 创建只读表格，固定表头，按需构建可见行和过扫行。示例滚动 10 万行 × 6 列；按钮切换首列宽度，表头与各行同步。Windows / WSL 测试在 150% DPI 验证首帧仅构建 9 行、末行索引、列宽对齐，以及 AccessKit 表头、行和单元格的结构。Tab 或点击内容可聚焦列表和表格的滚动视口，使用 ↑/↓、Page Up/Down、Home/End 浏览；无障碍滚动与键盘共用同一条逻辑。超出视口的列被裁剪；尚无横向滚动、固定列、拖拽调宽、单元格键盘导航或桌面辅助技术实测。

Windows Release 记录（i7-14700HX，960 × 540 物理像素，150% DPI）：每种滚动预热 60 次，取 240 次样本。从设置偏移计到布局、场景绘制清单与 AccessKit 增量完成，不含光栅、提交或呈现。

| 场景 | P50 | P95 | P99 | 最大 |
| --- | ---: | ---: | ---: | ---: |
| 逐行滚动 | 0.55 ms | 1.08 ms | 2.87 ms | 3.25 ms |
| 每次跳 211 行 | 2.21 ms | 4.13 ms | 4.87 ms | 7.96 ms |

此测量不等于整帧 `< 4 ms` 验收，远跳的高分位也已超过 4 ms。

## 虚拟树

```sh
cargo run --locked -p apex-runtime --example virtual_tree
cargo test --locked -p apex-runtime --test virtual_tree
```

`VirtualTree` 接受含全局唯一键和深度的先序记录，跳过折叠的子树，只挂载视口及过扫区的行。Tab 聚焦整棵树，↑/↓ 在已展开的行之间移动，←/→ 折叠、展开或切换到父/子项，Home/End 可在未挂载行之间跳转。指针与 AccessKit 的展开/折叠共用模型，收起父项不会遗忘子项状态。测试覆盖 10 万条记录全部展开时首屏只挂载 8 行，以及末项焦点和层级语义。当前数据源不可原地重排，每次展开/折叠线性重建可见项索引，尚未做桌面屏幕阅读器实测。

## 二维虚拟网格

```sh
cargo run --locked -p apex-runtime --example virtual_grid
cargo test --locked -p apex-runtime --test virtual_grid
```

`Element::virtual_grid` 为固定尺寸单元格独立计算行列窗口。示例用方向键（先 Tab 聚焦）或双轴滚轮浏览十亿个逻辑单元格，无需分配完整矩阵。Windows / WSL 测试使用 10 万行 × 1,000 万列，在 150% 缩放下首屏仅构建 80 个单元格，验证大偏移下右下角的对齐、裁剪、命中，以及 AccessKit 总数、位置与横向滚动动作。同一窗口内微调偏移不会重建单元格；需要持久化的状态应保存在数据源。格子尺寸固定，暂不支持合并、单元格级键盘导航或可拖动滚动条；尚未用桌面辅助技术验证网格。
