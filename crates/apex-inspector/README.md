# apex-inspector

Apex 运行时可视化检查器与性能诊断工具：采集场景树、布局盒、绘制顺序、帧统计、缓存命中率，并自动定位掉帧、布局越界错位与 overdraw 热点。

## 模块职责

- **快照采集（`Inspector` / `SceneSnapshot`）**：一次性采集所有挂载节点的语义角色、边界盒、绘制顺序（`PaintOrderEntry`）、帧耗时样本、缓存命中率与事件轨迹，并导出 JSON 诊断包（`SceneSnapshot::to_json`）。
- **三大问题定位器**：
  - `diagnose_frame_drops(snapshot, budget_ms)`：精确定位超出 CPU 帧预算（如 8ms / 16ms）的掉帧样本。
  - `diagnose_layout_overflow(snapshot)`：自动检出超出视口右边界/底边界的错位或溢出节点。
  - `diagnose_overdraw(snapshot, threshold)`：基于 16×16 逻辑瓦片统计每格重叠绘制次数，按重绘倍数降序定位 overdraw 热点坐标。
- **可嵌入面板（`render_inspector_panel`）**：直接输出标准 `Element` 面板树，可嵌入任何调试窗口。

## 测试验证

```sh
cargo test -p apex-inspector --all-targets --all-features
cargo clippy -p apex-inspector --all-targets --all-features -- -D warnings
```
