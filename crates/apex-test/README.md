# apex-test

Apex 的无头确定性测试工具包（Harness、ManualClock、SceneQuery 与带容差/遮罩的黄金图像素比对）。

## 模块职责

- **`Harness`**：封装 `HeadlessWindow` + `ViewHost` + `ManualClock`，无需显示器或 GPU 即可在 CI 中驱动点击、滚轮、文本编辑与按需帧验证。
- **`SceneQuery`**：按角色（`find_by_role`）、标签（`find_by_label`）、布局盒（`bounds`）、命中点（`hit_test`）与绘制图元数（`paint_item_count`）做精确结构断言。
- **`compare_golden` / `GoldenDiff`**：支持按 RGB 通道容差（如 `±3/255`）与忽略遮罩矩形（`with_mask`，跳过闪烁光标等动态区）的确定性像素回归检测。

## 快速使用

```rust
use apex_components::Element;
use apex_core::{Color, PhysicalSize};
use apex_reactive::Reactive;
use apex_test::Harness;

let size = PhysicalSize { width: 320, height: 160 };
let mut harness = Harness::new(size, 1.0, Color::rgb(255, 255, 255), Reactive::default(), || {
    Element::text("Hello Test")
})?;
assert!(harness.query()?.find_by_label("Hello Test").is_some());
```

## 测试验证

```sh
cargo test -p apex-test --all-targets --all-features
cargo clippy -p apex-test --all-targets --all-features -- -D warnings
```
