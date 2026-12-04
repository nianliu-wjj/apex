# apex-core

Apex 框架最底层的基础数学、几何、颜色与节点身份类型库（零渲染/平台/日志依赖，`#![forbid(unsafe_code)]`）。

## 模块职责

- **颜色模型（`Color` / `Rgba`）**：提供 sRGB 颜色构造、Alpha 合成与 GPU 线性光空间转换（`to_linear`），确保软件与 GPU 渲染色彩一致。
- **逻辑/物理几何（`PhysicalSize` / `Point` / `Rect`）**：强制严格正面积不变量（`Rect::from_xywh` / `Rect::from_edges` 拒绝 NaN 与零宽/负宽矩形），区分逻辑像素与物理像素尺寸。
- **稳定节点标识（`NodeId`）**：基于 `slotmap` 代际键，防止节点删除复用导致的悬垂 ID 访问。

## 快速使用

```rust
use apex_core::{Color, PhysicalSize, Point, Rect, Rgba};

let rect = Rect::from_xywh(10.0, 20.0, 120.0, 48.0).expect("valid positive rect");
let size = PhysicalSize { width: 1920, height: 1080 };
let accent: Rgba = Color::rgb(35, 108, 198).into();
assert!(size.is_drawable());
assert_eq!(rect.size(), [120.0, 48.0]);
```

## 测试验证

```sh
cargo test -p apex-core --all-targets
cargo clippy -p apex-core --all-targets -- -D warnings
```
