# apex-layout

基于 Taffy 的 Apex 保留式布局引擎桥接层（支持 Flexbox、CSS Grid、Block、RTL、基线对齐与 DPI 末端取整）。

## 模块职责

- **保留式布局树（`LayoutTree`）**：按 `NodeId` 维护与 `apex-scene` 同源的布局节点，支持增量脏标记（`invalidate`）与缓存复用，宽度/约束未变时避免重复触发文本测量回调。
- **自定义固有测量（`Measurement`）**：将文本、图标等叶节点的测量函数解耦注入布局求解阶段。
- **高分屏共享边界取整**：对分数逻辑坐标在物理像素边界对齐，消除相邻卡片 1px 缝隙或抖动。

## 快速使用

```rust
use apex_core::NodeId;
use apex_layout::{LayoutTree, Style};
use apex_layout::style_helpers::length;

// 通过 LayoutTree::set_style / set_children / compute_layout 增量求解 Flex 与 Grid 布局。
```

## 实际效果

- 响应式网格示例（`cargo run -p apex-runtime --example responsive -- --headless`）在窗口跨越 400px 阈值时，节点保留身份从双列平滑切换到单列；测试覆盖分数尺寸、RTL 行与基线对齐。

## 测试验证

```sh
cargo test -p apex-layout --all-targets
cargo clippy -p apex-layout --all-targets -- -D warnings
```
