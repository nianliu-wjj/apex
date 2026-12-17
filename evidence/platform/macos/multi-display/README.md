# macOS 多屏混合 DPI、热插拔与休眠恢复真机验收记录

> 状态：`pending`（自动化探测与缩放归一化单测已通过；热插拔/休眠恢复真机录屏待补）

## 环境与命令

```bash
cargo run -p apex-macos --example screens_probe
cargo test -p apex-platform --lib scale_factor
```

## 待归档素材清单

- `probe-<date>.txt`：`screens_probe` 主线程实机输出（验证内建屏 + 外接屏 `scale` 与 `safe_top`）
- `hotplug.mp4`：拔插外接显示器并观察窗口安全裁剪恢复至主屏工作区
- `result.json`：操作时间、macOS 版本、屏幕数、是否无崩溃与无黑屏
