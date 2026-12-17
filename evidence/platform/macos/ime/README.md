# macOS IME（中/日/Emoji）、触控板手势与 Finder 文件拖拽真机验收记录

> 状态：`pending`（事件归一化单测已通过；真机交互录屏待补）

## 自动化预检命令

```bash
cargo test -p apex-platform --lib event
cargo run -p apex-runtime --example catalog
```

## 待归档素材清单

- `ime-cjk-emoji.mp4`：在文本输入框完成中文/日文预编辑（Preedit）提交、候选窗定位与 Emoji 输入
- `trackpad-gestures.mp4`：惯性滚动、双指捏合（`PinchGesture`）与智能缩放（`DoubleTapGesture`）
- `finder-dnd.mp4`：从 Finder 拖入文件触发 `FileHovered` / `FileDropped` 与取消路径
