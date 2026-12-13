# apex-inspector

Apex 运行时可视化检查器与性能诊断工具：采集场景树、布局盒、绘制顺序、帧统计与缓存命中率，并自动定位掉帧、布局越界错位与 overdraw 热点。

## 模块作用

`apex-inspector` 只读取 `apex-components::Ui`、`apex-scene::Scene`、`apex-runtime::FrameStats` 的公开读取接口，不修改被检查的运行时状态；所有产出都是可序列化的快照或 `Element` 面板，因此既能嵌入调试窗口，也能在 CI 中导出 JSON。

- **快照采集（`Inspector` / `SceneSnapshot`）**：`Inspector::capture(ui, scene, stats, viewport)` 一次性记录先序节点、绘制顺序、帧统计、帧耗时环与缓存摘要；`SceneSnapshot::to_json` / `to_json_budgeted` 导出诊断包。
- **三大问题定位器**：`diagnose_frame_drops`、`diagnose_layout_overflow`、`diagnose_overdraw`。
- **可嵌入面板**：`render_inspector_panel`、`inspector_overlay`、`inspector_tree`、`inspector_panels` 直接输出标准 `Element` 面板树。
- **扩展工具**：`FrameProfiler`（环形缓冲 + p50/p95/p99）、`export_chrome_trace`、`EventRecorder` 回放、`DiagnosticBundle`、`DevToolsWorkspace` / `TimeTravelMachine`、`HotPatchSession` / `RenderRecorder`。

```mermaid
flowchart LR
    Ui["Ui<br/>view/children/role/label/bounds"] --> Cap["Inspector::capture"]
    Scene["Scene<br/>paint_items()"] --> Cap
    Stats["FrameStats"] --> Cap
    Prof["FrameProfiler<br/>samples: VecDeque&lt;f64&gt;"] --> Cap
    Ring["Inspector 环形缓冲<br/>512 帧 / 256 事件"] --> Cap
    Cap --> Snap["SceneSnapshot"]
    Snap --> D1["diagnose_frame_drops(budget_ms)"]
    Snap --> D2["diagnose_layout_overflow()"]
    Snap --> D3["diagnose_overdraw(threshold)"]
    Snap --> J["to_json / to_json_budgeted"]
    Snap --> P["render_inspector_panel / inspector_tree"]
    D1 & D2 & D3 --> P
    Prof --> Bundle["DiagnosticBundle::build"]
    Snap --> Bundle
    Bundle --> J2["DiagnosticBundle::to_json"]
```

## 实现原理

**`SceneSnapshot` 采集。** 节点遍历用显式栈而非递归：从 `ui.view()` 起压入 `(id, 0)`，弹出后读取 `ui.role`（缺失时回退 `Role::Group`）、`ui.label`、`ui.bounds`、`ui.children`，把子节点**逆序**压栈，从而保证输出是先序且不依赖递归深度。绘制顺序来自 `scene.paint_items()`，逐项按 `Primitive` 分支取包围盒（`Quad::bounds`、`Shadow::expanded_bounds`、`Image::bounds`、`Path::bounds`、`Callback::bounds`），同时记录 `order`、`node_id`、`layer` 与 `is_clipped`（`clip().is_some()`）。这种「同一顺序枚举」使它和真实提交顺序一致，而不需要再排序。`Inspector` 自身只保留两份有界环：`record_frame_ms` 最多 512 个样本（拒绝非有限值和负值），`record_event` 最多 256 条，两者都是先 `remove(0)` 再 `push`，所以报告的是最近窗口而非全量历史。

**三个诊断器。**

- `diagnose_frame_drops(snapshot, budget_ms)` 对 `frame_durations_ms` 做严格大于比较（`**d > budget_ms`），把样本下标与超出的预算一起返回，因此 8.0 ms 的帧在 8.0 ms 预算下不算掉帧。
- `diagnose_layout_overflow(snapshot)` 取 `viewport` 的右/下边界，逐节点计算 `(node.right - viewport.right).max(0.0)` 与 `(node.bottom - viewport.bottom).max(0.0)`；任一分量超过 `0.5` 逻辑像素才记为溢出。`bounds` 为 `None` 的未布局节点被跳过，所以首帧前的空快照不会误报；`0.5` 阈值吸收取整误差。
- `diagnose_overdraw(snapshot, threshold)` 把视口切成 `16 × 16` 逻辑瓦片（列数、行数由 `viewport` 尺寸 `ceil` 得出并夹到 `1..=256`），对每个 `PaintOrderEntry` 的包围盒算出覆盖的瓦片半开区间，用 `saturating_add(1)` 累加 `counts[ty * cols + tx]`；随后扫描全网格，`layers >= threshold` 的瓦片生成 `OverdrawHotspot`，坐标取瓦片中心 `(vl + (tx + 0.5) * 16, vt + (ty + 0.5) * 16)`，最后按 `layers_drawn` **降序**排序，让最热的位置排在最前。

**导出与面板。** `SceneSnapshot::to_json` 输出视口四边、`node_count`、`paint_items`、`frames`、`gpu_submits` 与两条缓存命中率，手写字符串以避免为诊断引入序列化依赖；`to_json_budgeted(max_bytes)` 在超限时按字符边界回退截断到 `max_bytes - 3` 并补 `"..."`，预算 ≤ 3 时退化为点串，保证日志与 IPC 不会被巨型快照撑爆。`render_inspector_panel` 用 `Element::column` 组合四行文本，overdraw 阈值固定 4，标题与数值分别用 `ColorToken::Action` / `Text` / `TextSecondary`；`inspector_tree` 按 `max_nodes` 截断并附 `+N more nodes`；`inspector_panels` 把 overlay、诊断摘要与树按顺序叠成一列。`FrameProfiler::percentile` 每次排序副本后用 `ceil(len * ratio) - 1` 取最近秩，`DiagnosticBundle::build` 固定以 `diagnose_overdraw(snapshot, 4)` 汇总三类发现。

## 使用方式

```rust
use apex_core::Rect;
use apex_inspector::{
    FrameProfiler, Inspector, diagnose_frame_drops, diagnose_overdraw, inspector_panels,
};
use apex_runtime::FrameStats;

let mut inspector = Inspector::new();
inspector.record_frame_ms(9.4);

let viewport = Rect::from_xywh(0.0, 0.0, 1280.0, 800.0).expect("viewport");
let snapshot = inspector.capture(&ui, &scene, FrameStats::default(), viewport);

let drops = diagnose_frame_drops(&snapshot, 8.33);
let hotspots = diagnose_overdraw(&snapshot, 4);
let bundle = snapshot.to_json();
let profiler = FrameProfiler::new(240, 8.33);
let panel = inspector_panels(&snapshot, &profiler, 32);
```

`Inspector::capture` 需要已同步过的 `Ui` 与 `Scene`（先 `set_view` + `sync`），否则节点没有 `bounds`，布局诊断会跳过它们。自定义宿主可直接实现 `Inspect`（`snapshot` / `pick` / `frame_stats`）以便被统一检查；`examples/watermark.rs` 与 `examples/viva_dock.rs` 即通过 `ViewObserver` 在呈现后调用同类读取逻辑导出证据。

## 测试验证

```sh
cargo test -p apex-inspector --all-targets --all-features
cargo clippy -p apex-inspector --all-targets --all-features -- -D warnings
```
