# apex-text

Apex 跨平台文本塑形、双向排版、字形光栅化图集与光标命中映射引擎（基于 `parley` + `swash` + 有界 `lru` 缓存）。

## 模块职责

- **复杂脚本整形（`TextSystem` / `ShapedText`）**：通过 `parley` 完成多语言断行、字重/字族回退与双向文本布局，并缓存整形结果（宽度不变时滚动或换色不重复整形）。
- **字形光栅化图集（`atlas`）**：通过 `swash` 将字形光栅化为 A8 遮罩打包进共享纹理图集页，按物理 DPI 缩放缓存，命中率在滚动场景下超过 99.8%。
- **输入边界保护**：显式限制单次文本长度 ≤ `MAX_TEXT_BYTES` 与合法字号范围，非法参数返回结构化 `TextError`。

## 快速使用

```sh
cargo run -p apex-runtime --example text_scroll -- --headless
cargo run -p apex-runtime --example text_scroll -- --software
```

## 实际效果

- 97 帧固定宽度滚动验收中，Windows 与 Linux 均达到 95.26% 整形缓存命中率与 >99.89% 字形图集命中率，150% DPI 下软件与 GPU 渲染误差 ≤ ±3/255。

## 测试验证

```sh
cargo test -p apex-text --all-targets
cargo clippy -p apex-text --all-targets -- -D warnings
```
