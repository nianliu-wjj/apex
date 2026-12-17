# Apex Ops Console（独立真实应用 #2）

实时系统遥测与终端运维控制台，完整串联：
- `apex-terminal` 终端网格模型与滚动日志视口；
- `apex-canvas` 柱状图与矢量遥测路径；
- `apex-macos` 屏幕几何与材质降级链；
- `apex-app`（`PlatformRuntime` / `Store` / `AppBus`）与 `apex-runtime`。

## 运行与验收

```bash
# 无头冒烟（输出结构化 JSON 验收摘要）
cargo run -p apex-app-ops-console -- --headless

# 启动桌面 GUI 窗口
cargo run -p apex-app-ops-console -- --software
```
