# egui 0.38.0 当前 Apex 源码差距

本表是选定合同的静态定位和后续任务，六组不是全部功能分母，也不是完成率。所有源定位、原始文件 SHA 和片段均在 source-review.json；当时 Apex 是 dirty snapshot，后续语义修改必须使原审阅失效，不能重录哈希冒充旧快照通过。

## E01 — EmbeddedView 透明下层、遮挡与输入区域

状态：`implementation_gap`。

上游：EmbeddedView 区分 Above/Below，逐帧输出可见矩形、z-index、egui_paint_areas 与 egui_input_areas；eframe Web 还把命中指针穿透到下层 DOM view。Windows 下层透明合成有 wgpu/DX12 限制，不等于任意后端支持。实际 WebView 由外部宿主创建，未把外部 egui_webview crate 计入本仓库。

Apex：已有 NativeView/NativeChild 生命周期、命名 fallback 和 WindowsWebView 子窗口；visible_placement 在任何模态层或部分裁剪下整体隐藏子视图。没有该宿主 API 中的独立绘制遮挡区域、输入遮挡区域、Above/Below 下层合成合同。

未完成：建立独立可见/绘制/输入区域输出及合成顺序；验证部分裁剪、浮动覆盖、模态层、缩放、透明下层、子视图失败恢复和输入穿透。先 Windows 实测，其余平台保持可编译设计。

| 项目 | 原始定位 | 锚点行 |
| --- | --- | --- |
| egui | `crates/egui/src/embedded_view.rs` | 30 |
| egui | `crates/egui/src/embedded_view.rs` | 199 |
| egui | `crates/egui/src/embedded_view.rs` | 261 |
| egui | `crates/eframe/src/embedded_view.rs` | 35 |
| apex | `crates/apex-runtime/src/native_view.rs` | 55 |
| apex | `crates/apex-runtime/src/native_view.rs` | 190 |
| apex | `crates/apex-runtime/src/native_view.rs` | 217 |

## E02 — 自定义 GPU Callback 准备及同 pass 绘制

状态：`implementation_gap`。

上游：egui-wgpu CallbackTrait 有 prepare、finish_prepare 与 paint；回调可写 command encoder、提交 command buffers、共享 CallbackResources 并在主 RenderPass 中绘制。

Apex：Primitive::Callback/CallbackPrimitive 已存在，software_draw 可在软件 raster 中按裁剪执行；GPU QuadInstance 把 Callback 编码为全透明参数，且路径不参与通常批次。当前 CallbackPrimitive API 只有软件 closure，没有 GPU prepare/paint dispatch 合同。不能因软件 IR 已存在判定 GPU 自定义绘制通过。

未完成：实现安全的 GPU 回调注册/资源生命周期、准备次序、同 pass 有序绘制、裁剪和恢复；验证回调后 UI 状态恢复、设备丢失、重建及 software fallback。

| 项目 | 原始定位 | 锚点行 |
| --- | --- | --- |
| egui | `crates/egui-wgpu/src/renderer.rs` | 88 |
| egui | `crates/egui-wgpu/src/renderer.rs` | 1181 |
| apex | `crates/apex-scene/src/callback.rs` | 17 |
| apex | `crates/apex-software/src/raster.rs` | 133 |
| apex | `crates/apex-render/src/quads.rs` | 101 |

## E03 — 通过 AccessKit consumer 查询与动作驱动的测试 Harness

状态：`harness_contract_gap`。

上游：egui_kittest 把 platform_output.accesskit_update 输入 kittest::State，实现 Queryable，并以 ActionRequest 点击/修改/聚焦语义节点；settle 时检查可见输入是否有可访问名称。

Apex：已有 SceneQuery 的 role/label/bounds/hit_test 以及 Harness 的 ManualClock、合成输入与帧运行；Accessibility::perform 也存在。当前 Harness/SceneQuery 直接使用 mounted Ui/NodeId，没有消费投射后的 AccessKit tree 或由该语义树查询结果发送 action 的入口。不能沿用旧 REA 的“没有 query DSL”。

未完成：连接 Accessibility 输出、consumer 语义树查询与动作回路，保留直接 Ui 查询；覆盖 Presentation 过滤、label 引用、隐藏/disabled/focus、虚拟控件以及访问名称检查。

| 项目 | 原始定位 | 锚点行 |
| --- | --- | --- |
| egui | `crates/egui_kittest/src/lib.rs` | 136 |
| egui | `crates/egui_kittest/src/lib.rs` | 1137 |
| egui | `crates/egui_kittest/src/accessibility.rs` | 14 |
| egui | `crates/egui_kittest/src/node.rs` | 103 |
| apex | `crates/apex-test/src/query.rs` | 8 |
| apex | `crates/apex-test/src/query.rs` | 65 |
| apex | `crates/apex-test/src/harness.rs` | 29 |
| apex | `crates/apex-runtime/src/accessibility.rs` | 81 |

## E04 — 完整浏览器 WebRunner 与 DOM 输入适配

状态：`platform_backend_gap`。

上游：eframe WebRunner 在 HTMLCanvasElement 上创建 app，接入 text agent、ResizeObserver、浏览器事件和动画帧；embedded_views 路由下层 DOM 指针输入。完整仓库包含 Web examples/shaders/assets，并非 egui 单 crate 的一个 feature 声明。

Apex：HostDriver 已有 WebCanvas host kind、外部 tick/input 和 software pixels；实际内部是 HeadlessWindow/ViewHost，像素暴露给调用方，CLI TargetPlatform 仍是桌面打包目标。该适配层不构成浏览器运行器、DOM/IME/clipboard/a11y、GPU Canvas renderer 和 wasm 发布工具链的完成证据。

未完成：实现并打包浏览器宿主、Canvas GPU/软件呈现、输入/IME/clipboard、ResizeObserver/DPR、DOM a11y、生命周期与嵌入视图区域；本轮只做 Windows 环境准备，不伪称浏览器或其他 OS 测试已通过。

| 项目 | 原始定位 | 锚点行 |
| --- | --- | --- |
| egui | `crates/eframe/src/web/web_runner.rs` | 20 |
| egui | `crates/eframe/src/web/embedded_views.rs` | 188 |
| apex | `crates/apex-app/src/host_driver.rs` | 76 |
| apex | `crates/apex-app/src/host_driver.rs` | 172 |
| apex | `crates/apex-cli/src/packager.rs` | 10 |

## E05 — 隐藏窗口的独立 logic wakeup

状态：`lifecycle_contract_gap`。

上游：App::logic 可在隐藏窗口收到 request_repaint 后执行；Context::run_logic 不跑 UI pass、不解释 UI input、不推进动画、不回收控件或改变焦点，只更新窗口状态并输出平台命令。

Apex：已有 FrameRequester 的窗口唤醒和多窗口生命周期；desktop Event::Redraw 遇到 occluded/non-drawable 立即返回，在此次静态快照没有进入 AppEvent::Frame。Window 事件仍可送到 app，因此不是所有隐藏工作都停止，但未提供与 UI 帧分离的被请求 logic 合同。此前普通 visible wakeup 成功不能证明隐藏 logic 等价。

未完成：补足隐藏时可请求的独立 logic callback 与平台命令，明确保留 focus/输入/动画状态；测试隐藏后后台请求、重复请求、再次显示及窗口销毁。不把单纯 redraw 跳过算成通过。

| 项目 | 原始定位 | 锚点行 |
| --- | --- | --- |
| egui | `crates/eframe/src/epi.rs` | 182 |
| egui | `crates/egui/src/context.rs` | 1202 |
| apex | `crates/apex-runtime/src/desktop.rs` | 323 |

## E06 — glyph atlas 脏矩形到真实呈现的连通证据

状态：`integration_and_performance_not_verified`。

上游：TextureAtlas::take_delta 输出 ImageDelta，egui-wgpu Renderer::update_texture 接收并更新纹理，包括 partial delta。

Apex：TextSystem::take_atlas_dirty_rects、Renderer::upload_atlas_dirty_rects 和 TextureCache::upload_dirty_rects 都已实现；后者对 resident shared Mask8 page 规划写入，clean/non-resident 返回 0。选定快照的公开入口存在不等于正常 native frame 已自动消费 dirty rect，也不证明 dedicated RGBA 页的增量行为及实际带宽。

未完成：确认并连接正常文本帧的 drain/页身份/上传路径；保存真实 GPU 写入字节、首次整页/后续局部 delta、color glyph、非 resident、重建与混合缩放证据，并结合 Windows native 帧率验收。此项不能写成所有 dirty API 缺失。

| 项目 | 原始定位 | 锚点行 |
| --- | --- | --- |
| egui | `crates/epaint/src/texture_atlas.rs` | 202 |
| egui | `crates/egui-wgpu/src/renderer.rs` | 706 |
| apex | `crates/apex-text/src/shape.rs` | 478 |
| apex | `crates/apex-render/src/surface.rs` | 366 |
| apex | `crates/apex-render/src/textures.rs` | 226 |

## C01 — viewport text cache 已存在，不能直接继承旧缺失项

egui Fonts 按 ViewportKey 保存 GalleyCache。Apex shape_for_viewport 已实现独立 LRU，同时当前 ViewHost 每个 mounted Ui 构造独立 TextSystem。不能仅因 shape_for_viewport 在 runtime 未被调用，推断不同窗口共用同一 cache 并相互驱逐。共享 TextSystem 场景、字体变化和实际命中率还需独立验收。

## C02 — bounded same-frame convergence 已存在，直接 API 等价尚未验证

egui Context 的 request_discard/max_passes 显式重跑 immediate UI closure 并记录 discard reason；Apex ViewHost::sync_budgeted_at 已按 callback/time 预算执行 graph flush、reconcile、layout 后新增 virtual-row effects 的同帧收敛。不能声称 Apex 没有预算或多次收敛。显式 discard/output/Response 合同与不同渲染模型的可观察行为需要场景级比较，不能要求复制算法便作完成。

## REA 边界和验收

docs/ui-docs/REA-ATLAS.md 第 08 章已标 0.38.0，但 33 个深读文件和有限模块抽样不等于本次 936 文件全仓身份，也不构成全部 API/feature/平台/宏/生成目标的验收分母。完整仓库另有 eframe、egui-wgpu/glow/winit、epaint、测试 Harness、示例、Web、shader、字体与 CI/build/generation 来源。

本阶段没有运行上游、Cargo、native 或 frame benchmark。Windows 性能遵从根代理的独立验收；120/144/165/180 Hz 的连续两个提交间隔超过 1000/目标 Hz 即失败，物理显示与原生提交分开记录。九框架与全部组件生态的完整覆盖仍未证实，连续完整复检 streak 仍是 0/3。
